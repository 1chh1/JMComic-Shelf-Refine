//! Android downloads share the existing metadata/index, never a caller-supplied path.
use crate::{
    downloader::download_task_state::DownloadTaskState,
    extensions::AppHandleExt,
    local_index,
    types::{ChapterInfo, Comic},
};
use eyre::{ensure, eyre, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};

const BOOK: &str = "元数据.json";
const CHAPTER: &str = "章节元数据.json";
const OWNER: &str = ".refine-book.json";
const MARK: &str = ".refine83.json";
static EDIT: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

pub fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = tempfile::Builder::new()
        .prefix(".refine-write-")
        .tempfile_in(path.parent().ok_or_else(|| eyre!("目录无效"))?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

fn root(app: &AppHandle) -> Result<PathBuf> {
    let root = app.path().app_data_dir()?.join("漫画下载");
    ensure!(
        app.get_config().read().download_dir == root,
        "仅管理应用私有下载目录"
    );
    fs::create_dir_all(&root)?;
    ensure!(!root.symlink_metadata()?.is_symlink(), "下载目录异常");
    Ok(root)
}

fn direct(root: &Path, path: &Path) -> Result<()> {
    ensure!(
        path.parent() == Some(root) && path.file_name().is_some(),
        "超出私有目录"
    );
    if path.try_exists()? {
        let meta = path.symlink_metadata()?;
        ensure!(
            meta.is_dir()
                && !meta.is_symlink()
                && path.canonicalize()?.parent() == Some(root.canonicalize()?.as_path()),
            "拒绝链接或异常目录"
        );
    } else {
        ensure!(path.symlink_metadata().is_err(), "无效链接");
    }
    Ok(())
}
fn read<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    ensure!(p.symlink_metadata()?.is_file(), "元数据异常");
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Manifest {
    book: i64,
    chapter: i64,
    pages: usize,
    format: String,
}
fn is_staging(path: &Path) -> bool {
    path.file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix(".refine-write-"))
        .is_some_and(|suffix| {
            suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
        })
}
fn numbered(p: &Path) -> Option<usize> {
    let n = p.file_stem()?.to_str()?.parse::<usize>().ok()?;
    (n > 0
        && p.file_stem()?.to_str()? == format!("{n:04}")
        && matches!(
            p.extension()?.to_str()?,
            "jpg" | "jpeg" | "png" | "gif" | "webp"
        ))
    .then_some(n)
}

pub fn stage(dir: &Path, book: i64, chapter: i64, pages: usize, format: &str) -> Result<()> {
    ensure!(pages > 0, "章节没有可下载图片");
    let mark = Manifest {
        book,
        chapter,
        pages,
        format: format.into(),
    };
    if dir.join(MARK).try_exists()? {
        ensure!(
            read::<Manifest>(&dir.join(MARK))? == mark,
            "章节或格式有变化，请取消任务后清理该章节缓存"
        );
    } else {
        ensure!(fs::read_dir(dir)?.next().is_none(), "保留旧下载缓存");
        atomic(&dir.join(MARK), &serde_json::to_vec(&mark)?)?;
    }
    Ok(())
}

pub fn valid_stage(dir: &Path, book: i64, chapter: i64) -> bool {
    matches!(inspect(dir, book, chapter), Ok((_, true, true)))
}

fn inspect(dir: &Path, book: i64, chapter: i64) -> Result<(u64, bool, bool)> {
    let mut pages = Vec::new();
    let mut bytes = 0;
    let managed = dir.join(MARK).try_exists()?;
    let expected = if managed {
        let mark: Manifest = read(&dir.join(MARK))?;
        ensure!(
            mark.book == book && mark.chapter == chapter,
            "下载标识不匹配"
        );
        Some(mark)
    } else {
        None
    };
    for entry in fs::read_dir(dir)? {
        let e = entry?;
        ensure!(e.file_type()?.is_file(), "章节含未知目录或链接");
        let p = e.path();
        bytes += e.metadata()?.len();
        if let Some(n) = numbered(&p) {
            if let Some(mark) = &expected {
                ensure!(
                    n <= mark.pages
                        && p.extension()
                            .is_some_and(|v| v == "gif" || v == mark.format.as_str()),
                    "发现非托管图片"
                );
            }
            if e.metadata()?.len() > 0 {
                pages.push(n);
            }
        } else {
            ensure!(
                e.file_name() == MARK || e.file_name() == CHAPTER || (managed && is_staging(&p)),
                "发现非下载文件，已保留"
            );
        }
    }
    pages.sort_unstable();
    let complete = !pages.is_empty()
        && pages.iter().copied().eq(1..=pages.len())
        && expected.is_none_or(|mark| mark.pages == pages.len());
    Ok((bytes, complete, managed))
}

fn book_dir(root: &Path, id: i64) -> PathBuf {
    root.join(format!("JM-{id}"))
}
fn set_paths(comic: &mut Comic, dir: &Path) -> Result<()> {
    ensure!(
        comic.id > 0 && !comic.chapter_infos.is_empty(),
        "作品信息不完整"
    );
    comic.comic_download_dir = Some(dir.to_owned());
    comic.is_favorite = false;
    comic.liked = false;
    comic.related_list.clear();
    for c in &mut comic.chapter_infos {
        ensure!(c.chapter_id > 0, "章节编号异常");
        c.chapter_download_dir = Some(dir.join(format!("ch-{}", c.chapter_id)));
    }
    Ok(())
}

pub fn restore(
    app: &AppHandle,
    comic: &mut Comic,
    dir: &Path,
    id: i64,
    chapter: i64,
) -> Result<()> {
    let root = root(app)?;
    direct(&root, dir)?;
    ensure!(comic.id == id, "作品编号不匹配");
    set_paths(comic, dir)?;
    check_target(dir, chapter)
}
fn check_target(dir: &Path, id: i64) -> Result<()> {
    let target = dir.join(format!("ch-{id}"));
    direct(dir, &target)?;
    direct(dir, &dir.join(format!(".下载中-ch-{id}")))?;
    ensure!(!target.try_exists()?, "已有本地章节，请先检查本地资源");
    Ok(())
}

fn queue(app: &AppHandle, mut comic: Comic, ids: Vec<i64>) -> Result<Value> {
    let root = root(app)?;
    let dir = local_index::comic_dir_and_name(app, comic.id)
        .map(|v| v.0)
        .unwrap_or_else(|| book_dir(&root, comic.id));
    direct(&root, &dir)?;
    let mut done = std::collections::HashSet::new();
    if dir.try_exists()? {
        let old = if !dir.join(BOOK).try_exists()?
            && dir == book_dir(&root, comic.id)
            && read::<i64>(&dir.join(OWNER)).ok() == Some(comic.id)
        {
            Comic {
                id: comic.id,
                ..Default::default()
            }
        } else {
            Comic::from_metadata(&dir.join(BOOK))?
        };
        ensure!(old.id == comic.id, "目录已被其他作品占用");
        for c in old.chapter_infos {
            if c.is_downloaded == Some(true) {
                done.insert(c.chapter_id);
            }
            if !comic
                .chapter_infos
                .iter()
                .any(|x| x.chapter_id == c.chapter_id)
            {
                comic.chapter_infos.push(c);
            }
        }
    }
    set_paths(&mut comic, &dir)?;
    let manager = app.get_download_manager();
    let mut pending = Vec::new();
    for id in ids {
        if done.contains(&id)
            || pending.contains(&id)
            || manager.download_tasks.read().contains_key(&id)
        {
            continue;
        }
        ensure!(
            comic.chapter_infos.iter().any(|c| c.chapter_id == id),
            "章节不属于该作品"
        );
        check_target(&dir, id)?;
        pending.push(id);
    }
    ensure!(
        !pending.is_empty(),
        "已下载或已有任务，请到任务页查看或重试"
    );
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
        atomic(&dir.join(OWNER), &serde_json::to_vec(&comic.id)?)?;
    }
    comic.save_comic_metadata()?;
    local_index::invalidate();
    manager.enqueue_mobile(comic, &pending)?;
    Ok(json!(pending.len()))
}

fn describe(dir: &Path, comic: Comic) -> Result<Value> {
    let mut bytes = 0;
    let mut parts = vec![];
    for c in &comic.chapter_infos {
        let temp = dir.join(format!(".下载中-ch-{}", c.chapter_id));
        let Some(path) = c
            .chapter_download_dir
            .as_ref()
            .or_else(|| temp.is_dir().then_some(&temp))
        else {
            continue;
        };
        let found = direct(dir, path).and_then(|_| inspect(path, comic.id, c.chapter_id));
        let (size, complete, managed) = found.unwrap_or_default();
        bytes += size;
        parts.push(json!({"id":c.chapter_id,"ready":complete && path!=&temp,"partial":path==&temp,"managed":managed}));
    }
    for name in [BOOK, "cover.jpg"] {
        bytes += dir.join(name).metadata().map(|m| m.len()).unwrap_or(0);
    }
    Ok(json!({"comic":comic,"parts":parts,"bytes":bytes}))
}

// Validate the whole selection before unlinking any file. Never recurse.
fn remove(root: &Path, dir: &Path, id: i64, chapter: Option<i64>) -> Result<()> {
    direct(root, dir)?;
    let comic: Comic = read(&dir.join(BOOK))?;
    ensure!(comic.id == id, "作品编号不匹配");
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for c in comic
        .chapter_infos
        .iter()
        .filter(|c| chapter.is_none_or(|v| v == c.chapter_id))
    {
        for prefix in ["ch-", ".下载中-ch-"] {
            let p = dir.join(format!("{prefix}{}", c.chapter_id));
            if !p.try_exists()? {
                continue;
            }
            direct(dir, &p)?;
            ensure!(inspect(&p, id, c.chapter_id)?.2, "旧章节只读");
            if p.join(CHAPTER).exists() {
                ensure!(
                    read::<ChapterInfo>(&p.join(CHAPTER))?.chapter_id == c.chapter_id,
                    "章节编号异常"
                );
            }
            for e in fs::read_dir(&p)? {
                files.push(e?.path());
            }
            dirs.push(p);
        }
    }
    let whole = chapter.is_none()
        && dir == book_dir(root, id)
        && read::<i64>(&dir.join(OWNER)).ok() == Some(id);
    if whole {
        for e in fs::read_dir(dir)? {
            let e = e?;
            ensure!(
                dirs.contains(&e.path())
                    || (e.file_type()?.is_file()
                        && (e.file_name() == BOOK
                            || e.file_name() == OWNER
                            || e.file_name() == "cover.jpg"
                            || is_staging(&e.path()))),
                "含旧资源或其他文件，已保留"
            );
        }
    }
    ensure!(!dirs.is_empty() || whole, "没有可删除的托管章节");
    files.sort_by_key(|p| p.file_name().is_some_and(|n| n == MARK));
    for f in files {
        fs::remove_file(f)?;
    }
    for d in dirs {
        fs::remove_dir(d)?;
    }
    if whole {
        if dir.join("cover.jpg").try_exists()? {
            fs::remove_file(dir.join("cover.jpg"))?;
        }
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if is_staging(&path) {
                fs::remove_file(path)?;
            }
        }
        fs::remove_file(dir.join(OWNER))?;
        fs::remove_file(dir.join(BOOK))?;
        fs::remove_dir(dir)?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    List,
    Queue { comic: Box<Comic>, ids: Vec<i64> },
    Delete { id: i64, chapter: Option<i64> },
    Failures,
}
fn execute(app: &AppHandle, action: Action) -> Result<Value> {
    let _guard = EDIT.lock();
    let root = root(app)?;
    match action {
        Action::Queue { comic, ids } => queue(app, *comic, ids),
        Action::Failures => {
            let manager = app.get_download_manager();
            let tasks = manager.download_tasks.read();
            let mut errors = json!({});
            for (id, t) in tasks.iter() {
                if *t.state_sender.borrow() == DownloadTaskState::Failed {
                    errors[id.to_string()] = json!(*t.reason.lock());
                }
            }
            Ok(errors)
        }
        Action::List => {
            let mut rows = vec![];
            let mut skipped = 0;
            for (path, _) in local_index::download_metadata_files(app) {
                let Some(dir) = path.parent() else { continue };
                match direct(&root, dir)
                    .and_then(|_| Comic::from_metadata(&path))
                    .and_then(|c| describe(dir, c))
                {
                    Ok(row) => rows.push(row),
                    Err(_) => skipped += 1,
                }
            }
            Ok(json!({"rows":rows,"skipped":skipped}))
        }
        Action::Delete { id, chapter } => {
            let manager = app.get_download_manager();
            let tasks = manager.download_tasks.read();
            ensure!(
                !tasks.values().any(|t| t.comic.id == id
                    && *t.state_sender.borrow() != DownloadTaskState::Completed),
                "请先取消该书未完成的任务"
            );
            let dir = local_index::comic_dir_and_name(app, id)
                .ok_or_else(|| eyre!("找不到本地作品"))?
                .0;
            let result = remove(&root, &dir, id, chapter);
            local_index::invalidate();
            result?;
            let completed: Vec<_> = tasks
                .iter()
                .filter(|(k, t)| t.comic.id == id && chapter.is_none_or(|c| c == **k))
                .map(|(k, _)| *k)
                .collect();
            drop(tasks);
            for k in completed {
                manager.delete_download_task(k, false)?;
            }
            Ok(json!(true))
        }
    }
}

pub fn cover(app: &AppHandle, path: &str) -> Option<tauri::http::Response<Vec<u8>>> {
    let id = path.strip_prefix("/offline-cover/")?.parse().ok()?;
    let dir = local_index::comic_dir_and_name(app, id)?.0;
    direct(&root(app).ok()?, &dir).ok()?;
    let p = dir.join("cover.jpg");
    if !p.symlink_metadata().ok()?.is_file() {
        return None;
    }
    Some(crate::reader::image_response(
        fs::read(p).ok()?,
        "image/jpeg",
    ))
}

#[tauri::command]
pub async fn mobile_resources(
    app: AppHandle,
    action: Action,
) -> std::result::Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || execute(&app, action))
        .await
        .map_err(|_| "本地操作中断".to_string())?
        .map_err(|e| format!("{e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = book_dir(tmp.path(), 42);
        let mut comic = Comic {
            id: 42,
            name: "test".into(),
            chapter_infos: vec![
                ChapterInfo {
                    chapter_id: 3,
                    ..Default::default()
                },
                ChapterInfo {
                    chapter_id: 5,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        set_paths(&mut comic, &dir).unwrap();
        comic.save_comic_metadata().unwrap();
        atomic(&dir.join(OWNER), b"42").unwrap();
        let part = dir.join("ch-5");
        fs::create_dir(&part).unwrap();
        stage(&part, 42, 5, 2, "png").unwrap();
        comic.chapter_infos[1].save_chapter_metadata().unwrap();
        for i in 1..=2 {
            image::RgbImage::new(3, 4)
                .save(part.join(format!("{i:04}.png")))
                .unwrap();
        }
        (tmp, dir, part)
    }
    #[test]
    fn restart_partial_book_keeps_original_indices() {
        let (_tmp, dir, part) = fixture();
        let comic = Comic::from_metadata(&dir.join(BOOK)).unwrap();
        let row = describe(&dir, comic.clone()).unwrap();
        assert_eq!(row["parts"][0]["ready"], true);
        let state = crate::reader::ReaderState::default();
        let reader = crate::reader::open_reader_mixed(&state, &comic, Some(&dir), None).unwrap();
        assert!(reader.chapters[0].online);
        assert!(!reader.chapters[1].online);
        assert_eq!(reader.chapters[1].page_count, 2);
        assert!(check_target(&dir, 5).is_err());
        assert!(check_target(&dir, 3).is_ok());
        fs::remove_file(part.join("0002.png")).unwrap();
        assert!(!valid_stage(&part, 42, 5));
        assert!(!describe(&dir, comic).unwrap()["parts"][0]["ready"]
            .as_bool()
            .unwrap());
    }
    #[test]
    fn deletion_rejects_wrong_owner_unknown_files_and_outside() {
        let (tmp, dir, part) = fixture();
        let outside = tempfile::tempdir().unwrap();
        assert!(direct(tmp.path(), outside.path()).is_err());
        assert!(direct(tmp.path(), &tmp.path().join("../external")).is_err());
        assert!(remove(tmp.path(), &dir, 9, None).is_err());
        for name in ["notes.txt", "0003.png", "0001.webp"] {
            fs::write(part.join(name), b"private").unwrap();
            assert!(remove(tmp.path(), &dir, 42, None).is_err());
            assert!(part.join("0001.png").exists());
            fs::remove_file(part.join(name)).unwrap();
        }
        fs::remove_file(part.join(MARK)).unwrap();
        assert!(remove(tmp.path(), &dir, 42, Some(5)).is_err());
        assert!(part.join("0002.png").exists());
    }
    #[test]
    fn delete_chapter_and_book_keep_gallery_and_tasks() {
        let (tmp, dir, part) = fixture();
        let photo = tmp.path().join("gallery.png");
        fs::copy(part.join("0001.png"), &photo).unwrap();
        let task = tmp.path().join("tasks.json");
        atomic(&task, b"[]").unwrap();
        remove(tmp.path(), &dir, 42, Some(5)).unwrap();
        assert!(dir.join(BOOK).exists() && !part.exists());
        remove(tmp.path(), &dir, 42, None).unwrap();
        assert!(!dir.exists() && photo.exists() && task.exists());
    }
    #[test]
    fn interrupted_stage_is_reusable_but_not_publishable() {
        let (tmp, dir, _part) = fixture();
        let cache = dir.join(".下载中-ch-3");
        fs::create_dir(&cache).unwrap();
        stage(&cache, 42, 3, 3, "jpg").unwrap();
        atomic(&cache.join("0001.jpg"), b"one").unwrap();
        assert!(!valid_stage(&cache, 42, 3));
        assert!(stage(&cache, 42, 3, 2, "jpg").is_err());
        assert!(stage(&cache, 42, 3, 3, "png").is_err());
        stage(&cache, 42, 3, 3, "jpg").unwrap();
        assert_eq!(fs::read(cache.join("0001.jpg")).unwrap(), b"one");
        remove(tmp.path(), &dir, 42, Some(3)).unwrap();
        assert!(dir.join("ch-5").exists());
    }
}
