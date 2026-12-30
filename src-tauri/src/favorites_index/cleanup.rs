use std::collections::HashSet;

use tauri::AppHandle;
use tokio::sync::Mutex;

use super::{load_index_file, save_index_file, FavoriteFolderRespData, INDEX_WRITE_LOCK};
use crate::{extensions::AppHandleExt, local_classification::FAVORITE_ACCOUNT};

// 一次只核实一个快照。普通翻页不等后台清理，也不会因为清理失败而报错。
static CHECKING: Mutex<()> = Mutex::const_new(());

fn folder_ids(uid: &str, folders: &[FavoriteFolderRespData]) -> Option<HashSet<String>> {
    // 空列表也可能来自暂时异常的接口。宁可保留旧索引，也不据此清空全部分组。
    if folders.is_empty() {
        return None;
    }
    let mut ids = HashSet::from(["0".to_owned()]);
    for folder in folders {
        let id = folder.fid.parse::<i64>().ok()?;
        if folder.uid != uid
            || id <= 0
            || id.to_string() != folder.fid
            || !ids.insert(folder.fid.clone())
        {
            return None;
        }
    }
    Some(ids)
}

pub(crate) fn check_removed_folders(app: &AppHandle, folders: &[FavoriteFolderRespData]) {
    let Ok(guard) = CHECKING.try_lock() else {
        return;
    };
    let Some(uid) = folders.first().map(|f| f.uid.clone()) else {
        return;
    };
    let Some(valid) = folder_ids(&uid, folders) else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _guard = guard;
        if let Err(err) = check(&app, &uid, valid).await {
            tracing::debug!(message = %err, "未能核实收藏夹，保留原索引");
        }
    });
}

async fn check(app: &AppHandle, uid: &str, valid: HashSet<String>) -> eyre::Result<()> {
    let _guard = crate::favorites_overview::shared_guard(app)?;
    FAVORITE_ACCOUNT.lock().await.require(uid)?;
    let candidates: Vec<_> = load_index_file(app, uid)
        .into_iter()
        .filter(|(key, _)| !valid.contains(key) && key.parse::<i64>().is_ok_and(|id| id > 0))
        .collect();
    if candidates.is_empty() {
        return Ok(());
    }
    // 只有缺少已建索引的文件夹时才发复核请求，固定登录线路并核对所属账号。
    let client = app.get_jm_client().inner().clone();
    let domain = client.verified_favorite_line(uid).await?;
    let page = client.get_verified_favorite_page(&domain, 0, 1).await?;
    if folder_ids(uid, &page.folder_list).as_ref() != Some(&valid)
        || !client.favorite_line_matches(&domain, uid).await
    {
        return Ok(());
    }
    let account = FAVORITE_ACCOUNT.lock().await;
    account.require(uid)?;
    let _guard = INDEX_WRITE_LOCK.lock().await;
    let mut latest = load_index_file(app, uid);
    let before = latest.len();
    for (key, index) in candidates {
        // 核实期间新建或更新的索引不动。
        if latest.get(&key) == Some(&index) {
            latest.remove(&key);
        }
    }
    if before != latest.len() {
        save_index_file(app, uid, &latest)?;
    }
    Ok(())
}
