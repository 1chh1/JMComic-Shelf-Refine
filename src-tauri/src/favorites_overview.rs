use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{File, OpenOptions},
    io::{BufReader, ErrorKind},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use eyre::{ensure, Context};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::{
    account_profiles::AccountProfile, comic_tags,
    downloader::download_task_state::DownloadTaskState, extensions::AppHandleExt,
    jm_client::JmClient, local_classification::FAVORITE_ACCOUNT, responses::GetFavoriteRespData,
    utils::page_count,
};

const VISIBILITY_LIMIT: usize = 2000;
mod archive;
use archive::{with_local_tags, Archive};
const FILE_NAME: &str = "favorites-overview-v2.json";
const LEGACY_FILE: &str = "favorites-overview.json";
const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    accounts: BTreeMap<String, AccountSnapshot>,
    tags: BTreeMap<i64, Vec<String>>,
    #[serde(skip)]
    imported: BTreeMap<String, crate::local_classification::Classification>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AccountSnapshot {
    username: String,
    synced_at: u64,
    limited: bool,
    #[serde(default)]
    folders: BTreeMap<i64, String>,
    comics: BTreeMap<i64, Membership>,
}

#[derive(Serialize, Deserialize)]
struct Membership {
    title: String,
    author: String,
    folders: BTreeSet<i64>,
    rank: Option<usize>,
    confirmed: bool,
}

fn read_file(path: &Path) -> eyre::Result<Overview> {
    let file = File::open(path)?;
    ensure!(file.metadata()?.len() <= MAX_BYTES, "收藏档案文件过大");
    let json: serde_json::Value =
        serde_json::from_reader(BufReader::new(file)).wrap_err("收藏档案格式无法读取")?;
    let overview: Overview = match json["version"].as_u64() {
        Some(1) => serde_json::from_value(json)?,
        Some(2) => serde_json::from_value::<Archive>(json)?.into_overview()?,
        _ => return Err(eyre::eyre!("当前版本无法读取此收藏档案")),
    };
    ensure!(
        overview.accounts.keys().all(|uid| uid
            .parse::<u64>()
            .is_ok_and(|id| id > 0 && id.to_string() == *uid))
            && overview
                .accounts
                .values()
                .all(|account| account.comics.keys().all(|id| *id > 0))
            && overview.tags.keys().all(|id| *id > 0),
        "收藏档案包含无效的账号或漫画编号"
    );
    Ok(overview)
}

fn load(directory: &Path) -> eyre::Result<Overview> {
    let current = directory.join(FILE_NAME);
    let path = if current.try_exists()? {
        current
    } else {
        directory.join(LEGACY_FILE)
    };
    match read_file(&path) {
        Err(error)
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|err| err.kind() == ErrorKind::NotFound) =>
        {
            Ok(Overview::default())
        }
        result => result,
    }
}

fn write_file(path: &Path, overview: &Archive) -> eyre::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| eyre::eyre!("无法定位档案目录"))?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(staged.as_file_mut(), overview)?;
    ensure!(
        staged.as_file().metadata()?.len() <= MAX_BYTES,
        "合并后的收藏档案过大，已保留原档案"
    );
    staged.as_file().sync_all()?;
    staged.persist(path)?;
    Ok(())
}

fn update(app: &AppHandle, change: impl FnOnce(&mut Overview)) -> eyre::Result<Archive> {
    let profile = app.state::<AccountProfile>();
    let directory = profile.shared_data_dir();
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("favorites-overview.lock"))?;
    lock.lock()?;
    let mut overview = load(directory)?;
    change(&mut overview);
    let mut archive = Archive::from_overview(overview)?;
    write_file(&directory.join(FILE_NAME), &archive)?;
    drop(lock);
    with_local_tags(&profile, &mut archive)?;
    Ok(archive)
}

fn merge_account(older: AccountSnapshot, mut latest: AccountSnapshot) -> AccountSnapshot {
    if latest.limited {
        for (id, mut membership) in older.comics {
            if !latest.comics.contains_key(&id) {
                membership.confirmed = false;
                membership.rank = None;
                latest.comics.insert(id, membership);
            }
        }
        for (id, folder) in older.folders {
            latest.folders.entry(id).or_insert(folder);
        }
    }
    latest
}

fn insert_account(overview: &mut Overview, uid: String, mut snapshot: AccountSnapshot) {
    if let Some(old) = overview.accounts.remove(&uid) {
        snapshot = if snapshot.synced_at >= old.synced_at {
            merge_account(old, snapshot)
        } else {
            merge_account(snapshot, old)
        };
    }
    overview.accounts.insert(uid, snapshot);
}

fn current_archive(app: &AppHandle) -> eyre::Result<Archive> {
    let profile = app.state::<AccountProfile>();
    let mut archive = Archive::from_overview(load(profile.shared_data_dir())?)?;
    with_local_tags(&profile, &mut archive)?;
    Ok(archive)
}

#[tauri::command(async)]
pub(crate) fn get_favorites_overview(app: AppHandle) -> Result<Archive, String> {
    current_archive(&app).map_err(|err| err.to_string())
}

fn append_page(
    response: GetFavoriteRespData,
    comics: &mut BTreeMap<i64, Membership>,
    seen: &mut BTreeSet<i64>,
    folder_id: i64,
    offset: usize,
) -> eyre::Result<()> {
    for (index, comic) in response.list.into_iter().enumerate() {
        let id: i64 = comic.id.parse().wrap_err("收藏列表包含无效的漫画编号")?;
        ensure!(id > 0, "收藏列表包含无效的漫画编号");
        ensure!(seen.insert(id), "同步期间收藏列表顺序发生变化，请重试");
        let membership = comics.entry(id).or_insert_with(|| Membership {
            title: comic.name,
            author: comic.author,
            folders: BTreeSet::new(),
            rank: None,
            confirmed: true,
        });
        if folder_id == 0 {
            membership.rank = Some(offset + index);
        } else {
            membership.folders.insert(folder_id);
        }
    }
    Ok(())
}

async fn scan_folder(
    client: &JmClient,
    domain: &str,
    uid: &str,
    folder_id: i64,
    first: GetFavoriteRespData,
    comics: &mut BTreeMap<i64, Membership>,
) -> eyre::Result<bool> {
    let count = first.count;
    let total: i64 = first.total.parse().wrap_err("无法读取收藏数量")?;
    ensure!(
        first.folder_list.iter().all(|folder| folder.uid == uid),
        "收藏夹所属账号发生变化"
    );
    ensure!(total >= 0 && (total == 0 || count > 0), "收藏分页信息无效");
    let first_ids: Vec<_> = first.list.iter().map(|comic| comic.id.clone()).collect();
    let mut seen = BTreeSet::new();
    append_page(first, comics, &mut seen, folder_id, 0)?;
    let visible = total.min(VISIBILITY_LIMIT as i64);
    let pages = if visible > 0 {
        page_count(visible, count)
    } else {
        1
    };
    for page in 2..=pages {
        let response = client
            .get_verified_favorite_page(domain, folder_id, page)
            .await?;
        ensure!(
            response.count == count && response.total.parse::<i64>()? == total,
            "同步期间收藏数量发生变化，请重试"
        );
        ensure!(
            response.folder_list.iter().all(|folder| folder.uid == uid),
            "同步期间登录账号发生变化"
        );
        let offset = seen.len();
        if response.list.is_empty() {
            break;
        }
        append_page(response, comics, &mut seen, folder_id, offset)?;
    }
    if pages > 1 {
        let latest = client
            .get_verified_favorite_page(domain, folder_id, 1)
            .await?;
        ensure!(
            latest.total.parse::<i64>()? == total
                && latest
                    .list
                    .iter()
                    .map(|comic| &comic.id)
                    .eq(first_ids.iter()),
            "同步期间收藏列表发生变化，请重试"
        );
    }
    Ok(total >= VISIBILITY_LIMIT as i64 || seen.len() != total as usize)
}

#[tauri::command]
pub(crate) async fn sync_favorites_overview(
    app: AppHandle,
    account_uid: String,
) -> Result<Archive, String> {
    let sync = async {
        let account = FAVORITE_ACCOUNT.lock().await;
        account.require(&account_uid)?;
        let id = account_uid.parse::<u64>().wrap_err("无法读取账号编号")?;
        ensure!(id > 0, "无法读取账号编号");
        let client = app.get_jm_client().inner().clone();
        let profile = client.get_user_profile().await?;
        ensure!(profile.uid == account_uid, "登录账号发生变化，请重试");
        let domain = client.verified_favorite_line(&account_uid).await?;
        let first = client.get_verified_favorite_page(&domain, 0, 1).await?;
        ensure!(
            first
                .folder_list
                .iter()
                .all(|folder| folder.uid == account_uid),
            "无法确认收藏夹所属账号"
        );
        let folders = first
            .folder_list
            .iter()
            .filter_map(|folder| {
                let id = folder.fid.parse::<i64>().ok().filter(|id| *id > 0)?;
                Some((id, folder.name.clone()))
            })
            .collect::<BTreeMap<_, _>>();
        let mut comics = BTreeMap::new();
        let mut limited =
            scan_folder(&client, &domain, &account_uid, 0, first, &mut comics).await?;
        // 某些收藏夹能显示“全部收藏”列表之外的条目。
        for &id in folders.keys() {
            let first = client.get_verified_favorite_page(&domain, id, 1).await?;
            limited |= scan_folder(&client, &domain, &account_uid, id, first, &mut comics).await?;
        }
        limited |= comics.values().any(|entry| entry.rank.is_none());
        ensure!(
            client.favorite_line_matches(&domain, &account_uid).await,
            "同步期间登录状态发生变化"
        );
        let synced_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)?
            .as_millis()
            .try_into()?;
        let tags = comics
            .keys()
            .filter_map(|&id| comic_tags::cached(&app, id).map(|tags| (id, tags)))
            .collect::<Vec<_>>();
        update(&app, |overview| {
            overview.tags.extend(tags);
            insert_account(
                overview,
                id.to_string(),
                AccountSnapshot {
                    username: profile.username,
                    synced_at,
                    limited,
                    folders,
                    comics,
                },
            );
        })
    };
    sync.await.map_err(|error: eyre::Report| error.to_string())
}

#[tauri::command(async)]
pub(crate) fn transfer_favorites_overview_file(
    app: AppHandle,
    export: bool,
) -> Result<Option<Archive>, String> {
    let transfer = || -> eyre::Result<Option<Archive>> {
        let dialog = app.dialog().file().add_filter("收藏档案", &["json"]);
        let path = if export {
            dialog
                .set_file_name("JMComic-收藏总览.json")
                .blocking_save_file()
        } else {
            dialog.blocking_pick_file()
        };
        let Some(path) = path else {
            return Ok(None);
        };
        let path = path.into_path()?;
        if export {
            let profile = app.state::<AccountProfile>();
            ensure!(
                !path.starts_with(profile.shared_data_dir())
                    && !profile
                        .classification_profiles()?
                        .iter()
                        .any(|(_, _, dir)| path.starts_with(dir)),
                "请选择账号数据目录以外的位置保存档案"
            );
            ensure!(
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json")),
                "请选择 JSON 档案文件"
            );
            let overview = current_archive(&app)?;
            write_file(&path, &overview)?;
            return Ok(Some(overview));
        }
        let imported = read_file(&path)?;
        update(&app, |overview| {
            for (id, tags) in imported.tags {
                overview.tags.entry(id).or_insert(tags);
            }
            for (uid, snapshot) in imported.accounts {
                insert_account(overview, uid, snapshot);
            }
            for (uid, mut library) in imported.imported {
                let existing = overview.imported.entry(uid).or_default();
                existing.tags.append(&mut library.tags);
                existing.comics.append(&mut library.comics);
            }
        })
        .map(Some)
    };
    transfer().map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn queue_favorites_overview_download(
    app: AppHandle,
    account_uid: String,
    comic_id: i64,
) -> Result<(), String> {
    let queue = async {
        let account = FAVORITE_ACCOUNT.lock().await;
        account.require(&account_uid)?;
        let comic = crate::utils::get_comic(app.clone(), comic_id).await?;
        let manager = app.get_download_manager();
        let queued = |chapter_id: i64| {
            manager
                .download_tasks
                .read()
                .get(&chapter_id)
                .is_some_and(|task| {
                    matches!(
                        *task.state_sender.borrow(),
                        DownloadTaskState::Pending
                            | DownloadTaskState::Downloading
                            | DownloadTaskState::Paused
                    )
                })
        };
        for chapter in &comic.chapter_infos {
            if chapter.is_downloaded == Some(true) || queued(chapter.chapter_id) {
                continue;
            }
            if let Err(error) = manager.create_download_task(comic.clone(), chapter.chapter_id) {
                if !queued(chapter.chapter_id) {
                    return Err(error);
                }
            }
        }
        Ok(())
    };
    queue.await.map_err(|error: eyre::Report| error.to_string())
}

#[tauri::command]
pub(crate) async fn fetch_favorites_overview_tags(
    app: AppHandle,
    ids: Vec<i64>,
) -> Result<Archive, String> {
    let fetch = async {
        ensure!(ids.len() <= 100, "每次最多补取 100 本漫画的标签");
        let overview = load(app.state::<AccountProfile>().shared_data_dir())?;
        let ids = ids
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|id| {
                !overview.tags.contains_key(id)
                    && overview
                        .accounts
                        .values()
                        .any(|account| account.comics.contains_key(id))
            })
            .collect::<Vec<_>>();
        if ids.is_empty() {
            return current_archive(&app);
        }
        comic_tags::fetch_many(&app, ids.clone(), ids.len()).await?;
        let tags = ids
            .into_iter()
            .filter_map(|id| comic_tags::cached(&app, id).map(|tags| (id, tags)));
        update(&app, |overview| overview.tags.extend(tags))
    };
    fetch.await.map_err(|error: eyre::Report| error.to_string())
}
