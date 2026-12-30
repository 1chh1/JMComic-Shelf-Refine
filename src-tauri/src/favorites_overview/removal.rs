//! The only write in a cross-profile removal is one pinned, non-retrying toggle.
//! Never treat an error, missing profile or missing comic as "not favorited".
use super::*;
use crate::{favorites_index, local_classification, session};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::LazyLock,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;
use uuid::Uuid;

const RESET: &str = "总览已清空，旧任务已失效";
const UNEXPECTED_ADD: &str = "服务端意外返回新增，已停止。请立即检查该账号，未再次切换";

trait Endpoint {
    async fn identity(&self) -> bool;
    async fn status(&self, id: i64) -> eyre::Result<bool>;
    async fn toggle(&self, id: i64) -> eyre::Result<bool>;
}
struct Pinned<'a> {
    client: &'a JmClient,
    uid: &'a str,
    domain: &'a str,
}
impl Endpoint for Pinned<'_> {
    async fn identity(&self) -> bool {
        self.client
            .favorite_line_matches(self.domain, self.uid)
            .await
    }
    async fn status(&self, id: i64) -> eyre::Result<bool> {
        self.client.favorite_status_on_line(self.domain, id).await
    }
    async fn toggle(&self, id: i64) -> eyre::Result<bool> {
        self.client.remove_once(self.domain, id).await
    }
}

// A failed last-source cleanup can leave no row in the overview. Let the normal
// favorite button resolve a leftover marker, without issuing a write on that click.
pub(crate) async fn check_pending(app: &AppHandle, uid: &str, id: i64) -> eyre::Result<()> {
    let dir = app.path().app_data_dir()?;
    let marker = dir.join(format!("overview-pending-{id}.lock"));
    if !marker.try_exists()? {
        return Ok(());
    }
    let client = app.get_jm_client();
    let domain = client.verified_favorite_line(uid).await?;
    let start = client.favorite_status_on_line(&domain, id).await?;
    ensure!(
        client.favorite_line_matches(&domain, uid).await
            && client.favorite_status_on_line(&domain, id).await? == start,
        "上次操作结果不确定，请稍后复核"
    );
    ensure!(
        !start
            || marker.metadata()?.modified()?.elapsed().unwrap_or_default()
                >= Duration::from_secs(60),
        "上次请求结果未确定，至少等待一分钟再复核"
    );
    std::fs::remove_file(marker)?;
    eyre::bail!("已复核上次请求，本次没有修改收藏。请刷新后再操作");
}

async fn verified_absence(api: &impl Endpoint, id: i64, marker: &Path) -> eyre::Result<bool> {
    verified_removal(api, id, marker, None, || Ok(())).await
}

async fn verified_removal<E: Endpoint>(
    api: &E,
    id: i64,
    marker: &Path,
    keeper: Option<&E>,
    save: impl FnOnce() -> eyre::Result<()>,
) -> eyre::Result<bool> {
    ensure!(id > 0 && api.identity().await, "登录状态变化，未操作");
    let present = api
        .status(id)
        .await
        .map_err(|_| eyre::eyre!("不能确认漫画收藏状态"))?;
    ensure!(
        api.identity().await && api.status(id).await.ok() == Some(present),
        "账号或漫画状态不稳定，未操作"
    );
    if present && marker.try_exists()? {
        if marker.metadata()?.modified()?.elapsed().unwrap_or_default() >= Duration::from_secs(60) {
            std::fs::remove_file(marker)?;
            eyre::bail!("上次操作仍显示已收藏，本次仅复核。请确认后再重试");
        }
        eyre::bail!("上次请求结果未确定，至少等待一分钟再复核");
    }
    if let Some(keep) = keeper {
        ensure!(
            present || marker.try_exists()?,
            "目标收藏与预览不符，请重新同步，未清理本地记录"
        );
        ensure!(
            keep.identity().await && keep.status(id).await.ok() == Some(true),
            "保留账号未确认收藏，已跳过"
        );
        save().wrap_err("无法保存并核实标签，未取消收藏")?;
        ensure!(
            keep.identity().await && keep.status(id).await.ok() == Some(true),
            "保留账号收藏状态变化，已跳过"
        );
        ensure!(
            api.identity().await && api.status(id).await.ok() == Some(present),
            "目标账号状态发生变化，未取消收藏"
        );
    }
    if !present {
        ensure!(api.identity().await, "登录状态已变化，不清理本地记录");
        return Ok(false);
    }
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(marker)?;
    std::io::Write::write_all(&mut f, b"pending")?;
    f.sync_all()?;
    drop(f);
    let reply = api.toggle(id).await;
    // A timeout may mean that the server applied the request. Only read back on the same line.
    let gone = api.status(id).await.ok() == Some(false) && api.identity().await;
    ensure!(!matches!(reply, Ok(false)), "{UNEXPECTED_ADD}");
    ensure!(gone, "取消结果未确认，未再次发送请求。请稍后复核");
    Ok(true)
}

#[derive(Clone)]
struct Keeper {
    uid: String,
    dir: PathBuf,
    merge: bool,
}
#[derive(Clone)]
struct Work {
    uid: String,
    name: String,
    id: i64,
    dir: PathBuf,
    allowed: bool,
    keeper: Option<Keeper>,
}
struct Plan {
    epoch: String,
    token: String,
    caller: String,
    queue: VecDeque<Work>,
    failed: Vec<Work>,
    retry_preview: bool,
    touched: Instant,
}
static PLAN: LazyLock<Mutex<Option<Plan>>> = LazyLock::new(|| Mutex::new(None));

#[derive(Serialize, Clone)]
pub(crate) struct Profile {
    uid: String,
    name: String,
    available: bool,
    #[serde(skip)]
    dir: PathBuf,
}
impl Profile {
    fn label(&self) -> String {
        format!("{} ({})", self.name, self.uid)
    }
    fn work(&self, id: i64, keeper: Option<Keeper>) -> Work {
        Work {
            uid: self.uid.clone(),
            name: self.label(),
            id,
            dir: self.dir.clone(),
            allowed: self.available,
            keeper,
        }
    }
}
fn profiles_for(app: &AppHandle) -> eyre::Result<Vec<Profile>> {
    let profiles = app.state::<AccountProfile>().classification_profiles()?;
    let mut seen = BTreeSet::new();
    profiles
        .into_iter()
        .map(|(uid, name, dir)| {
            ensure!(
                seen.insert(uid.clone())
                    && uid
                        .parse::<u64>()
                        .is_ok_and(|id| id > 0 && id.to_string() == uid),
                "本地账号信息异常"
            );
            Ok(Profile {
                uid,
                name,
                available: session::for_overview(&dir).is_ok(),
                dir,
            })
        })
        .collect()
}

#[tauri::command(async)]
pub(crate) fn overview_removal_profiles(app: AppHandle) -> Result<Vec<Profile>, String> {
    profiles_for(&app).map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Scope {
    All { uids: Vec<String> },
    Current,
    Selected { uids: Vec<String> },
    Duplicates { priority: Vec<String>, merge: bool },
    Retry { token: String },
}
#[derive(Serialize)]
pub(crate) struct Detail {
    id: i64,
    title: String,
    keeper: Option<String>,
    targets: Vec<String>,
    last: bool,
}
#[derive(Serialize)]
pub(crate) struct Skipped {
    id: i64,
    title: String,
    reason: &'static str,
}

#[derive(Serialize)]
pub(crate) struct Preview {
    token: String,
    accounts: Vec<String>,
    ids: BTreeSet<i64>,
    count: usize,
    unavailable: Vec<String>,
    external: Vec<String>,
    details: Vec<Detail>,
    skipped: Vec<Skipped>,
    smart: bool,
    merge: bool,
}

fn resolve<'a>(
    profiles: &'a [Profile],
    uids: &[String],
    all: bool,
) -> eyre::Result<Vec<&'a Profile>> {
    let unique: BTreeSet<_> = uids.iter().collect();
    ensure!(
        !uids.is_empty() && unique.len() == uids.len() && (!all || uids.len() == profiles.len()),
        "账号范围已变化，请重新选择"
    );
    uids.iter()
        .map(|uid| {
            profiles
                .iter()
                .find(|p| p.uid == *uid)
                .ok_or_else(|| eyre::eyre!("所选账号已不存在"))
        })
        .collect()
}

fn duplicate_sources<'a>(
    archive: &Archive,
    id: i64,
    priority: &[&'a Profile],
) -> Result<Vec<&'a Profile>, &'static str> {
    if archive.hidden(id) {
        return Err("hidden");
    }
    let sources: Vec<_> = archive.sources(id).collect();
    if sources.iter().any(|u| !archive.confirmed(id, u)) {
        return Err("uncertain");
    }
    if sources.len() < 2 {
        return Err("single");
    }
    let ordered: Vec<_> = priority
        .iter()
        .copied()
        .filter(|p| sources.contains(&p.uid.as_str()))
        .collect();
    if ordered.len() != sources.len() {
        return Err("external");
    }
    if ordered.iter().any(|p| !p.available) {
        return Err("offline");
    }
    Ok(ordered)
}

fn create_work(
    archive: &Archive,
    profiles: &[Profile],
    caller: &str,
    ids: &BTreeSet<i64>,
    scope: &Scope,
    skipped: &mut Vec<Skipped>,
) -> eyre::Result<VecDeque<Work>> {
    ensure!(
        !ids.is_empty() && ids.iter().all(|id| *id > 0 && archive.contains(*id)),
        "选中的漫画已变化，请刷新档案后重试"
    );
    let targets = match scope {
        Scope::Current => resolve(profiles, &[caller.into()], false)?,
        Scope::All { uids } => resolve(profiles, uids, true)?,
        Scope::Selected { uids } => resolve(profiles, uids, false)?,
        Scope::Duplicates { priority, .. } => resolve(profiles, priority, true)?,
        Scope::Retry { .. } => return Err(eyre::eyre!("不能重新生成重试目标")),
    };
    ensure!(
        ids.len().saturating_mul(targets.len()) <= 100_000,
        "单次处理量过大，请分批执行"
    );
    let mut queue = VecDeque::new();
    for &id in ids {
        if let Scope::Duplicates { merge, .. } = scope {
            match duplicate_sources(archive, id, &targets) {
                Ok(sources) => {
                    let keep = sources[0];
                    for target in &sources[1..] {
                        queue.push_back(target.work(
                            id,
                            Some(Keeper {
                                uid: keep.uid.clone(),
                                dir: keep.dir.clone(),
                                merge: *merge,
                            }),
                        ));
                    }
                }
                Err(reason) => skipped.push(Skipped {
                    id,
                    title: archive.title(id),
                    reason,
                }),
            }
        } else {
            queue.extend(targets.iter().map(|p| p.work(id, None)));
        }
    }
    Ok(queue)
}

fn details(archive: &Archive, queue: &VecDeque<Work>, profiles: &[Profile]) -> Vec<Detail> {
    let mut groups = BTreeMap::<i64, Vec<&Work>>::new();
    for w in queue {
        groups.entry(w.id).or_default().push(w);
    }
    groups
        .into_iter()
        .map(|(id, group)| {
            let keeper = group[0]
                .keeper
                .as_ref()
                .and_then(|k| profiles.iter().find(|p| p.uid == k.uid))
                .map(Profile::label);
            let last = !archive
                .sources(id)
                .any(|uid| archive.confirmed(id, uid) && group.iter().all(|w| w.uid != uid));
            Detail {
                id,
                title: archive.title(id),
                keeper,
                targets: group.iter().map(|w| w.name.clone()).collect(),
                last,
            }
        })
        .collect()
}

#[tauri::command]
pub(crate) async fn prepare_overview_removal(
    app: AppHandle,
    account_uid: String,
    ids: Vec<i64>,
    scope: Scope,
) -> Result<Preview, String> {
    let run = async {
        let mut slot = PLAN.try_lock().map_err(|_| eyre::eyre!("已有任务运行中"))?;
        let account = FAVORITE_ACCOUNT.lock().await;
        account.require(&account_uid)?;
        let archive = current_archive(&app)?;
        let profiles = profiles_for(&app)?;
        ensure!(
            profiles.iter().any(|p| p.uid == account_uid),
            "未找到当前账号"
        );
        let mut skipped = vec![];
        let retry_preview = matches!(scope, Scope::Retry { .. });
        let mut queue: VecDeque<Work> = if let Scope::Retry { ref token } = scope {
            ensure!(ids.is_empty(), "重试不能添加新的漫画");
            let plan = slot
                .as_ref()
                .filter(|p| {
                    p.token == *token && p.caller == account_uid && p.epoch == archive.epoch
                })
                .ok_or_else(|| eyre::eyre!("任务已失效，请重新选择"))?;
            if plan.retry_preview {
                plan.queue.clone()
            } else {
                plan.failed.iter().cloned().collect()
            }
        } else {
            create_work(
                &archive,
                &profiles,
                &account_uid,
                &ids.into_iter().collect(),
                &scope,
                &mut skipped,
            )?
        };
        ensure!(!queue.is_empty() || !skipped.is_empty(), "没有待处理漫画");
        let ids = queue.iter().map(|w| w.id).collect::<BTreeSet<_>>();
        let mut accounts = vec![];
        let mut unavailable = vec![];
        for w in &mut queue {
            let p = profiles
                .iter()
                .find(|p| p.uid == w.uid && p.dir == w.dir)
                .ok_or_else(|| eyre::eyre!("原目标账号已变化"))?;
            w.name = p.label();
            w.allowed = p.available;
            if let Some(k) = &w.keeper {
                ensure!(
                    profiles.iter().any(|p| p.uid == k.uid && p.dir == k.dir) && k.uid != w.uid,
                    "保留账号已变化，请重新预览"
                );
            }
        }
        for p in &profiles {
            if !queue
                .iter()
                .any(|w| w.uid == p.uid || w.keeper.as_ref().is_some_and(|k| k.uid == p.uid))
            {
                continue;
            }
            accounts.push(p.label());
            if !p.available {
                unavailable.push(p.label());
            }
        }
        let external = archive.external_sources(
            &ids,
            &app.state::<AccountProfile>().classification_profiles()?,
        );
        let token = Uuid::new_v4().to_string();
        let count = queue.len();
        let smart = matches!(scope, Scope::Duplicates { .. })
            || queue.front().is_some_and(|w| w.keeper.is_some());
        let merge = queue
            .front()
            .and_then(|w| w.keeper.as_ref())
            .is_some_and(|k| k.merge);
        let details = details(&archive, &queue, &profiles);
        *slot = Some(Plan {
            epoch: archive.epoch,
            token: token.clone(),
            caller: account_uid,
            queue,
            failed: vec![],
            retry_preview,
            touched: Instant::now(),
        });
        Ok(Preview {
            token,
            accounts,
            ids,
            count,
            unavailable,
            external,
            details,
            skipped,
            smart,
            merge,
        })
    };
    run.await.map_err(|e: eyre::Report| e.to_string())
}

#[derive(Serialize)]
pub(crate) struct Outcome {
    id: i64,
    name: String,
    state: &'static str,
    reason: String,
    remaining: usize,
    finished: bool,
    halt: bool,
}

async fn perform(app: &AppHandle, w: &Work, epoch: &str) -> eyre::Result<bool> {
    ensure!(w.allowed, "准备任务时会话不可用，请重新登录后重试");
    let owner = app.state::<AccountProfile>();
    let _lock = changes::guard(owner.shared_data_dir(), true)?;
    ensure!(load(owner.shared_data_dir())?.epoch == epoch, "{RESET}");
    ensure!(
        owner
            .classification_profiles()?
            .iter()
            .any(|(uid, _, dir)| uid == &w.uid && dir == &w.dir),
        "账号已更改，请刷新"
    );
    let restored = session::for_overview(&w.dir)
        .map_err(|_| eyre::eyre!("未登录、登录过期或本地会话不可用，请重新登录"))?;
    let client = app
        .get_jm_client()
        .isolated_favorites(restored)
        .map_err(|_| eyre::eyre!("无法初始化独立连接"))?;
    let domain = client.overview_line(&w.uid).await?;
    let endpoint = Pinned {
        client: &client,
        uid: &w.uid,
        domain: &domain,
    };
    let marker = w.dir.join(format!("overview-pending-{}.lock", w.id));
    let changed = if let Some(k) = &w.keeper {
        ensure!(
            k.uid != w.uid
                && k.dir != w.dir
                && owner
                    .classification_profiles()?
                    .iter()
                    .any(|(uid, _, dir)| uid == &k.uid && dir == &k.dir),
            "保留账号已变化"
        );
        ensure!(
            !k.dir
                .join(format!("overview-pending-{}.lock", w.id))
                .try_exists()?,
            "保留账号存在待核验的取消操作"
        );
        let archive = current_archive(app)?;
        ensure!(
            !archive.hidden(w.id)
                && archive.confirmed(w.id, &k.uid)
                && archive.confirmed(w.id, &w.uid),
            "总览已变化，请重新同步并预览"
        );
        let saved =
            session::for_overview(&k.dir).map_err(|_| eyre::eyre!("保留账号未登录或会话过期"))?;
        let keep_client = app
            .get_jm_client()
            .isolated_favorites(saved)
            .map_err(|_| eyre::eyre!("无法建立保留账号的独立连接"))?;
        let keep_line = keep_client
            .overview_line(&k.uid)
            .await
            .wrap_err("无法确认保留账号身份")?;
        let keep = Pinned {
            client: &keep_client,
            domain: &keep_line,
            uid: &k.uid,
        };
        verified_removal(&endpoint, w.id, &marker, Some(&keep), || {
            if k.merge {
                archive.merge_labels(w.id, &w.uid, &k.uid, &k.dir)?;
                let _ = std::fs::write(
                    k.dir.join("overview-refresh.flag"),
                    Uuid::new_v4().to_string(),
                );
            }
            Ok(())
        })
        .await?
    } else {
        verified_absence(&endpoint, w.id, &marker).await?
    };
    if changed {
        super::cross::adjust(app, &w.uid, false);
    }
    local_classification::remove_for_profile(&w.dir, &w.uid, w.id)
        .wrap_err("已核实未收藏，分类清理失败，请重试")?;
    favorites_index::prune_profile(&w.dir, &w.uid, w.id)
        .wrap_err("已核实未收藏，索引清理失败，请重试")?;
    update(app, |data| {
        changes::apply(data, &w.uid, &w.name, w.id, None)
    })
    .wrap_err("已核实未收藏，更新档案失败，请重试")?;
    if marker.try_exists()? {
        std::fs::remove_file(&marker)?;
    }
    let _ = std::fs::write(
        w.dir.join("overview-refresh.flag"),
        Uuid::new_v4().to_string(),
    );
    Ok(changed)
}

#[tauri::command]
pub(crate) async fn next_overview_removal(
    app: AppHandle,
    token: String,
) -> Result<Outcome, String> {
    let mut slot = PLAN.try_lock().map_err(|_| "任务仍在处理中")?;
    let plan = slot
        .as_mut()
        .filter(|p| p.token == token && p.touched.elapsed() < Duration::from_secs(600))
        .ok_or("任务已失效，请重新选择")?;
    let mut account = FAVORITE_ACCOUNT.lock().await;
    account
        .require(&plan.caller)
        .map_err(|_| "当前账号已变化，已停止")?;
    plan.retry_preview = false;
    let w = plan.queue.pop_front().ok_or("任务已结束")?;
    let result = perform(&app, &w, &plan.epoch).await;
    plan.touched = Instant::now();
    if w.uid == plan.caller || w.keeper.as_ref().is_some_and(|k| k.uid == plan.caller) {
        account.changed();
    }
    let (state, reason) = match result {
        Ok(true) => ("removed", String::new()),
        Ok(false) => ("absent", String::new()),
        Err(error) => {
            plan.failed.push(w.clone());
            ("failed", error.to_string())
        }
    };
    Ok(Outcome {
        id: w.id,
        name: w.name,
        state,
        halt: reason == UNEXPECTED_ADD || reason == RESET,
        reason,
        remaining: plan.queue.len(),
        finished: plan.queue.front().is_none_or(|next| next.id != w.id),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    struct Server {
        ids: RefCell<VecDeque<bool>>,
        states: RefCell<VecDeque<Option<bool>>>,
        reply: Option<bool>,
        writes: Cell<usize>,
    }
    impl Server {
        fn new(states: &[bool]) -> Self {
            Self {
                ids: RefCell::new(VecDeque::from([true; 3])),
                states: RefCell::new(states.iter().copied().map(Some).collect()),
                reply: Some(true),
                writes: Cell::new(0),
            }
        }
    }
    impl Endpoint for Server {
        async fn identity(&self) -> bool {
            self.ids.borrow_mut().pop_front().unwrap_or(false)
        }
        async fn status(&self, _: i64) -> eyre::Result<bool> {
            self.states
                .borrow_mut()
                .pop_front()
                .flatten()
                .ok_or_else(|| eyre::eyre!("timeout"))
        }
        async fn toggle(&self, id: i64) -> eyre::Result<bool> {
            assert_eq!(id, 42);
            self.writes.set(self.writes.get() + 1);
            self.reply.ok_or_else(|| eyre::eyre!("timeout"))
        }
    }
    #[tokio::test]
    async fn missing_or_unstable_identity_and_status_never_write() {
        let d = tempfile::tempdir().unwrap();
        for vals in [&[][..], &[true], &[false, true], &[true, false]] {
            let api = Server::new(vals);
            assert!(verified_absence(&api, 42, &d.path().join("pending"))
                .await
                .is_err());
            assert_eq!(api.writes.get(), 0);
        }
        for identities in [vec![false], vec![true, false]] {
            let api = Server::new(&[true, true, false]);
            *api.ids.borrow_mut() = identities.into();
            assert!(verified_absence(&api, 42, &d.path().join("pending"))
                .await
                .is_err());
            assert_eq!(api.writes.get(), 0);
        }
    }
    #[tokio::test]
    async fn absent_never_toggles_and_present_only_once() {
        let d = tempfile::tempdir().unwrap();
        let absent = Server::new(&[false, false]);
        assert!(!verified_absence(&absent, 42, &d.path().join("x"))
            .await
            .unwrap());
        assert_eq!(absent.writes.get(), 0);
        let present = Server::new(&[true, true, false]);
        assert!(verified_absence(&present, 42, &d.path().join("y"))
            .await
            .unwrap());
        assert_eq!(present.writes.get(), 1);
    }
    #[tokio::test]
    async fn timeout_never_replays_even_across_restart() {
        let d = tempfile::tempdir().unwrap();
        let marker = d.path().join("pending");
        let mut api = Server::new(&[true, true]);
        api.reply = None;
        assert!(verified_absence(&api, 42, &marker).await.is_err());
        assert_eq!(api.writes.get(), 1);
        let retry = Server::new(&[true, true]);
        assert!(verified_absence(&retry, 42, &marker).await.is_err());
        assert_eq!(retry.writes.get(), 0);
        let later = Server::new(&[false, false]);
        assert!(!verified_absence(&later, 42, &marker).await.unwrap());
        assert_eq!(later.writes.get(), 0);
    }
    #[tokio::test]
    async fn timeout_after_success_is_verified_without_replay() {
        let d = tempfile::tempdir().unwrap();
        let mut api = Server::new(&[true, true, false]);
        api.reply = None;
        assert!(verified_absence(&api, 42, &d.path().join("pending"))
            .await
            .unwrap());
        assert_eq!(api.writes.get(), 1);
    }
    #[tokio::test]
    async fn unexpected_add_or_changed_uid_never_allows_cleanup() {
        let d = tempfile::tempdir().unwrap();
        let mut api = Server::new(&[true, true, false]);
        api.reply = Some(false);
        assert!(verified_absence(&api, 42, &d.path().join("a"))
            .await
            .is_err());
        assert_eq!(api.writes.get(), 1);
        let api = Server::new(&[true, true, false]);
        *api.ids.borrow_mut() = VecDeque::from([true, true, false]);
        assert!(verified_absence(&api, 42, &d.path().join("b"))
            .await
            .is_err());
        assert_eq!(api.writes.get(), 1);
    }
    #[test]
    fn profile_cleanup_only_prunes_unreferenced_labels_and_target_index() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        let tags = dir.join("local-classification").join("accounts").join("1");
        let source = serde_json::json!({"tags":["shared","last"],"comics":[
            {"id":42,"title":"one","author":"","tags":["shared","last"]},
            {"id":10,"title":"two","author":"","tags":["shared"]}]});
        std::fs::create_dir_all(&tags).unwrap();
        std::fs::write(tags.join("classification.json"), source.to_string()).unwrap();
        local_classification::remove_for_profile(dir, "1", 42).unwrap();
        let remaining = local_classification::read_account_library(dir, "1").unwrap();
        assert_eq!(remaining.tags, ["shared"]);
        assert_eq!(remaining.comics.len(), 1);
        let indices = dir.join("收藏索引");
        std::fs::create_dir_all(&indices).unwrap();
        let path = indices.join("favorites-index-1.json");
        let other = indices.join("favorites-index-2.json");
        let index = serde_json::json!({"0":{"folderName":"","updatedAt":"","total":2,"comics":[{"id":42,"name":"one","author":""},{"id":10,"name":"two","author":""}]}});
        std::fs::write(&path, index.to_string()).unwrap();
        std::fs::write(&other, index.to_string()).unwrap();
        favorites_index::prune_profile(dir, "1", 42).unwrap();
        let file: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(file["0"]["total"], 1);
        assert_eq!(file["0"]["comics"][0]["id"], 10);
        assert_eq!(std::fs::read_to_string(other).unwrap(), index.to_string());
    }

    fn profiles() -> Vec<Profile> {
        ["1", "2", "3"]
            .map(|s| Profile {
                uid: s.to_owned(),
                name: format!("account {s}"),
                available: true,
                dir: PathBuf::from(s),
            })
            .into()
    }
    fn library() -> Archive {
        let mut data = Overview::default();
        for (id, sources) in [
            (42, vec!["1", "2", "3"]),
            (43, vec!["1", "2"]),
            (44, vec!["3"]),
            (45, vec!["1", "2"]),
            (46, vec!["1", "2"]),
            (47, vec!["1", "4"]),
        ] {
            let comic = crate::responses::GetComicRespData {
                id,
                name: format!("Book {id}"),
                ..Default::default()
            };
            for uid in sources {
                changes::apply(&mut data, uid, uid, id, Some(&comic));
            }
        }
        data.hidden.insert(45);
        data.accounts
            .get_mut("1")
            .unwrap()
            .comics
            .get_mut(&46)
            .unwrap()
            .confirmed = false;
        Archive::from_overview(data).unwrap()
    }
    #[test]
    fn restricted_plans_never_expand_or_accept_stale_accounts() {
        let a = library();
        let p = profiles();
        let build = |scope| create_work(&a, &p, "2", &[42, 44].into(), &scope, &mut vec![]);
        let picked = build(Scope::Selected {
            uids: vec!["3".into()],
        })
        .unwrap();
        assert_eq!(picked.len(), 2);
        assert!(picked.iter().all(|w| w.uid == "3" && w.keeper.is_none()));
        let rows = details(&a, &picked, &p);
        assert!(!rows[0].last && rows[1].last);
        assert!(build(Scope::Current).unwrap().iter().all(|w| w.uid == "2"));
        for uids in [vec![], vec!["4".into()], vec!["1".into(), "1".into()]] {
            assert!(build(Scope::Selected { uids }).is_err());
        }
        assert!(build(Scope::All {
            uids: vec!["2".into()]
        })
        .is_err());
        assert!(build(Scope::Duplicates {
            priority: vec!["1".into()],
            merge: true
        })
        .is_err());
    }
    #[test]
    fn each_book_keeps_first_actual_owner_and_skips_unsafe_sources() {
        let a = library();
        let mut p = profiles();
        let scope = Scope::Duplicates {
            priority: vec!["3".into(), "2".into(), "1".into()],
            merge: true,
        };
        let mut skipped = vec![];
        let queue = create_work(
            &a,
            &p,
            "1",
            &[42, 43, 44, 45, 46, 47].into(),
            &scope,
            &mut skipped,
        )
        .unwrap();
        assert_eq!(
            queue
                .iter()
                .map(|w| (
                    w.id,
                    w.uid.as_str(),
                    w.keeper.as_ref().unwrap().uid.as_str()
                ))
                .collect::<Vec<_>>(),
            vec![(42, "2", "3"), (42, "1", "3"), (43, "1", "2")]
        );
        assert!(queue.iter().all(|w| w.keeper.as_ref().unwrap().merge));
        assert_eq!(
            skipped.iter().map(|s| s.reason).collect::<Vec<_>>(),
            ["single", "hidden", "uncertain", "external"]
        );
        p[2].available = false;
        assert!(create_work(&a, &p, "1", &[42].into(), &scope, &mut skipped)
            .unwrap()
            .is_empty());
        assert_eq!(skipped.last().unwrap().reason, "offline");
    }
    #[tokio::test]
    async fn keeper_loss_or_tag_failure_never_toggles() {
        let d = tempfile::tempdir().unwrap();
        for (keeper, save_ok) in [
            (&[false][..], true),
            (&[true, false], true),
            (&[true, true], false),
            (&[], true),
        ] {
            let from = Server::new(&[true, true, true, false]);
            let keep = Server::new(keeper);
            let marker = d.path().join("pending");
            let result = verified_removal(&from, 42, &marker, Some(&keep), || {
                ensure!(save_ok, "disk full");
                Ok(())
            })
            .await;
            assert!(result.is_err());
            assert_eq!((from.writes.get(), keep.writes.get()), (0, 0));
            assert!(!marker.exists());
        }
    }
    #[tokio::test]
    async fn verify_both_accounts_again_after_saving() {
        let d = tempfile::tempdir().unwrap();
        for changed in [false, true] {
            let from = Server::new(&[true, true, !changed, false]);
            *from.ids.borrow_mut() = VecDeque::from([true; 4]);
            let keep = Server::new(&[true, true]);
            let result = verified_removal(
                &from,
                42,
                &d.path().join(changed.to_string()),
                Some(&keep),
                || {
                    assert_eq!(from.writes.get(), 0);
                    assert_eq!(keep.states.borrow().len(), 1);
                    Ok(())
                },
            )
            .await;
            assert_eq!(result.is_ok(), !changed);
            assert_eq!(from.writes.get(), usize::from(!changed));
            assert_eq!(keep.writes.get(), 0);
        }
    }
    #[test]
    fn keeper_label_union_is_idempotent_and_preserves_existing_tags() {
        let d = tempfile::tempdir().unwrap();
        let save = |names: &[&str]| {
            local_classification::merge_for_profile(
                d.path(),
                "1",
                local_classification::ComicLabel {
                    id: 42,
                    title: "test".into(),
                    author: "".into(),
                },
                &names.iter().map(|t| t.to_string()).collect::<Vec<_>>(),
            )
        };
        save(&["A", "保留"]).unwrap();
        for _ in 0..2 {
            save(&["a", "新增"]).unwrap();
        }
        assert!(save(&["取消", " "]).is_err());
        let data = local_classification::read_account_library(d.path(), "1").unwrap();
        assert_eq!(data.tags, ["A", "保留", "新增"]);
        assert_eq!(data.comics.len(), 1);
        assert_eq!(data.comics[0].tags, data.tags);
    }
}
