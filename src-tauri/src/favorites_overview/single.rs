//! A single-book import must never toggle a favorite. Only the explicit Add action
//! may use the existing account-checked favorite command, once, with desired=true.
use super::*;
use crate::responses::{FavoriteFolderRespData, GetComicRespData};
use tauri::Emitter;

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Action {
    Sync,
    Add,
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Outcome {
    Imported,
    Already,
    Added,
    NotFavorite,
    LocalFailed,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ResultInfo {
    outcome: Outcome,
    hidden: bool,
    cover: bool,
}

pub(super) trait Endpoint {
    async fn read(&self, id: i64) -> eyre::Result<GetComicRespData>;
    async fn add(&self, id: i64) -> eyre::Result<()>;
}
struct Current<'a> {
    client: &'a JmClient,
    uid: &'a str,
    domain: &'a str,
}
impl Endpoint for Current<'_> {
    async fn read(&self, id: i64) -> eyre::Result<GetComicRespData> {
        let book = self.client.favorite_detail_on_line(self.domain, id).await?;
        ensure!(
            self.client
                .favorite_line_matches(self.domain, self.uid)
                .await,
            "账号状态变化，未同步，请刷新"
        );
        Ok(book)
    }
    async fn add(&self, id: i64) -> eyre::Result<()> {
        // This path verifies identity and re-reads current state before a possible toggle.
        self.client
            .toggle_favorite_for_account(self.uid, id, Some(true))
            .await?;
        Ok(())
    }
}
pub(super) async fn confirm(
    api: &impl Endpoint,
    id: i64,
    action: Action,
) -> eyre::Result<Option<(GetComicRespData, bool)>> {
    ensure!(id > 0, "漫画编号无效");
    let book = api.read(id).await?;
    ensure!(book.id == id, "返回的漫画编号不一致，未同步");
    if book.is_favorite {
        return Ok(Some((book, false)));
    }
    if action == Action::Sync {
        return Ok(None);
    }
    // Never replay a toggle after a timeout. A successful read-back is authoritative.
    let sent = api.add(id).await;
    let latest = api
        .read(id)
        .await
        .wrap_err("收藏状态未确认，请刷新后再用单本同步核对")?;
    ensure!(latest.id == id, "返回的漫画编号不一致，请刷新后核对");
    if !latest.is_favorite {
        sent.wrap_err("未能确认收藏成功，请刷新收藏夹核对")?;
        eyre::bail!("服务端暂未确认收藏成功，请刷新后核对");
    }
    Ok(Some((latest, true)))
}

pub(super) fn record(
    directory: &Path,
    uid: &str,
    name: &str,
    book: &GetComicRespData,
    added: bool,
    folder: Option<&FavoriteFolderRespData>,
) -> eyre::Result<(Outcome, bool, String)> {
    ensure!(book.is_favorite && book.id > 0, "未确认收藏状态");
    let _lock = lock_archive(directory)?;
    let mut data = load(directory)?;
    let existing = data
        .accounts
        .get(uid)
        .and_then(|owner| owner.comics.get(&book.id));
    let already = existing.is_some_and(|m| m.confirmed);
    let hidden = data.hidden.contains(&book.id);
    let epoch = data.epoch.clone();
    let mut changed = !already || added;
    if changed {
        changes::apply(&mut data, uid, name, book.id, Some(book));
    }
    // A visible folder gives us an association. The all-favorites page and details
    // contain no reliable folder information, so leave any known folders intact.
    if let Some(f) = folder {
        let fid = f.fid.parse::<i64>()?;
        ensure!(f.uid == uid && fid > 0, "收藏夹所属账号不匹配");
        let owner = data
            .accounts
            .get_mut(uid)
            .ok_or_else(|| eyre::eyre!("账号记录不可用"))?;
        let entry = owner
            .comics
            .get_mut(&book.id)
            .ok_or_else(|| eyre::eyre!("漫画记录不可用"))?;
        changed |= entry.folders.insert(fid);
        changed |= owner.folders.get(&fid) != Some(&f.name);
        owner.folders.insert(fid, f.name.clone());
    }
    if changed {
        write_file(&directory.join(FILE_NAME), &Archive::from_overview(data)?)?;
    }
    let outcome = if added {
        Outcome::Added
    } else if already {
        Outcome::Already
    } else {
        Outcome::Imported
    };
    Ok((outcome, hidden, epoch))
}

#[tauri::command]
pub(crate) async fn sync_overview_comic(
    app: AppHandle,
    window: tauri::WebviewWindow,
    account_uid: Option<String>,
    comic_id: i64,
    action: Action,
    folder: Option<FavoriteFolderRespData>,
) -> Result<ResultInfo, String> {
    let run = async {
        ensure!(comic_id > 0, "漫画编号无效");
        let mut account = FAVORITE_ACCOUNT.lock().await;
        let account_uid = match account_uid {
            Some(uid) => uid,
            None if window.label() == crate::reader_window::READER_WINDOW_LABEL => {
                account.uid()?.to_owned()
            }
            None => return Err(eyre::eyre!("请先登录")),
        };
        if let Some(f) = &folder {
            ensure!(
                action == Action::Sync
                    && f.uid == account_uid
                    && f.fid.parse::<i64>().is_ok_and(|v| v > 0),
                "所选收藏夹已变化，请刷新"
            );
        }
        let (outcome, hidden, epoch) = {
            account.require(&account_uid)?;
            let _guard = shared_guard(&app)?;
            let profile = app.state::<AccountProfile>();
            let (_, name, _) = profile
                .classification_profiles()?
                .into_iter()
                .find(|p| p.0 == account_uid)
                .ok_or_else(|| eyre::eyre!("当前账号未绑定"))?;
            // Never add during a pending, unresolved removal.
            if action == Action::Add {
                removal::check_pending(&app, &account_uid, comic_id).await?;
            }
            let client = app.get_jm_client();
            let domain = client.verified_favorite_line(&account_uid).await?;
            let endpoint = Current {
                client: client.inner(),
                uid: &account_uid,
                domain: &domain,
            };
            let Some((book, added)) = confirm(&endpoint, comic_id, action).await? else {
                return Ok(ResultInfo {
                    outcome: Outcome::NotFavorite,
                    hidden: false,
                    cover: false,
                });
            };
            if added {
                account.changed();
                super::cross::adjust(&app, &account_uid, true);
            }
            match record(
                profile.shared_data_dir(),
                &account_uid,
                &name,
                &book,
                added,
                folder.as_ref(),
            ) {
                Ok(result) => result,
                Err(_) => {
                    return Ok(ResultInfo {
                        outcome: Outcome::LocalFailed,
                        hidden: false,
                        cover: false,
                    })
                }
            }
        };
        drop(account);
        // Release all account / archive locks before doing optional image I/O.
        let _ = app.emit("overview-local-changed", ());
        let cover =
            thumbnails::fetch_overview_covers(app.clone(), epoch, vec![comic_id], BTreeSet::new())
                .await
                .is_ok_and(|saved| saved.contains(&comic_id));
        if cover {
            let _ = app.emit("overview-local-changed", ());
        }
        Ok(ResultInfo {
            outcome,
            hidden,
            cover,
        })
    };
    run.await.map_err(|e: eyre::Report| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    fn comic(id: i64, favorite: bool) -> GetComicRespData {
        GetComicRespData {
            id,
            name: format!("book {id}"),
            is_favorite: favorite,
            author: vec!["author".into()],
            tags: vec!["tag".into()],
            ..Default::default()
        }
    }
    struct Server {
        replies: RefCell<VecDeque<(i64, bool)>>,
        writes: Cell<u32>,
        timeout: bool,
    }
    impl Server {
        fn new(replies: &[(i64, bool)]) -> Self {
            Self {
                replies: RefCell::new(replies.iter().copied().collect()),
                writes: Cell::new(0),
                timeout: false,
            }
        }
    }
    impl Endpoint for Server {
        async fn read(&self, _id: i64) -> eyre::Result<GetComicRespData> {
            let (id, state) = self
                .replies
                .borrow_mut()
                .pop_front()
                .ok_or_else(|| eyre::eyre!("read failed"))?;
            Ok(comic(id, state))
        }
        async fn add(&self, id: i64) -> eyre::Result<()> {
            assert_eq!(id, 42);
            self.writes.set(self.writes.get() + 1);
            ensure!(!self.timeout, "timeout");
            Ok(())
        }
    }
    #[tokio::test]
    async fn single_import_never_writes_even_when_button_is_stale() {
        for existing in [true, false] {
            let api = Server::new(&[(42, existing)]);
            let result = confirm(&api, 42, Action::Sync).await.unwrap();
            assert_eq!(existing, result.is_some());
            assert_eq!(api.writes.get(), 0);
        }
        let already = Server::new(&[(42, true)]);
        assert!(!confirm(&already, 42, Action::Add).await.unwrap().unwrap().1);
        assert_eq!(already.writes.get(), 0);
    }
    #[tokio::test]
    async fn wrong_book_and_failed_read_never_write() {
        for api in [Server::new(&[(43, false)]), Server::new(&[])] {
            assert!(confirm(&api, 42, Action::Add).await.is_err());
            assert_eq!(api.writes.get(), 0);
        }
    }
    #[tokio::test]
    async fn add_once_requires_server_confirmation_even_after_timeout() {
        for timeout in [false, true] {
            for state in [Some(true), Some(false), None] {
                let mut replies = vec![(42, false)];
                if let Some(next) = state {
                    replies.push((42, next));
                }
                let mut api = Server::new(&replies);
                api.timeout = timeout;
                let result = confirm(&api, 42, Action::Add).await;
                assert_eq!(result.is_ok(), state == Some(true));
                assert_eq!(api.writes.get(), 1);
                if let Ok(Some((book, added))) = result {
                    assert!(book.is_favorite && added);
                }
            }
        }
    }
    #[test]
    fn existing_other_owner_does_not_suppress_current_account_or_clear_hidden() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let book = comic(42, true);
        let mut data = Overview::default();
        changes::apply(&mut data, "1", "A", 42, Some(&book));
        data.hidden.insert(42);
        data.accounts.get_mut("1").unwrap().synced_at = 123;
        write_file(
            &root.join(FILE_NAME),
            &Archive::from_overview(data).unwrap(),
        )
        .unwrap();
        let folder = FavoriteFolderRespData {
            fid: "5".into(),
            uid: "2".into(),
            name: "folder".into(),
        };
        let (status, hidden, _) = record(root, "2", "B", &book, false, Some(&folder)).unwrap();
        assert_eq!(status, Outcome::Imported);
        assert!(hidden);
        let before = std::fs::read(root.join(FILE_NAME)).unwrap();
        assert_eq!(
            record(root, "2", "B", &book, false, None).unwrap().0,
            Outcome::Already
        );
        assert_eq!(std::fs::read(root.join(FILE_NAME)).unwrap(), before);
        let data = load(root).unwrap();
        assert_eq!(data.accounts.len(), 2);
        assert_eq!(data.accounts["1"].synced_at, 123);
        assert!(data.accounts["2"].comics[&42].folders.contains(&5));
        assert_eq!(data.accounts["2"].synced_at, 0);
        assert_eq!(data.tags[&42], ["tag"]);
        assert_eq!(Archive::from_overview(data).unwrap().sources(42).count(), 2);
    }
    #[test]
    fn unconfirmed_membership_is_promoted_and_deleted_book_can_be_readded() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let book = comic(42, true);
        let mut data = Overview::default();
        changes::apply(&mut data, "1", "A", 42, Some(&book));
        data.accounts
            .get_mut("1")
            .unwrap()
            .comics
            .get_mut(&42)
            .unwrap()
            .confirmed = false;
        changes::apply(&mut data, "2", "B", 42, None);
        write_file(
            &root.join(FILE_NAME),
            &Archive::from_overview(data).unwrap(),
        )
        .unwrap();
        assert_eq!(
            record(root, "1", "A", &book, false, None).unwrap().0,
            Outcome::Imported
        );
        assert_eq!(
            record(root, "2", "B", &book, true, None).unwrap().0,
            Outcome::Added
        );
        let data = load(root).unwrap();
        assert!(data.changes["2"][&42].present);
        assert!(data.accounts["1"].comics[&42].confirmed);
        assert!(record(root, "2", "B", &comic(44, false), false, None).is_err());
    }
    #[test]
    fn untrusted_folder_hint_never_changes_archive() {
        let dir = tempfile::tempdir().unwrap();
        let wrong = FavoriteFolderRespData {
            fid: "2".into(),
            uid: "3".into(),
            name: "other".into(),
        };
        assert!(record(dir.path(), "1", "A", &comic(42, true), false, Some(&wrong)).is_err());
        assert!(!dir.path().join(FILE_NAME).exists());
        assert!(serde_json::from_str::<Action>("\"remove\"").is_err());
    }
}
