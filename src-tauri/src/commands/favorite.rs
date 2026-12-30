use std::sync::Arc;

use eyre::eyre;
use tauri::AppHandle;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tracing::instrument;

use crate::comic_tags::{self, FavoritesTagsSnapshot, FetchComicTagsResult};
use crate::errors::{CommandError, CommandResult};
use crate::extensions::AppHandleExt;
use crate::favorites_index::{
    self, BuildFavoritesIndexResult, FavoritesFolderIndex, UpdateFavoritesIndexResult,
};
use crate::local_index;
use crate::responses::FavoriteFolderRespData;

use crate::types::{ComicInFavorite, FavoriteSort, GetFavoriteResult};
use crate::utils;

#[tauri::command]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(comic_id = comic_id))]
pub async fn toggle_favorite(
    app: AppHandle,
    comic_id: i64,
    desired: Option<bool>,
    account_uid: Option<String>,
) -> CommandResult<bool> {
    let jm_client = app.get_jm_client();

    #[cfg(desktop)]
    let mut account = crate::local_classification::FAVORITE_ACCOUNT.lock().await;
    #[cfg(desktop)]
    let uid = account_uid.as_deref().ok_or_else(|| CommandError::from("收藏/取消收藏失败", eyre!("请先登录")))?;
    #[cfg(desktop)]
    {
        account.require(uid).map_err(|err| CommandError::from("收藏/取消收藏失败", err))?;
        account.changed();
    }
    #[cfg(desktop)]
    let _guard = crate::favorites_overview::shared_guard(&app)
        .map_err(|e| CommandError::from("收藏任务繁忙", e))?;
    #[cfg(desktop)]
    if desired.is_none() || comic_id <= 0 {
        return Err(CommandError::from(
            "收藏操作已停止",
            eyre!("请明确指定目标状态"),
        ));
    }
    #[cfg(desktop)]
    crate::favorites_overview::removal::check_pending(&app, uid, comic_id)
        .await
        .map_err(|e| CommandError::from("收藏状态待确认", e))?;
    #[cfg(desktop)]
    let result = jm_client.toggle_favorite_for_account(uid, comic_id, desired).await;
    #[cfg(not(desktop))]
    let result = {
        let uid = account_uid.as_deref().filter(|v| !v.is_empty()).ok_or_else(|| CommandError::from("请先登录",eyre!("缺少账号")))?;
        if desired.is_none() || comic_id<=0 { return Err(CommandError::from("收藏操作已停止",eyre!("缺少目标状态"))); }
        jm_client.toggle_favorite_for_account(uid, comic_id, desired).await
    };
    let (favorited, comic) = result.map_err(|err| CommandError::from("收藏/取消收藏失败", err))?;
    #[cfg(target_os="android")]
    if let Some(uid)=account_uid.as_deref(){
        if let Err(e)=crate::favorites_overview::mobile::record(&app,uid,uid,comic_id,favorited.then_some(&comic)){
            tracing::warn!("移动端总览更新失败: {e}");
            let _=tauri::Emitter::emit(&app,"mobile-library-failed",());
        }
    }

    #[cfg(desktop)]
    if favorited != comic.is_favorite {
        crate::favorites_overview::cross::adjust(&app, uid, favorited);
    }

    // 取消收藏后本地索引里这本也要删掉；索引更新失败不影响这次取消收藏
    if !favorited {
        #[cfg(desktop)]
        if let Err(err) = crate::local_classification::remove_unfavorited(&app, uid, [comic_id].into()).await {
            tracing::error!(err_title = "取消收藏后清理本地分类失败", message = ?err);
        }

        #[cfg(desktop)]
        let removed = favorites_index::remove_comic_for_uid(&app, uid, comic_id).await;
        #[cfg(not(desktop))]
        let removed = favorites_index::remove_comic(&app, comic_id).await;
        if let Err(err) = removed {
            tracing::error!(message = ?err, "取消收藏后删除收藏夹索引失败");
        }
    }

    #[cfg(desktop)]
    if let Err(error) = crate::favorites_overview::record_current(&app, uid, &comic, favorited) {
        tracing::error!(message=?error,"收藏操作已完成，但更新总览失败，请手动同步");
    }
    let _ = tauri::Emitter::emit(&app, "overview-local-changed", ());
    Ok(favorited)
}

#[cfg(desktop)]
#[tauri::command]
pub async fn get_favorite_tags(app: AppHandle, account_uid: String) -> Result<Vec<String>, String> {
    use crate::local_classification::FAVORITE_ACCOUNT;
    let fetch = async {
        FAVORITE_ACCOUNT.lock().await.require(&account_uid)?;
        let tags = app.get_jm_client().favorite_search_tags(&account_uid).await?;
        FAVORITE_ACCOUNT.lock().await.require(&account_uid)?;
        Ok(tags)
    };
    fetch.await.map_err(|err: eyre::Report| err.to_string())
}

#[tauri::command]
#[specta::specta]
#[instrument(level = "error", skip_all)]
pub async fn get_favorite_folders(app: AppHandle) -> CommandResult<Vec<FavoriteFolderRespData>> {
    let jm_client = app.get_jm_client();

    let favorites = jm_client
        .get_favorite_folder(0, 1, FavoriteSort::FavoriteTime)
        .await
        .map_err(|err| CommandError::from("获取收藏夹失败", err))?;

    // 收藏夹列表里就有账号 uid，顺手记给索引用，省掉一次请求
    favorites_index::remember_account_uid(&favorites.folder_list);
    #[cfg(desktop)]
    favorites_index::check_removed_folders(&app, &favorites.folder_list);

    Ok(favorites.folder_list)
}

#[tauri::command]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(comic_id = comic_id, folder_id = folder_id))]
pub async fn move_favorite_to_folder(
    app: AppHandle,
    comic_id: i64,
    folder_id: String,
) -> CommandResult<()> {
    #[cfg(desktop)]
    let _guard = crate::favorites_overview::shared_guard(&app)
        .map_err(|e| CommandError::from("收藏任务繁忙", e))?;
    let jm_client = app.get_jm_client();

    jm_client
        .move_favorite_to_folder(comic_id, &folder_id)
        .await
        .map_err(|err| CommandError::from("移动收藏夹失败", err))?;

    Ok(())
}

#[tauri::command(async)]
#[specta::specta]
#[instrument(
    level = "error",
    skip_all,
    fields(folder_id = folder_id, page = page, sort = ?sort)
)]
pub async fn get_favorite_folder(
    app: AppHandle,
    folder_id: i64,
    page: i64,
    sort: FavoriteSort,
) -> CommandResult<GetFavoriteResult> {
    let jm_client = app.get_jm_client();

    let get_favorite_resp_data = jm_client
        .get_favorite_folder(folder_id, page, sort)
        .await
        .map_err(|err| CommandError::from("获取收藏夹失败", err))?;

    #[cfg(desktop)]
    if page == 1 {
        favorites_index::check_removed_folders(&app, &get_favorite_resp_data.folder_list);
    }
    let get_favorite_result = GetFavoriteResult::from_resp_data(&app, get_favorite_resp_data)
        .map_err(|err| CommandError::from("获取收藏夹失败", err))?;

    Ok(get_favorite_result)
}

#[tauri::command(async)]
#[specta::specta]
#[instrument(level = "error", skip_all)]
pub async fn sync_favorite_folder(app: AppHandle) -> CommandResult<()> {
    // Refresh is read-only: never toggle a real favorite to invalidate server caches.
    get_favorite_folders(app).await.map(|_| ())
}

#[allow(clippy::cast_possible_wrap)]#[tauri::command(async)]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(folder_id = folder_id, sort = ?sort))]
pub async fn get_all_favorite_comics(
    app: AppHandle,
    folder_id: i64,
    sort: FavoriteSort,
) -> CommandResult<Vec<ComicInFavorite>> {
    let jm_client = app.get_jm_client().inner().clone();

    let first_page = jm_client
        .get_favorite_folder(folder_id, 1, sort.clone())
        .await
        .map_err(|err| CommandError::from("获取收藏夹失败", err))?;

    let mut comic_resp_datas = first_page.list;
    let count = first_page.count;
    let total = first_page
        .total
        .parse::<i64>()
        .map_err(|err| CommandError::from("获取收藏夹失败", err))?;
    let page_count = utils::page_count(total, count);

    let sem = Arc::new(Semaphore::new(5));
    let mut join_set = JoinSet::new();
    for page in 2..=page_count {
        let jm_client = jm_client.clone();
        let sem = sem.clone();
        let sort = sort.clone();
        join_set.spawn(async move {
            let _permit = sem.acquire().await?;
            jm_client.get_favorite_folder(folder_id, page, sort).await
        });
    }

    while let Some(result) = join_set.join_next().await {
        let page = match result {
            Ok(Ok(page)) => page,
            Ok(Err(err)) => return Err(CommandError::from("获取收藏夹失败", err)),
            Err(err) => {
                return Err(CommandError::from(
                    "获取收藏夹失败",
                    eyre::Report::from(err),
                ))
            }
        };
        comic_resp_datas.extend(page.list);
    }

    let id_to_dir_map = utils::create_id_to_dir_map(&app)
        .map_err(|err| CommandError::from("获取收藏夹失败", err))?;
    let exported_ids = local_index::exported_id_set(&app);
    let comics = comic_resp_datas
        .into_iter()
        .map(|comic| ComicInFavorite::from_resp_data(comic, &id_to_dir_map, &exported_ids))
        .collect::<eyre::Result<Vec<_>>>()
        .map_err(|err| CommandError::from("获取收藏夹失败", err))?;

    Ok(comics)
}

/// 读本地收藏夹索引；没有索引（或拿不到索引文件）返回 None，不影响收藏夹页
#[tauri::command(async)]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(folder_id = folder_id))]
pub async fn get_favorites_index(app: AppHandle, folder_id: i64) -> Option<FavoritesFolderIndex> {
    favorites_index::get(&app, folder_id).await
}

/// 全量扫描该收藏夹，整层覆盖写入索引
#[tauri::command(async)]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(folder_id = folder_id))]
pub async fn build_favorites_index(
    app: AppHandle,
    folder_id: i64,
) -> CommandResult<BuildFavoritesIndexResult> {
    #[cfg(desktop)]
    let _guard = crate::favorites_overview::shared_guard(&app)
        .map_err(|e| CommandError::from("收藏任务繁忙", e))?;
    favorites_index::build(&app, folder_id)
        .await
        .map_err(|err| CommandError::from("建立收藏夹索引失败", err))
}

/// 增量扫描该收藏夹：从第 1 页往后扫，整页没有新漫画就停
#[tauri::command(async)]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(folder_id = folder_id))]
pub async fn update_favorites_index(
    app: AppHandle,
    folder_id: i64,
) -> CommandResult<UpdateFavoritesIndexResult> {
    #[cfg(desktop)]
    let _guard = crate::favorites_overview::shared_guard(&app)
        .map_err(|e| CommandError::from("收藏任务繁忙", e))?;
    favorites_index::update(&app, folder_id)
        .await
        .map_err(|err| CommandError::from("更新收藏夹索引失败", err))
}

/// 从该账号所有收藏夹层里删掉这本漫画
#[tauri::command(async)]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(comic_id = comic_id))]
pub async fn remove_from_favorites_index(app: AppHandle, comic_id: i64) -> CommandResult<()> {
    #[cfg(desktop)]
    let _guard = crate::favorites_overview::shared_guard(&app)
        .map_err(|e| CommandError::from("收藏任务繁忙", e))?;
    favorites_index::remove_comic(&app, comic_id)
        .await
        .map_err(|err| CommandError::from("更新收藏夹索引失败", err))
}

/// 收藏夹的标签快照：标签云（按出现次数倒序）+ 已经取到标签的每本漫画
/// - 纯本地读缓存，不发请求；没缓存过的本不参与统计
#[tauri::command(async)]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(folder_id = folder_id))]
pub async fn get_favorites_tags(app: AppHandle, folder_id: i64) -> FavoritesTagsSnapshot {
    comic_tags::favorites_snapshot(&app, folder_id).await
}

/// 给这些漫画补标签：最多请求 limit 本（并发 8）
/// - 已经在缓存里、或本地元数据里就有标签的本，一次请求都不发
#[tauri::command(async)]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(limit = limit))]
pub async fn fetch_comic_tags(
    app: AppHandle,
    comic_ids: Vec<i64>,
    limit: usize,
) -> CommandResult<FetchComicTagsResult> {
    comic_tags::fetch_many(&app, comic_ids, limit)
        .await
        .map_err(|err| CommandError::from("获取漫画标签失败", err))
}

/// 这些漫画里，标签命中 words 的 id 列表：标签走同一份缓存，缺的先补抓（最多 limit 本）
/// - 屏蔽词放在后端判断，前端列表接口不带标签也能筛干净
#[tauri::command(async)]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(limit = limit))]
pub async fn blocked_comic_ids(
    app: AppHandle,
    comic_ids: Vec<i64>,
    words: Vec<String>,
    limit: usize,
) -> CommandResult<Vec<i64>> {
    let words: Vec<String> = words
        .into_iter()
        .map(|word| word.trim().to_lowercase())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() || comic_ids.is_empty() {
        return Ok(Vec::new());
    }
    // 补标签失败也不影响已有缓存的部分
    let _ = comic_tags::fetch_many(&app, comic_ids.clone(), limit).await;

    let mut blocked = Vec::new();
    for comic_id in comic_ids {
        let Some(own_tags) = comic_tags::cached(&app, comic_id) else {
            continue;
        };
        let hit = own_tags.iter().any(|tag| {
            let tag = tag.to_lowercase();
            words.iter().any(|word| tag == *word || tag.contains(word.as_str()))
        });
        if hit {
            blocked.push(comic_id);
        }
    }
    Ok(blocked)
}

/// 一本漫画的标签：缓存优先（收藏夹标签筛选和多关键词搜索共用这一份缓存）
#[tauri::command]
#[specta::specta]
#[instrument(level = "error", skip_all, fields(comic_id = comic_id))]
pub async fn get_comic_tags(app: AppHandle, comic_id: i64) -> CommandResult<Vec<String>> {
    comic_tags::tags_of(&app, comic_id)
        .await
        .map_err(|err| CommandError::from("获取漫画信息失败", err))
}
