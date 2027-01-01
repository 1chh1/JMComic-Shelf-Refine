//! Local author relationships only. No catalogue, network or collection writes.
use eyre::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{ErrorKind, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};
pub(crate) mod transfer;
pub(crate) mod works;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Request {
    List,
    Set { name: String, following: bool },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    name: String,
    followed_at: u64,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct List {
    version: u8,
    uid: String,
    authors: Vec<Entry>,
}

fn canonical(raw: &str) -> Result<String> {
    ensure!(raw.len() <= 4096, "作者名称过长");
    let value = icu_normalizer::ComposingNormalizer::new_nfkc().normalize(raw);
    // JS trim/whitespace includes BOM. Keep the frontend and stored keys consistent.
    let name = value
        .replace('\u{feff}', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    ensure!(
        !name.is_empty()
            && name.len() <= 1024
            && !name.contains(['/', ','])
            && !value.contains('\u{85}')
            && !name.chars().any(char::is_control),
        "请选择一位有效的作者"
    );
    Ok(name)
}

fn load(path: &Path, uid: &str) -> Result<List> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(List {
                version: 1,
                uid: uid.into(),
                authors: vec![],
            })
        }
        Err(e) => return Err(e.into()),
    };
    let list: List = serde_json::from_slice(&bytes)?;
    ensure!(
        list.version == 1 && list.uid == uid,
        "关注列表版本或账号不匹配"
    );
    let mut seen = HashSet::new();
    let mut last = 9_007_199_254_740_991u64;
    for item in &list.authors {
        ensure!(
            item.followed_at > 0
                && item.followed_at <= last
                && canonical(&item.name)? == item.name
                && seen.insert(&item.name),
            "关注列表数据异常"
        );
        last = item.followed_at;
    }
    Ok(list)
}

fn authorize(active: Option<&str>, uid: &str) -> Result<()> {
    ensure!(
        active == Some(uid)
            && uid
                .parse::<u64>()
                .is_ok_and(|n| n > 0 && n.to_string() == uid),
        "请登录当前账号后重试"
    );
    Ok(())
}

fn run(root: &Path, active: Option<&str>, uid: &str, request: Request) -> Result<List> {
    authorize(active, uid)?;
    let dir = root.join("author-following");
    let path = dir.join(format!("{uid}.json"));
    let Request::Set { name, following } = request else {
        return load(&path, uid);
    };
    let name = canonical(&name)?;
    let _guard = lock_list(&dir, uid)?;
    let mut list = load(&path, uid)?;
    match (list.authors.iter().position(|a| a.name == name), following) {
        (Some(i), false) => {
            list.authors.remove(i);
        }
        (None, true) => {
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
            let followed_at = now.max(list.authors.first().map_or(0, |a| a.followed_at));
            list.authors.insert(0, Entry { name, followed_at });
        }
        _ => return Ok(list),
    }
    atomic_write(&path, &serde_json::to_vec(&list)?)?;
    Ok(list)
}

fn lock_list(dir: &Path, uid: &str) -> Result<File> {
    fs::create_dir_all(dir)?;
    // Keep the lock separate from the atomically replaced file across desktop processes.
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(format!("{uid}.lock")))?;
    lock.try_lock()
        .map_err(|_| eyre::eyre!("关注列表忙，请稍后重试"))?;
    Ok(lock)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp =
        tempfile::NamedTempFile::new_in(path.parent().ok_or_else(|| eyre::eyre!("文件位置无效"))?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(&path)?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn author_following(
    app: AppHandle,
    uid: String,
    request: Request,
) -> Result<List, String> {
    with_account(&app, &uid, |root| run(root, Some(&uid), &uid, request)).await
}

async fn with_account<T>(
    app: &AppHandle,
    uid: &str,
    action: impl FnOnce(&Path) -> Result<T>,
) -> Result<T, String> {
    // Hold the active identity through the final rename. Never accept an arbitrary UID from JS.
    #[cfg(desktop)]
    let result = {
        let profile = app.state::<crate::account_profiles::AccountProfile>();
        let account = crate::local_classification::FAVORITE_ACCOUNT.lock().await;
        authorize(account.uid().ok(), uid).and_then(|_| action(profile.shared_data_dir()))
    };
    #[cfg(target_os = "android")]
    let result = {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|_| "无法访问关注列表目录")?;
        let state = app.state::<crate::mobile_accounts::Active>();
        let account = state.read();
        authorize(account.0.as_deref(), uid).and_then(|_| action(&root))
    };
    result.map_err(|e| {
        if e.is::<std::io::Error>()
            || e.is::<serde_json::Error>()
            || e.is::<tempfile::PersistError>()
        {
            "关注列表读写失败，请检查存储空间或文件完整性".into()
        } else {
            e.to_string()
        }
    })
}

#[cfg(test)]
mod tests;
