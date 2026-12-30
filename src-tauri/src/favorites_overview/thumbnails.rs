//! Separate, offline-only overview thumbnails. A reset rotates the directory name;
//! a slow download from an older generation can never populate the new overview.
use super::*;
use crate::{covers, jm_client::IMAGE_DOMAIN, reader};
use std::{fs, io::Write, path::PathBuf};
use uuid::Uuid;

const WIDTH: u32 = 320;
const CONCURRENCY: usize = 4;
const PREFIX: &str = "favorites-overview-covers-";

fn key(epoch: &str) -> eyre::Result<&str> {
    if epoch.is_empty() || epoch == "initial" {
        return Ok("initial");
    }
    ensure!(
        Uuid::parse_str(epoch).is_ok_and(|id| id.to_string() == epoch),
        "无效的总览版本"
    );
    Ok(epoch)
}

fn checked_directory(root: &Path, epoch: &str) -> eyre::Result<PathBuf> {
    let path = root.join(format!("{PREFIX}{}", key(epoch)?));
    match fs::symlink_metadata(&path) {
        Ok(meta) => {
            ensure!(meta.is_dir() && !meta.is_symlink(), "总览封面目录异常");
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                ensure!(
                    meta.file_attributes() & 0x400 == 0,
                    "不能使用重定向的封面目录"
                );
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(path)
}
fn parse_id(name: &str) -> Option<i64> {
    let number = name.strip_suffix(".jpg")?;
    let id = number.parse::<i64>().ok()?;
    (id > 0 && id.to_string() == number).then_some(id)
}
fn entries(dir: &Path) -> eyre::Result<Vec<i64>> {
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    let mut ids = Vec::new();
    for file in fs::read_dir(dir)? {
        let file = file?;
        if file.file_type()?.is_file() {
            if let Some(id) = file.file_name().to_str().and_then(parse_id) {
                ids.push(id);
            }
        }
    }
    Ok(ids)
}

pub(crate) fn response(app: &AppHandle, path: &str) -> Option<tauri::http::Response<Vec<u8>>> {
    let rest = path.strip_prefix("/overview-cover/")?;
    let read = || -> Option<Vec<u8>> {
        let (epoch, name) = rest.split_once('/')?;
        let id = parse_id(name)?;
        let profile = app.state::<AccountProfile>();
        let file = checked_directory(profile.shared_data_dir(), epoch)
            .ok()?
            .join(format!("{id}.jpg"));
        let meta = fs::symlink_metadata(&file).ok()?;
        if !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
            return None;
        }
        fs::read(file).ok()
    };
    let mut response = match read() {
        Some(bytes) => reader::image_response(bytes, "image/jpeg"),
        None => reader::not_found("overview thumbnail unavailable"),
    };
    response.headers_mut().insert(
        tauri::http::header::CACHE_CONTROL,
        tauri::http::HeaderValue::from_static("no-store"),
    );
    Some(response)
}

#[tauri::command(async)]
pub(crate) fn overview_cover_index(app: AppHandle, epoch: String) -> Result<Vec<i64>, String> {
    let profile = app.state::<AccountProfile>();
    checked_directory(profile.shared_data_dir(), &epoch)
        .and_then(|dir| entries(&dir))
        .map_err(|e| e.to_string())
}

fn activate(dir: &Path) -> eyre::Result<()> {
    fs::create_dir_all(dir)?;
    let marker = dir.join(".active");
    if !marker.try_exists()? {
        File::create_new(&marker)?;
    }
    ensure!(fs::symlink_metadata(marker)?.is_file(), "封面标记异常");
    Ok(())
}

fn store(root: &Path, dir: &Path, id: i64, data: &[u8]) -> eyre::Result<()> {
    ensure!(
        id > 0
            && data.starts_with(&[0xff, 0xd8])
            && data.ends_with(&[0xff, 0xd9])
            && data.len() <= 2 * 1024 * 1024,
        "封面格式错误"
    );
    let _guard = lock_archive(root)?;
    ensure!(dir.join(".active").is_file(), "总览已清空");
    let dest = dir.join(format!("{id}.jpg"));
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(data)?;
    temp.persist(dest)?;
    Ok(())
}

async fn fetch(app: AppHandle, dir: PathBuf, id: i64, repair: bool) -> eyre::Result<i64> {
    let path = dir.join(format!("{id}.jpg"));
    if !repair && path.is_file() {
        return Ok(id);
    }
    let cached = if repair {
        None
    } else {
        covers::existing_thumbnail(&app, id)
    };
    let data = if let Some(bytes) = cached {
        bytes
    } else {
        let url = format!("https://{IMAGE_DOMAIN}/media/albums/{id}_3x4.jpg");
        let (bytes, _) = app.get_jm_client().get_img_data_and_format(&url).await?;
        ensure!(bytes.len() <= 8 * 1024 * 1024, "封面过大");
        tokio::task::spawn_blocking(move || covers::resize_cover(&bytes, WIDTH)).await??
    };
    let profile = app.state::<AccountProfile>();
    store(profile.shared_data_dir(), &dir, id, &data)?;
    Ok(id)
}

#[tauri::command]
pub(crate) async fn fetch_overview_covers(
    app: AppHandle,
    epoch: String,
    ids: Vec<i64>,
    repair: BTreeSet<i64>,
) -> Result<Vec<i64>, String> {
    let run = async {
        ensure!(
            ids.len() <= 40 && ids.iter().all(|id| *id > 0),
            "封面请求无效"
        );
        let (dir, mut pending) = {
            let profile = app.state::<AccountProfile>();
            let root = profile.shared_data_dir();
            let _guard = lock_archive(root)?;
            let archive = current_archive(&app)?;
            ensure!(archive.epoch == epoch, "总览已清空，请刷新本地档案");
            let dir = checked_directory(root, &epoch)?;
            activate(&dir)?;
            let mut seen = BTreeSet::new();
            let ids = ids
                .into_iter()
                .filter(|id| seen.insert(*id) && archive.contains(*id))
                .collect::<Vec<_>>();
            (dir, ids.into_iter())
        };
        let mut tasks = tokio::task::JoinSet::new();
        let mut saved = Vec::new();
        loop {
            while tasks.len() < CONCURRENCY {
                let Some(id) = pending.next() else { break };
                if !dir.join(".active").is_file() {
                    break;
                }
                tasks.spawn(fetch(app.clone(), dir.clone(), id, repair.contains(&id)));
            }
            match tasks.join_next().await {
                Some(Ok(Ok(id))) => saved.push(id),
                Some(_) => {}
                None => break,
            }
        }
        Ok(saved)
    };
    run.await.map_err(|e: eyre::Report| e.to_string())
}

fn reset(root: &Path, epoch: &str) -> eyre::Result<Archive> {
    // Coordinate with synchronization, cross-account operations and all thumbnail writers.
    let _exclusive = changes::guard(root, true)?;
    let _lock = lock_archive(root)?;
    let previous = load(root)?;
    ensure!(previous.epoch == epoch, "其他窗口已清空总览，请刷新后重试");
    let dir = checked_directory(root, epoch)?;
    let old_files = entries(&dir)?;
    let blank = Archive::from_overview(Overview {
        epoch: Uuid::new_v4().to_string(),
        ..Default::default()
    })?;
    // An empty v3 file prevents automatic import of legacy v1/v2 archives.
    write_file(&root.join(FILE_NAME), &blank)?;
    let mut failures = 0;
    let active = dir.join(".active");
    if active.is_file() && fs::remove_file(&active).is_err() {
        failures += 1;
    }
    for id in old_files {
        if fs::remove_file(dir.join(format!("{id}.jpg"))).is_err() {
            failures += 1;
        }
    }
    let _ = fs::remove_dir(&dir);
    ensure!(
        failures == 0,
        "总览记录已清空，但有 {failures} 张封面被占用，未能删除"
    );
    Ok(blank)
}

#[tauri::command(async)]
pub(crate) fn clear_favorites_overview(app: AppHandle, epoch: String) -> Result<Archive, String> {
    reset(app.state::<AccountProfile>().shared_data_dir(), &epoch).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_jpeg() -> Vec<u8> {
        let mut bytes = vec![];
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .encode_image(&image::RgbImage::new(30, 40))
            .unwrap();
        bytes
    }
    #[test]
    fn clear_empties_overview_only_and_rejects_late_cover_writes() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let mut overview = Overview::default();
        let book = crate::responses::GetComicRespData {
            id: 42,
            name: "book".into(),
            tags: vec!["old".into()],
            ..Default::default()
        };
        changes::apply(&mut overview, "1", "example", 42, Some(&book));
        overview.hidden.insert(42);
        let archive = Archive::from_overview(overview).unwrap();
        write_file(&root.join(PREVIOUS_FILE), &archive).unwrap();
        for f in [
            "session.json",
            "classification.json",
            "gallery.zip",
            "favorites-index-1.json",
            "overview-pending-42.lock",
            "export.json",
        ] {
            fs::write(root.join(f), "keep").unwrap();
        }
        let dir = checked_directory(root, "").unwrap();
        activate(&dir).unwrap();
        store(root, &dir, 42, &test_jpeg()).unwrap();
        store(root, &dir, 42, &test_jpeg()).unwrap();
        assert_eq!(entries(&dir).unwrap(), [42]);
        let blank = reset(root, "").unwrap();
        let reloaded = load(root).unwrap();
        assert!(!blank.epoch.is_empty() && blank.epoch == reloaded.epoch);
        assert!(
            reloaded.accounts.is_empty()
                && reloaded.changes.is_empty()
                && reloaded.tags.is_empty()
                && reloaded.hidden.is_empty()
                && reloaded.imported.is_empty()
        );
        assert!(entries(&dir).unwrap().is_empty());
        assert!(store(root, &dir, 42, &test_jpeg()).is_err());
        assert!(reset(root, "").is_err());
        assert!(read_file(&root.join(PREVIOUS_FILE))
            .unwrap()
            .accounts
            .contains_key("1"));
        for f in [
            "session.json",
            "classification.json",
            "gallery.zip",
            "favorites-index-1.json",
            "overview-pending-42.lock",
            "export.json",
        ] {
            assert_eq!(fs::read_to_string(root.join(f)).unwrap(), "keep");
        }
    }
    #[test]
    fn cache_paths_are_numeric_and_must_stay_in_scope() {
        assert!(key("../somewhere").is_err());
        for s in ["../1.jpg", "0.jpg", "-1.jpg", "1.png", "a.jpg", "01.jpg"] {
            assert!(parse_id(s).is_none());
        }
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let dir = checked_directory(root, "").unwrap();
        activate(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "untouched").unwrap();
        assert!(store(root, &dir, 1, b"no jpeg").is_err());
        assert!(store(root, &dir, 1, &test_jpeg()).is_ok());
        let blank = reset(root, "").unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("notes.txt")).unwrap(),
            "untouched"
        );
        assert!(!dir.join("1.jpg").exists());
        assert!(store(root, &dir, 2, &test_jpeg()).is_err());
        assert_ne!(dir, checked_directory(root, &blank.epoch).unwrap());
    }
    #[test]
    fn concurrent_sync_blocks_clear_and_import_does_not_restore_old_epoch() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let lock = changes::guard(root, false).unwrap();
        assert!(reset(root, "").is_err());
        assert!(!root.join(FILE_NAME).exists());
        drop(lock);
        let blank = reset(root, "").unwrap();
        let mut current = load(root).unwrap();
        let mut incoming = Overview::default();
        incoming.hidden.insert(31);
        changes::merge_import(&mut current, incoming);
        assert_eq!(current.epoch, blank.epoch);
        assert!(current.hidden.contains(&31));
    }
    #[test]
    fn thumbnail_is_a_small_jpeg() {
        let bytes = covers::resize_cover(&test_jpeg(), WIDTH).unwrap();
        let image = image::load_from_memory(&bytes).unwrap();
        assert_eq!(image.width(), WIDTH);
        assert!(image.height() <= 427);
    }
}
