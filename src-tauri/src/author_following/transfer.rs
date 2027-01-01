//! Portable, account-free snapshots. File paths never come from the WebView.
use super::*;
use serde_json::{json, Value};
use std::{
    io::Read,
    time::{Duration, Instant},
};
use tauri_plugin_dialog::{DialogExt, FilePath};

const FORMAT: &str = "jmcomic-shelf.author-following";
const LIMIT: u64 = 8 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    format: String,
    version: u8,
    authors: Vec<Entry>,
}

fn encode(authors: Vec<Entry>) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(&Archive {
        format: FORMAT.into(),
        version: 1,
        authors,
    })?;
    ensure!(bytes.len() as u64 <= LIMIT, "关注名单超过 8 MiB");
    Ok(bytes)
}
fn decode(reader: impl Read) -> Result<Vec<Entry>> {
    let mut bytes = Vec::new();
    reader.take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= LIMIT, "关注名单超过 8 MiB");
    let mut file: Archive =
        serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
            .map_err(|_| eyre::eyre!("文件损坏或不是关注作者列表"))?;
    ensure!(
        file.format == FORMAT && file.version == 1,
        "不支持的关注列表格式或版本"
    );
    for e in &mut file.authors {
        e.name = canonical(&e.name)?;
        ensure!(
            (1..=8_640_000_000_000_000).contains(&e.followed_at),
            "关注时间无效"
        );
    }
    Ok(file.authors)
}
#[derive(Copy, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Mode {
    Merge,
    Replace,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Transfer {
    Export,
    Preview {
        mode: Mode,
    },
    Confirm {
        token: String,
        mode: Mode,
        acknowledged: bool,
    },
    Cancel {
        token: String,
    },
}

struct Pending {
    token: String,
    mode: Mode,
    start: Instant,
    before: List,
    after: List,
}
static PENDING: parking_lot::Mutex<Option<Pending>> = parking_lot::Mutex::new(None);

fn preview(before: List, mut items: Vec<Entry>, mode: Mode) -> (Pending, Value) {
    let count = items.len();
    // Preserve equal-time order. When a file repeats an author, use its latest follow.
    items.sort_by_key(|e| std::cmp::Reverse(e.followed_at));
    let mut incoming = HashSet::new();
    items.retain(|e| incoming.insert(e.name.clone()));
    let existing: HashSet<_> = before.authors.iter().map(|a| a.name.as_str()).collect();
    let added = incoming
        .iter()
        .filter(|n| !existing.contains(n.as_str()))
        .count();
    let overlap = incoming.len() - added;
    let removed = if mode == Mode::Replace {
        existing.len() - overlap
    } else {
        0
    };
    let mut authors = if mode == Mode::Merge {
        let mut merged = before.authors.clone();
        merged.extend(
            items
                .into_iter()
                .filter(|e| !existing.contains(e.name.as_str())),
        );
        merged
    } else {
        items
    };
    authors.sort_by_key(|e| std::cmp::Reverse(e.followed_at));
    let token = uuid::Uuid::new_v4().to_string();
    let report = json!({"token":token,"mode":mode,"count":count,"duplicates":count-incoming.len(),
 "existing":existing.len(),"added":added,"overlap":overlap,"removed":removed,"total":authors.len()});
    let after = List {
        version: 1,
        uid: before.uid.clone(),
        authors,
    };
    (
        Pending {
            token,
            mode,
            start: Instant::now(),
            before,
            after,
        },
        report,
    )
}

fn commit(
    root: &Path,
    uid: &str,
    pending: Pending,
    mode: Mode,
    acknowledged: bool,
) -> Result<usize> {
    ensure!(
        pending.before.uid == uid
            && pending.mode == mode
            && pending.start.elapsed() < Duration::from_secs(600),
        "预览已失效，请重新选择文件"
    );
    ensure!(mode == Mode::Merge || acknowledged, "完整替换需要再次确认");
    let dir = root.join("author-following");
    let _guard = lock_list(&dir, uid)?;
    let path = dir.join(format!("{uid}.json"));
    ensure!(
        load(&path, uid)? == pending.before,
        "本地关注名单已变化，请重新预览"
    );
    let total = pending.after.authors.len();
    if pending.before != pending.after {
        let bytes = serde_json::to_vec(&pending.after)?;
        // A successful merge must still fit the portable format.
        encode(pending.after.authors)?;
        atomic_write(&path, &bytes)?;
    }
    Ok(total)
}

#[cfg(desktop)]
fn read_archive(_: &AppHandle, path: FilePath) -> Result<Vec<Entry>> {
    let path = path.into_path()?;
    ensure!(path.is_file(), "请选择普通文件");
    decode(File::open(path)?)
}
#[cfg(desktop)]
fn save(app: &AppHandle, path: FilePath, bytes: &[u8]) -> Result<()> {
    let path = path.into_path()?;
    ensure!(
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json")),
        "请保存为 .json 文件"
    );
    let parent = path
        .parent()
        .ok_or_else(|| eyre::eyre!("保存位置无效"))?
        .canonicalize()?;
    let profile = app.state::<crate::account_profiles::AccountProfile>();
    let mut roots = vec![
        profile.shared_data_dir().to_owned(),
        app.path().app_data_dir()?,
    ];
    roots.extend(
        profile
            .classification_profiles()?
            .into_iter()
            .map(|(_, _, dir)| dir),
    );
    for root in roots {
        if root.exists() {
            let base = root.canonicalize()?;
            ensure!(
                !parent.starts_with(&base)
                    && !parent
                        .to_string_lossy()
                        .to_lowercase()
                        .starts_with(&(base.to_string_lossy().to_lowercase() + r"\"))
                    && !parent
                        .to_string_lossy()
                        .eq_ignore_ascii_case(&base.to_string_lossy()),
                "请保存到应用数据目录以外"
            );
        }
    }
    atomic_write(&path, bytes)
}
#[cfg(target_os = "android")]
fn document(app: &AppHandle, path: FilePath, write: bool) -> Result<File> {
    use tauri_plugin_fs::{FsExt, OpenOptions};
    ensure!(
        matches!(&path,FilePath::Url(u) if u.scheme()=="content"),
        "请使用系统文件管理器"
    );
    let mut opts = OpenOptions::new();
    if write {
        opts.write(true).truncate(true);
    } else {
        opts.read(true);
    }
    Ok(app.fs().open(path, opts)?)
}
#[cfg(target_os = "android")]
fn read_archive(app: &AppHandle, path: FilePath) -> Result<Vec<Entry>> {
    decode(document(app, path, false)?)
}
#[cfg(target_os = "android")]
fn save(app: &AppHandle, path: FilePath, bytes: &[u8]) -> Result<()> {
    let mut file = document(app, path, true)?;
    file.write_all(bytes)?;
    file.flush()?;
    Ok(())
}

// Search tags are device-wide. Reuse only the system picker and protected file I/O.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchTags {
    format: String,
    version: u8,
    tags: Vec<String>,
    blocked: Vec<String>,
}

fn parse_search_tags(bytes: &[u8]) -> Result<SearchTags, String> {
    let invalid = "搜索标签文件无效或超过 8 MiB";
    if bytes.len() as u64 > LIMIT { return Err(invalid.into()); }
    let file: SearchTags = serde_json::from_slice(bytes).map_err(|_| invalid)?;
    if file.format != "jmcomic-shelf.search-tags" || file.version != 1
        || file.tags.len() > 20000 || file.blocked.len() > 10
        || file.tags.iter().chain(&file.blocked).any(|s| s.trim().is_empty() || s.encode_utf16().count() > 128)
    {
        return Err(invalid.into());
    }
    Ok(file)
}

#[tauri::command]
pub(crate) async fn search_tag_file(app: AppHandle, data: Option<Value>) -> Result<Value, String> {
    let dialog = app.dialog().file().add_filter("JSON", &["json"]);
    let export = data.is_some();
    let path = if export {
        dialog.set_file_name("JMComic-搜索标签.json").blocking_save_file()
    } else {
        dialog.blocking_pick_file()
    };
    let Some(path) = path else { return Ok(Value::Null) };
    let invalid = "搜索标签文件无效或超过 8 MiB";
    let bytes = if let Some(value) = data {
        serde_json::to_vec(&value).map_err(|_| invalid)?
    } else {
        #[cfg(desktop)]
        let input = path.clone().into_path().ok().filter(|p| p.is_file())
            .and_then(|p| File::open(p).ok()).ok_or("无法打开文件")?;
        #[cfg(target_os = "android")]
        let input = document(&app, path.clone(), false).map_err(|_| "无法打开文件")?;
        let mut bytes = Vec::new();
        input.take(LIMIT + 1).read_to_end(&mut bytes).map_err(|_| "读取失败")?;
        bytes
    };
    let file = parse_search_tags(&bytes)?;
    if export {
        save(&app, path, &bytes).map_err(|_| "保存失败，请选择应用目录外的 JSON 文件")?;
        Ok(Value::Bool(true))
    } else {
        serde_json::to_value(file).map_err(|_| invalid.into())
    }
}

fn take(token: &str) -> Option<Pending> {
    let mut slot = PENDING.lock();
    if slot.as_ref().is_some_and(|p| p.token == token) {
        slot.take()
    } else {
        None
    }
}

#[tauri::command]
pub(crate) async fn author_transfer(
    app: AppHandle,
    uid: String,
    request: Transfer,
) -> Result<Value, String> {
    match request {
        Transfer::Cancel { token } => {
            take(&token);
            Ok(Value::Null)
        }
        Transfer::Confirm {
            token,
            mode,
            acknowledged,
        } => {
            let pending = take(&token).ok_or("预览已失效，请重新选择文件")?;
            with_account(&app, &uid, |root| {
                Ok(json!({"total":commit(root,&uid,pending,mode,acknowledged)?}))
            })
            .await
        }
        action => {
            with_account(&app, &uid, |_| Ok(())).await?;
            let dialog = app.dialog().file().add_filter("JSON", &["json"]);
            let selected = if matches!(action, Transfer::Export) {
                dialog
                    .set_file_name("JMComic-作者关注.json")
                    .blocking_save_file()
            } else {
                dialog.blocking_pick_file()
            };
            let Some(path) = selected else {
                return Ok(Value::Null);
            };
            if let Transfer::Preview { mode } = action {
                let items = read_archive(&app, path).map_err(|e| {
                    if e.is::<std::io::Error>() {
                        "无法读取所选文件".to_string()
                    } else {
                        e.to_string()
                    }
                })?;
                with_account(&app, &uid, |root| {
                    let (pending, report) =
                        preview(run(root, Some(&uid), &uid, Request::List)?, items, mode);
                    *PENDING.lock() = Some(pending);
                    Ok(report)
                })
                .await
            } else {
                let (bytes, total) = with_account(&app, &uid, |root| {
                    let list = run(root, Some(&uid), &uid, Request::List)?;
                    let total = list.authors.len();
                    Ok((encode(list.authors)?, total))
                })
                .await?;
                save(&app, path, &bytes).map_err(|e| {
                    if e.is::<std::io::Error>() || e.is::<tempfile::PersistError>() {
                        "导出失败，请检查目标位置和可用空间".to_string()
                    } else {
                        e.to_string()
                    }
                })?;
                Ok(json!({"total":total}))
            }
        }
    }
}

#[cfg(test)]
mod tests;
