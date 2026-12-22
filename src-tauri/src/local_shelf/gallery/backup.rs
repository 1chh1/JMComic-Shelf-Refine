use super::*;
#[cfg(test)]
mod tests;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

fn write_zip(dir: &Path, out: &mut File) -> Result<()> {
    let mut gallery = read_gallery(dir)?;
    // Upstream only keeps one item per source page. Let it see the original before crops.
    gallery.items.sort_by_key(|item| item.crop_of.is_some());
    let mut zip = ZipWriter::new(out);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file("index.json", options)?;
    serde_json::to_writer(&mut zip, &gallery)?;
    for item in gallery.items {
        zip.start_file(format!("images/{}.{}", item.id, item.ext), options)?;
        std::io::copy(&mut File::open(image_path(dir, &item))?, &mut zip)?;
    }
    zip.finish()?;
    Ok(())
}
pub(super) fn export(app: &AppHandle, dir: &Path) -> Result<Value> {
    let Some(path) = choose(app, "gallery-backup.zip", "zip", true)? else {
        return Ok(Value::Null);
    };
    let _guard = write_guard(dir)?;
    atomic(&path, |file| write_zip(dir, file))?;
    Ok(json!(true))
}

// Only generated, validated names are ever written. Do not extract paths supplied by the ZIP.
fn from_zip(dir: &Path, file: File) -> Result<Value> {
    let mut zip = ZipArchive::new(file)?;
    ensure!(zip.len() <= 100_000, "备份条目过多");
    let mut names = HashMap::new();
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let path = entry.name().replace('\\', "/");
        ensure!(
            !path.split('/').any(|part| part == "..") && names.insert(path, i).is_none(),
            "备份包含重复或无效路径"
        );
    }
    let mut indices = names
        .keys()
        .filter(|key| key.as_str() == "index.json" || key.ends_with("/index.json"));
    let name = indices
        .next()
        .ok_or_else(|| eyre!("找不到画廊 index.json"))?;
    ensure!(indices.next().is_none(), "压缩包内有多个画廊");
    let prefix = name.trim_end_matches("index.json");
    let incoming: Gallery =
        serde_json::from_slice(&read_limited(zip.by_index(names[name])?, MAX_JSON)?)?;
    merge(dir, incoming, |id| {
        for ext in ["jpg", "png", "webp", "gif", "jpeg"] {
            if let Some(&pos) = names.get(&format!("{prefix}images/{id}.{ext}")) {
                return read_limited(zip.by_index(pos)?, MAX_IMAGE);
            }
        }
        Err(eyre!("备份缺少图片 {id}"))
    })
}
fn from_folder(dir: &Path, folder: &Path) -> Result<Value> {
    let source = folder.canonicalize()?;
    let index = source.join("index.json").canonicalize()?;
    ensure!(index.starts_with(&source), "目录无效");
    let incoming: Gallery = read_json(&index)?;
    merge(dir, incoming, |id| {
        for ext in ["jpg", "png", "webp", "gif", "jpeg"] {
            let path = source.join("images").join(format!("{id}.{ext}"));
            if path.try_exists()? {
                let path = path.canonicalize()?;
                ensure!(
                    path.starts_with(&source) && path.is_file(),
                    "备份图片路径无效"
                );
                return read_limited(File::open(path)?, MAX_IMAGE);
            }
        }
        Err(eyre!("备份缺少图片 {id}"))
    })
}
fn merge(
    dir: &Path,
    incoming: Gallery,
    mut load: impl FnMut(&str) -> Result<Vec<u8>>,
) -> Result<Value> {
    ensure!(incoming.version == 1, "不支持的画廊版本");
    let _guard = write_guard(dir)?;
    let mut gallery = read_gallery(dir)?;
    let before = gallery.items.len();
    let total = incoming.items.len();
    let mut seen = HashSet::new();
    let mut bytes = 0u64;
    let result = (|| -> Result<()> {
        for mut item in incoming.items {
            validate_item(&item)?;
            ensure!(
                seen.insert(item.id.to_ascii_lowercase()),
                "备份内有重复的图片编号"
            );
            if gallery.items.iter().any(|old| {
                old.id.eq_ignore_ascii_case(&item.id)
                    || (old.crop_of.is_none()
                        && item.crop_of.is_none()
                        && same_page(&old.origin, &item.origin))
            }) {
                continue;
            }
            let data = load(&item.id)?;
            bytes += data.len() as u64;
            ensure!(bytes <= 16 * 1024 * 1024 * 1024, "本次导入超过 16 GiB");
            let (image, ext) = decode(&data)?;
            ensure!(
                (item.width, item.height) == (image.width(), image.height()),
                "图片与索引尺寸不匹配"
            );
            item.ext = ext.to_owned();
            stage(dir, &item, &data, &image)?;
            gallery.items.push(item);
        }
        if gallery.items.len() > before {
            let mut sorted = gallery.items.clone();
            sorted.sort_by_key(|v| std::cmp::Reverse(v.created_at));
            write_json(
                &dir.join("index.json"),
                &Gallery {
                    version: 1,
                    items: sorted,
                },
            )?;
        }
        Ok(())
    })();
    if let Err(err) = result {
        for item in &gallery.items[before..] {
            discard(dir, item);
        }
        return Err(err);
    }
    Ok(json!({"added":gallery.items.len()-before,"total":total}))
}
pub(super) fn import(app: &AppHandle, dir: &Path, folder: bool) -> Result<Value> {
    if folder {
        let Some(path) = app.dialog().file().blocking_pick_folder() else {
            return Ok(Value::Null);
        };
        from_folder(dir, &path.into_path()?)
    } else {
        let Some(path) = choose(app, "", "zip", false)? else {
            return Ok(Value::Null);
        };
        from_zip(dir, File::open(path)?)
    }
}
