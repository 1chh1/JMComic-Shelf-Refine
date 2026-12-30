use super::*;
use image::{DynamicImage, ImageFormat, ImageReader};
use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

#[cfg(desktop)]
mod backup;
const MAX_IMAGE: u64 = 96 * 1024 * 1024;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Origin {
    comic_id: i64,
    comic_title: String,
    chapter_id: i64,
    chapter_title: String,
    page_index: usize,
    #[serde(default)]
    chapter_index: usize,
}
#[derive(Deserialize)]
pub(crate) struct Page {
    token: u32,
    #[serde(flatten)]
    origin: Origin,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    gallery_id: String,
    #[serde(flatten)]
    origin: Origin,
    width: u32,
    height: u32,
    created_at: u64,
    #[serde(default)]
    updated_at: u64,
    #[serde(default)]
    crop_of: Option<String>,
    #[serde(default)]
    owners: Vec<String>,
    #[serde(default)]
    ext: String,
}
#[derive(Serialize, Deserialize)]
struct Gallery {
    version: u32,
    items: Vec<Item>,
}

fn valid_id(id: &str) -> bool {
    Uuid::parse_str(id).is_ok()
        && id.len() == 36
        && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}
fn valid_ext(ext: &str) -> bool {
    matches!(ext, "jpg" | "webp" | "gif" | "png")
}
fn validate_item(item: &Item) -> Result<()> {
    ensure!(
        valid_id(&item.id)
            && item.gallery_id == "default"
            && item.origin.comic_id >= 0
            && item.origin.chapter_id >= 0
            && item.origin.page_index < 10_000_000
            && item
                .owners
                .iter()
                .all(|s| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit()))
            && item.crop_of.as_ref().is_none_or(|s| valid_id(s)),
        "画廊条目格式不支持"
    );
    Ok(())
}
fn read_gallery(dir: &Path) -> Result<Gallery> {
    let path = dir.join("index.json");
    if !path.try_exists()? {
        return Ok(Gallery {
            version: 1,
            items: vec![],
        });
    }
    let index: Gallery = read_json(&path)?;
    ensure!(index.version == 1, "画廊版本不支持");
    let mut seen = HashSet::new();
    for item in &index.items {
        validate_item(item)?;
        ensure!(
            valid_ext(&item.ext) && seen.insert(item.id.to_ascii_lowercase()),
            "画廊索引异常，已保留原数据"
        );
    }
    Ok(index)
}
fn image_path(dir: &Path, item: &Item) -> PathBuf {
    dir.join("images").join(format!("{}.{}", item.id, item.ext))
}
fn thumb_path(dir: &Path, id: &str) -> PathBuf {
    dir.join("thumbs").join(format!("{id}.jpg"))
}
fn discard(dir: &Path, item: &Item) {
    let _ = fs::remove_file(image_path(dir, item));
    let _ = fs::remove_file(thumb_path(dir, &item.id));
}
fn decode(bytes: &[u8]) -> Result<(DynamicImage, &'static str)> {
    ensure!(bytes.len() as u64 <= MAX_IMAGE, "图片过大");
    let format = image::guess_format(bytes)?;
    let ext = match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Gif => "gif",
        ImageFormat::WebP => "webp",
        _ => return Err(eyre!("暂不支持此图片格式")),
    };
    let (w, h) = ImageReader::with_format(Cursor::new(bytes), format).into_dimensions()?;
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 60_000_000 && w <= 65535 && h <= 65535,
        "图片尺寸超出安全范围"
    );
    Ok((
        image::load_from_memory_with_format(bytes, format).wrap_err("图片不可读取")?,
        ext,
    ))
}
fn stage(dir: &Path, item: &Item, data: &[u8], decoded: &DynamicImage) -> Result<()> {
    let dest = image_path(dir, item);
    let thumb = thumb_path(dir, &item.id);
    ensure!(
        !dest.try_exists()? && !thumb.try_exists()?,
        "图片文件已存在，请刷新画廊"
    );
    atomic(&thumb, |file| {
        decoded
            .thumbnail(360, 480)
            .to_rgb8()
            .write_to(file, ImageFormat::Jpeg)?;
        Ok(())
    })?;
    if let Err(e) = atomic(&dest, |file| {
        file.write_all(data)?;
        Ok(())
    }) {
        let _ = fs::remove_file(thumb);
        return Err(e);
    }
    Ok(())
}
fn same_page(a: &Origin, b: &Origin) -> bool {
    a.comic_id == b.comic_id
        && (a.comic_id > 0 || a.comic_title == b.comic_title)
        && a.page_index == b.page_index
        && a.chapter_id == b.chapter_id
        && (a.chapter_id > 0
            || (a.chapter_index == b.chapter_index && a.chapter_title == b.chapter_title))
}
fn insert(
    dir: &Path,
    mut index: Gallery,
    origin: Origin,
    data: &[u8],
    crop_of: Option<String>,
    owner: Option<String>,
) -> Result<Value> {
    let (decoded, ext) = decode(data)?;
    let old = if crop_of.is_none() {
        index
            .items
            .iter()
            .position(|v| v.crop_of.is_none() && same_page(&v.origin, &origin))
            .map(|pos| index.items.remove(pos))
    } else {
        None
    };
    let mut owners = old.as_ref().map(|v| v.owners.clone()).unwrap_or_default();
    if let Some(uid) = owner {
        if !owners.contains(&uid) {
            owners.push(uid);
        }
    }
    let item = Item {
        id: Uuid::new_v4().to_string(),
        gallery_id: "default".into(),
        origin,
        width: decoded.width(),
        height: decoded.height(),
        created_at: now(),
        updated_at: now(),
        crop_of,
        owners,
        ext: ext.to_owned(),
    };
    validate_item(&item)?;
    stage(dir, &item, data, &decoded)?;
    index.items.insert(0, item.clone());
    if let Err(e) = write_json(&dir.join("index.json"), &index) {
        discard(dir, &item);
        return Err(e);
    }
    if let Some(previous) = &old {
        discard(dir, previous);
    }
    Ok(json!({"item":item,"replaced":old.is_some()}))
}
fn find(index: &Gallery, id: &str) -> Result<Item> {
    index
        .items
        .iter()
        .find(|v| v.id == id)
        .cloned()
        .ok_or_else(|| eyre!("图片已更新或删除，请刷新画廊"))
}
#[cfg(desktop)]
fn save_as(app: &AppHandle, origin: &Origin, ext: &str, data: &[u8]) -> Result<Value> {
    let name = format!(
        "JM{}-{}-{}.{}",
        origin.comic_id,
        origin.chapter_id,
        origin.page_index + 1,
        ext
    );
    let Some(path) = choose(app, &name, ext, true)? else {
        return Ok(Value::Null);
    };
    atomic(&path, |file| {
        file.write_all(data)?;
        Ok(())
    })?;
    Ok(json!(true))
}
fn write_guard(dir: &Path) -> Result<File> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("gallery.lock"))?;
    file.lock()?;
    Ok(file)
}
fn crop(
    dir: &Path,
    index: Gallery,
    id: &str,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    owner: Option<String>,
) -> Result<Value> {
    let src = find(&index, id)?;
    let bytes = read_limited(File::open(image_path(dir, &src))?, MAX_IMAGE)?;
    let data = cropped_png(&bytes, x, y, width, height)?;
    insert(dir, index, src.origin, &data, Some(src.id), owner)
}
fn cropped_png(bytes: &[u8], x: u32, y: u32, width: u32, height: u32) -> Result<Vec<u8>> {
    let (decoded, _) = decode(bytes)?;
    ensure!(
        width > 0
            && height > 0
            && x.checked_add(width).is_some_and(|v| v <= decoded.width())
            && y.checked_add(height).is_some_and(|v| v <= decoded.height()),
        "裁剪区域超出图片"
    );
    let mut data = Cursor::new(Vec::new());
    decoded
        .crop_imm(x, y, width, height)
        .write_to(&mut data, ImageFormat::Png)?;
    Ok(data.into_inner())
}
pub(super) fn execute(app: &AppHandle, dir: &Path, action: Action) -> Result<Value> {
    fs::create_dir_all(dir.join("images"))?;
    fs::create_dir_all(dir.join("thumbs"))?;
    match action {
        Action::Gallery => Ok(json!(read_gallery(dir)?.items)),
        #[cfg(desktop)]
        Action::ExportGallery => backup::export(app, dir),
        #[cfg(desktop)]
        Action::ImportGallery { folder } => backup::import(app, dir, folder),
        #[cfg(desktop)]
        Action::SaveImage { id } => {
            let item = find(&read_gallery(dir)?, &id)?;
            let data = read_limited(File::open(image_path(dir, &item))?, MAX_IMAGE)?;
            save_as(app, &item.origin, &item.ext, &data)
        }
        Action::DeleteImage { id } => {
            let _guard = write_guard(dir)?;
            let mut gallery = read_gallery(dir)?;
            let old = find(&gallery, &id)?;
            gallery.items.retain(|v| v.id != id);
            write_json(&dir.join("index.json"), &gallery)?;
            discard(dir, &old);
            Ok(json!(true))
        }
        #[cfg(desktop)]
        Action::Crop {
            id,
            x,
            y,
            width,
            height,
        } => {
            let owner = FAVORITE_ACCOUNT
                .blocking_lock()
                .uid()
                .ok()
                .map(str::to_owned);
            let _guard = write_guard(dir)?;
            crop(dir, read_gallery(dir)?, &id, x, y, width, height, owner)
        }
        Action::Collect { page } => {
            #[cfg(mobile)]
            let owner = None;
            #[cfg(desktop)]
            let owner = FAVORITE_ACCOUNT
                .blocking_lock()
                .uid()
                .ok()
                .map(str::to_owned);
            // Always use v8's decoded base page, never the upscaled display URL or a screenshot.
            let (data, _) = crate::reader::load_page(app, page.token, page.origin.page_index)
                .ok_or_else(|| eyre!("章节已关闭，请重新打开"))??;
            let _guard = write_guard(dir)?;
            insert(dir, read_gallery(dir)?, page.origin, &data, None, owner)
        }
        #[cfg(desktop)]
        Action::CropPage {
            page,
            x,
            y,
            width,
            height,
        } => {
            let owner = FAVORITE_ACCOUNT
                .blocking_lock()
                .uid()
                .ok()
                .map(str::to_owned);
            let (bytes, _) = crate::reader::load_page(app, page.token, page.origin.page_index)
                .ok_or_else(|| eyre!("章节已关闭，请重新打开"))??;
            let data = cropped_png(&bytes, x, y, width, height)?;
            let _guard = write_guard(dir)?;
            let gallery = read_gallery(dir)?;
            let parent = gallery
                .items
                .iter()
                .find(|v| v.crop_of.is_none() && same_page(&v.origin, &page.origin))
                .map(|v| v.id.clone())
                .unwrap_or_else(|| Uuid::nil().to_string());
            insert(dir, gallery, page.origin, &data, Some(parent), owner)
        }
        #[cfg(desktop)]
        Action::SavePage { page } => {
            let (data, _) = crate::reader::load_page(app, page.token, page.origin.page_index)
                .ok_or_else(|| eyre!("章节已关闭，请重新打开"))??;
            let (_, ext) = decode(&data)?;
            save_as(app, &page.origin, ext, &data)
        }
        _ => Err(eyre!("未知的画廊操作")),
    }
}

pub(crate) fn gallery_response(
    app: &AppHandle,
    path: &str,
) -> Option<tauri::http::Response<Vec<u8>>> {
    let name = path.strip_prefix("/gallery/")?;
    let thumb = name.starts_with("thumb/");
    let name = name.strip_prefix("thumb/").unwrap_or(name);
    let (id, ext) = name.split_once('.')?;
    if !valid_id(id) || !valid_ext(ext) {
        return None;
    }
    let dir = root(app).join("gallery");
    let (path, mime) = if thumb {
        (thumb_path(&dir, id), "image/jpeg")
    } else {
        (
            dir.join("images").join(name),
            match ext {
                "png" => "image/png",
                "gif" => "image/gif",
                "webp" => "image/webp",
                _ => "image/jpeg",
            },
        )
    };
    let bytes = read_limited(File::open(path).ok()?, MAX_IMAGE).ok()?;
    Some(crate::reader::image_response(bytes, mime))
}
