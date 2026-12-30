//! Cross-account additions use only the chosen profile's isolated session.
//! Counts are advisory. They never participate in a decision to send a toggle.
use super::*;
use crate::{responses::GetComicRespData, session};
use tauri::Emitter;

const CACHE: &str = "favorite-counts-v1.json";
type Counts = BTreeMap<String, u64>;

pub(crate) fn counts(root: &Path) -> eyre::Result<Counts> {
    match File::open(root.join(CACHE)) {
        Ok(file) => Ok(serde_json::from_reader(file)?),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Counts::new()),
        Err(e) => Err(e.into()),
    }
}
fn change_counts(root: &Path, edit: impl FnOnce(&mut Counts)) -> eyre::Result<Counts> {
    let _lock = lock_archive(root)?;
    let mut current = counts(root).unwrap_or_default();
    let before = current.clone();
    edit(&mut current);
    if before != current {
        let mut staged = tempfile::NamedTempFile::new_in(root)?;
        serde_json::to_writer(staged.as_file_mut(), &current)?;
        staged.as_file().sync_all()?;
        staged.persist(root.join(CACHE))?;
    }
    Ok(current)
}
fn delta(cache: &mut Counts, uid: &str, added: bool) {
    if let Some(n) = cache.get_mut(uid) {
        *n = if added {
            n.saturating_add(1)
        } else {
            n.saturating_sub(1)
        };
    }
}
pub(crate) fn adjust(app: &AppHandle, uid: &str, added: bool) {
    let profile = app.state::<AccountProfile>();
    let root = profile.shared_data_dir();
    if root.join(CACHE).is_file() {
        if let Err(error) = change_counts(root, |c| delta(c, uid, added)) {
            tracing::warn!(?error, "收藏数缓存未更新，可手动重读");
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Choice {
    uid: String,
    name: String,
    available: bool,
    count: Option<u64>,
    failed: bool,
}
#[derive(Serialize)]
pub(crate) struct Options {
    accounts: Vec<Choice>,
    owners: Vec<String>,
    uncertain: Vec<String>,
    hidden: bool,
}
fn owners(data: &Overview, id: i64) -> (Vec<String>, Vec<String>) {
    let mut yes = Vec::new();
    let mut maybe = Vec::new();
    for (uid, owner) in &data.accounts {
        if let Some(entry) = owner.comics.get(&id) {
            let name = format!("{} ({uid})", owner.username);
            if entry.confirmed {
                yes.push(name)
            } else {
                maybe.push(name)
            }
        }
    }
    (yes, maybe)
}

#[tauri::command]
pub(crate) async fn cross_favorite_options(
    app: AppHandle,
    comic_id: i64,
    refresh: bool,
) -> Result<Options, String> {
    let run = async {
        ensure!(comic_id > 0, "漫画编号无效");
        let profile = app.state::<AccountProfile>();
        let root = profile.shared_data_dir();
        let mut cached = counts(root).unwrap_or_default();
        let mut accounts = Vec::new();
        let mut tasks = tokio::task::JoinSet::new();
        for (uid, name, dir) in profile.classification_profiles()? {
            let session = session::for_overview(&dir);
            let count = cached.get(&uid).copied();
            accounts.push(Choice {
                uid: uid.clone(),
                name,
                available: session.is_ok(),
                count,
                failed: false,
            });
            if refresh || count.is_none() {
                if let Ok(auth) = session {
                    let base = app.get_jm_client().inner().clone();
                    tasks.spawn(async move {
                        let value = match base.isolated_favorites(auth) {
                            Ok(client) => client.isolated_favorite_count(&uid).await.ok(),
                            Err(_) => None,
                        };
                        (uid, value)
                    });
                }
            }
        }
        let mut got = Counts::new();
        while let Some(result) = tasks.join_next().await {
            let (uid, value) = result?;
            if let Some(n) = value {
                got.insert(uid, n);
            } else if let Some(choice) = accounts.iter_mut().find(|a| a.uid == uid) {
                choice.failed = true;
            }
        }
        if !got.is_empty() {
            cached = change_counts(root, |current| {
                for (uid, n) in got {
                    // Keep a concurrent local adjustment made while the request was in flight.
                    if current.get(&uid) == cached.get(&uid) {
                        current.insert(uid, n);
                    }
                }
            })?;
            for choice in &mut accounts {
                choice.count = cached.get(&choice.uid).copied();
            }
        }
        let data = load(root)?;
        let (owners, uncertain) = owners(&data, comic_id);
        Ok(Options {
            accounts,
            owners,
            uncertain,
            hidden: data.hidden.contains(&comic_id),
        })
    };
    run.await.map_err(|e: eyre::Report| e.to_string())
}

struct Pinned<'a> {
    client: &'a JmClient,
    domain: &'a str,
}
impl single::Endpoint for Pinned<'_> {
    async fn read(&self, id: i64) -> eyre::Result<GetComicRespData> {
        self.client.cross_favorite_detail(self.domain, id).await
    }
    async fn add(&self, id: i64) -> eyre::Result<()> {
        self.client.add_once(self.domain, id).await
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Added {
    current: bool,
    added: bool,
    hidden: bool,
    local_failed: bool,
}
#[tauri::command]
pub(crate) async fn cross_favorite_add(
    app: AppHandle,
    account_uid: String,
    comic_id: i64,
) -> Result<Added, String> {
    let run = async {
        ensure!(comic_id > 0, "漫画编号无效");
        let profile = app.state::<AccountProfile>();
        let root = profile.shared_data_dir();
        let mut account = FAVORITE_ACCOUNT.lock().await;
        let _guard = changes::guard(root, true)?;
        let (uid, name, dir) = profile
            .classification_profiles()?
            .into_iter()
            .find(|a| a.0 == account_uid)
            .ok_or_else(|| eyre::eyre!("账号已变更，请重新选择"))?;
        ensure!(
            !dir.join(format!("overview-pending-{comic_id}.lock"))
                .try_exists()?,
            "该账号有待核验的取消操作，请先核对"
        );
        let saved = session::for_overview(&dir).wrap_err("所选账号未登录或已过期，请重新登录")?;
        let client = app.get_jm_client().isolated_favorites(saved)?;
        let domain = client.overview_line(&uid).await?;
        let endpoint = Pinned {
            client: &client,
            domain: &domain,
        };
        let (book, added) = single::confirm(&endpoint, comic_id, single::Action::Add)
            .await?
            .ok_or_else(|| eyre::eyre!("收藏未确认"))?;
        let current = account.uid().ok() == Some(uid.as_str());
        if added {
            adjust(&app, &uid, true);
            if current {
                account.changed();
            }
            let _ = std::fs::write(
                dir.join("overview-refresh.flag"),
                uuid::Uuid::new_v4().to_string(),
            );
        }
        let result = single::record(root, &uid, &name, &book, added, None);
        drop(_guard);
        drop(account);
        let Ok((_, hidden, epoch)) = result else {
            return Ok(Added {
                current,
                added,
                hidden: false,
                local_failed: true,
            });
        };
        let _ = app.emit("overview-local-changed", ());
        // Do not keep the picker open while waiting for the CDN.
        tauri::async_runtime::spawn(async move {
            if thumbnails::fetch_overview_covers(
                app.clone(),
                epoch,
                vec![comic_id],
                BTreeSet::new(),
            )
            .await
            .is_ok_and(|saved| saved.contains(&comic_id))
            {
                let _ = app.emit("overview-local-changed", ());
            }
        });
        Ok(Added {
            current,
            added,
            hidden,
            local_failed: false,
        })
    };
    run.await.map_err(|e: eyre::Report| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_persistent_counts_never_guess_a_total() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        change_counts(root, |c| c.extend([("a".into(), 2000), ("b".into(), 0)])).unwrap();
        change_counts(root, |c| {
            delta(c, "a", true);
            delta(c, "b", false);
            delta(c, "c", true)
        })
        .unwrap();
        assert_eq!(
            counts(root).unwrap(),
            Counts::from([("a".into(), 2001), ("b".into(), 0)])
        );
        change_counts(root, |c| delta(c, "a", false)).unwrap();
        assert_eq!(counts(root).unwrap()["a"], 2000);
    }
    #[test]
    fn hidden_and_pending_sources_are_distinguished() {
        let mut data = Overview::default();
        let b = GetComicRespData {
            id: 123,
            ..Default::default()
        };
        changes::apply(&mut data, "1", "A", 123, Some(&b));
        changes::apply(&mut data, "2", "B", 123, Some(&b));
        data.hidden.insert(123);
        data.accounts
            .get_mut("2")
            .unwrap()
            .comics
            .get_mut(&123)
            .unwrap()
            .confirmed = false;
        assert_eq!(
            owners(&data, 123),
            (vec!["A (1)".into()], vec!["B (2)".into()])
        );
        assert_eq!(owners(&data, 456), (vec![], vec![]));
    }
}
