//! Android's private library uses the desktop wire format. Mutations never issue site writes.
use super::*;
use crate::classification_model::{ClassificationEdit, ComicLabel};
use serde_json::{json, Value};
use std::io::Read;
#[cfg(target_os = "android")]
use std::sync::Mutex;

const NAME: &str = "refine-mobile-library-v1.json";
#[derive(Default, Serialize, Deserialize)]
struct Local {
    revision: String,
    edits: BTreeSet<(String, i64)>,
    annotations: BTreeSet<i64>,
}
#[derive(Serialize, Deserialize)]
struct Snapshot {
    local: Local,
    archive: Archive,
}
#[cfg(any(target_os = "android", test))]
#[cfg_attr(test, allow(dead_code))]
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Action {
    Load,
    Pick,
    PickReplacement,
    Replace {
        token: String,
    },
    Confirm {
        token: String,
    },
    Cancel {
        token: String,
    },
    SetHidden {
        revision: String,
        id: i64,
        hidden: bool,
    },
    Edit {
        revision: String,
        id: i64,
        note: notes::Note,
        uid: Option<String>,
        tags: Option<Vec<String>>,
    },
    Add {
        uid: String,
        id: i64,
    },
}

fn input(mut reader: impl Read) -> eyre::Result<Overview> {
    let mut bytes = Vec::new();
    (&mut reader).take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_BYTES,
        "档案超过 64 MiB，请分开导入"
    );
    let data = decode(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes[..]))?;
    notes::validate(&data.notes)?;
    ensure!(data.hidden.iter().all(|id| *id > 0), "隐藏记录无效");
    ensure!(
        ids(&data).iter().all(|id| *id <= 9_007_199_254_740_991),
        "漫画编号超出安全范围"
    );
    Ok(data)
}
fn ids(data: &Overview) -> BTreeSet<i64> {
    data.accounts
        .values()
        .flat_map(|a| a.comics.keys().copied())
        .chain(
            data.imported
                .values()
                .flat_map(|a| a.comics.iter().map(|c| c.comic.id)),
        )
        .collect()
}
fn load_at(dir: &Path) -> eyre::Result<(Local, Overview)> {
    let f = match File::open(dir.join(NAME)) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Default::default()),
        Err(e) => return Err(e.into()),
    };
    ensure!(f.metadata()?.len() <= MAX_BYTES, "手机档案过大");
    let file: Snapshot =
        serde_json::from_reader(BufReader::new(f)).wrap_err("本地档案无法读取，已停止写入")?;
    Ok((file.local, file.archive.into_overview()?))
}
fn snapshot(mut local: Local, mut data: Overview) -> eyre::Result<Snapshot> {
    let live = ids(&data);
    local.annotations.retain(|id| live.contains(id));
    data.notes.retain(|id, _| live.contains(id));
    local.edits.retain(|(uid, id)| {
        data.accounts
            .get(uid)
            .is_some_and(|a| a.comics.contains_key(id))
    });
    local.revision = uuid::Uuid::new_v4().to_string();
    Ok(Snapshot {
        local,
        archive: Archive::from_overview(data)?,
    })
}
fn persist(dir: &Path, file: &Snapshot) -> eyre::Result<()> {
    install(dir, file, || Ok(()))
}
fn install(
    dir: &Path,
    file: &Snapshot,
    verify: impl FnOnce() -> eyre::Result<()>,
) -> eyre::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    {
        use std::io::Write;
        let mut writer = std::io::BufWriter::new(tmp.as_file_mut());
        serde_json::to_writer(&mut writer, file)?;
        writer.flush()?;
    }
    ensure!(
        tmp.as_file().metadata()?.len() <= MAX_BYTES,
        "合并结果超过 64 MiB，原档案未修改"
    );
    tmp.as_file().sync_all()?;
    verify()?;
    tmp.persist(dir.join(NAME))?;
    Ok(())
}

fn merge(local: &Local, data: &mut Overview, mut other: Overview) {
    // Repeated imports must not undo a phone edit, even a deliberate empty value.
    other.notes.retain(|id, _| !local.annotations.contains(id));
    // Only replace previously imported metadata when the incoming account is at
    // least as current. An explicit phone edit (including clearing a field) wins.
    let mut fresh = BTreeSet::new();
    let mut dropped = Vec::new();
    for (uid, incoming) in &other.accounts {
        let existing = data.accounts.get(uid);
        let newer = existing.is_none_or(|a| incoming.synced_at >= a.synced_at);
        if newer {
            fresh.extend(incoming.comics.keys().copied());
        }
        if let Some(lib) = other.imported.get_mut(uid) {
            let mut omitted = BTreeSet::new();
            lib.comics.retain(|row| {
                let keep = !local.edits.contains(&(uid.clone(), row.comic.id))
                    && (newer || existing.is_some_and(|a| a.comics.contains_key(&row.comic.id)));
                if !keep {
                    omitted.extend(row.tags.iter().map(|s| s.to_lowercase()));
                }
                keep
            });
            let used: BTreeSet<_> = lib
                .comics
                .iter()
                .flat_map(|r| r.tags.iter().map(|s| s.to_lowercase()))
                .collect();
            lib.tags.retain(|s| {
                !omitted.contains(&s.to_lowercase()) || used.contains(&s.to_lowercase())
            });
        }
        if let Some(old) = existing {
            if newer && !incoming.limited {
                let missing: Vec<_> = old
                    .comics
                    .keys()
                    .filter(|id| !incoming.comics.contains_key(id))
                    .copied()
                    .collect();
                dropped.push((uid.clone(), missing));
            }
        }
    }
    for id in fresh {
        if other.notes.contains_key(&id) && !local.annotations.contains(&id) {
            data.notes.remove(&id);
        }
        if other.tags.contains_key(&id) {
            data.tags.remove(&id);
        }
    }
    changes::merge_import(data, other);
    for (uid, missing) in dropped {
        if let Some(lib) = data.imported.get_mut(&uid) {
            let gone = missing
                .into_iter()
                .filter(|id| !data.accounts[&uid].comics.contains_key(id))
                .collect();
            lib.remove_comics(&gone);
        }
    }
}
fn edit(
    local: &mut Local,
    data: &mut Overview,
    revision: &str,
    id: i64,
    note: notes::Note,
    uid: Option<String>,
    tags: Option<Vec<String>>,
) -> eyre::Result<()> {
    ensure!(
        local.revision == revision && notes::has_source(data, id),
        "档案已变化，请重新打开"
    );
    if let Some(tags) = tags {
        let uid = uid.ok_or_else(|| eyre::eyre!("请选择账号"))?;
        let member = data
            .accounts
            .get(&uid)
            .and_then(|a| a.comics.get(&id))
            .filter(|m| m.confirmed)
            .ok_or_else(|| eyre::eyre!("仅可给已确认收藏的账号设置标签"))?;
        let comic = ComicLabel {
            id,
            title: member.title.clone(),
            author: member.author.clone(),
        };
        data.imported
            .entry(uid.clone())
            .or_default()
            .edit(ClassificationEdit::Assign {
                comic,
                new_tags: tags.clone(),
                tags,
            })?;
        local.edits.insert((uid, id));
    }
    let old = data.notes.remove(&id);
    notes::set_note(&mut data.notes, id, note)?;
    if old.as_ref() != data.notes.get(&id) {
        local.annotations.insert(id);
    }
    Ok(())
}
enum Base {
    Merge(String),
    Replace(Option<[u8; 32]>),
}
// A damaged snapshot has no readable revision. Bind the preview to its exact bytes.
fn fingerprint(dir: &Path) -> eyre::Result<Option<[u8; 32]>> {
    use sha2::{Digest, Sha256};
    let mut f = match File::open(dir.join(NAME)) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut hash = Sha256::new();
    std::io::copy(&mut f, &mut hash)?;
    Ok(Some(hash.finalize().into()))
}
struct Pending {
    token: String,
    base: Base,
    file: Snapshot,
}
#[derive(Default)]
struct Store {
    pending: Option<Pending>,
}
impl Store {
    fn set_hidden(
        &mut self,
        dir: &Path,
        revision: &str,
        id: i64,
        hidden: bool,
    ) -> eyre::Result<Snapshot> {
        let (local, mut data) = load_at(dir)?;
        ensure!(
            id > 0 && local.revision == revision && notes::has_source(&data, id),
            "档案已变化，请重新打开"
        );
        // Visibility belongs to the whole book. Never record a favorite mutation.
        if hidden {
            data.hidden.insert(id);
        } else {
            data.hidden.remove(&id);
        }
        let file = snapshot(local, data)?;
        persist(dir, &file)?;
        self.pending = None;
        Ok(file)
    }

    fn preview(&mut self, dir: &Path, other: Overview) -> eyre::Result<Value> {
        let (local, mut data) = load_at(dir)?;
        let base = local.revision.clone();
        let before = ids(&data);
        let files = ids(&other);
        let accounts = other.accounts.len();
        let limited = other.accounts.values().filter(|a| a.limited).count();
        let hidden = other.hidden.intersection(&files).count();
        ensure!(accounts > 0, "档案没有账号数据");
        merge(&local, &mut data, other);
        let after = ids(&data);
        let token = uuid::Uuid::new_v4().to_string();
        let preview = json!({"token":token,"accounts":accounts,"books":files.len(),"added":after.difference(&before).count(),
        "overlap":before.intersection(&files).count(),"removed":before.difference(&after).count(),
        "total":after.len(),"limited":limited,"hidden":hidden});
        self.pending = Some(Pending {
            token,
            base: Base::Merge(base),
            file: snapshot(local, data)?,
        });
        Ok(preview)
    }
    fn replacement(&mut self, dir: &Path, data: Overview) -> eyre::Result<Value> {
        self.pending = None;
        let books = ids(&data);
        ensure!(
            !books.is_empty() && !data.accounts.is_empty(),
            "空档案不能用于重建"
        );
        let token = uuid::Uuid::new_v4().to_string();
        let preview = json!({"token":token,"accounts":data.accounts.len(),"books":books.len(),
            "hidden":data.hidden.intersection(&books).count(),
            "limited":data.accounts.values().filter(|a| a.limited).count()});
        self.pending = Some(Pending {
            token,
            base: Base::Replace(fingerprint(dir)?),
            file: snapshot(Local::default(), data)?,
        });
        Ok(preview)
    }
    fn confirm(&mut self, dir: &Path, token: &str) -> eyre::Result<Snapshot> {
        self.commit(dir, token, false)
    }
    fn commit(&mut self, dir: &Path, token: &str, replace: bool) -> eyre::Result<Snapshot> {
        ensure!(
            self.pending
                .as_ref()
                .is_some_and(|p| p.token == token && matches!(p.base, Base::Replace(_)) == replace),
            "预览已失效，请重新选择档案"
        );
        let staged = self.pending.take().unwrap();
        match staged.base {
            Base::Merge(revision) => {
                ensure!(
                    load_at(dir)?.0.revision == revision,
                    "档案已变化，请重新预览"
                );
                persist(dir, &staged.file)?;
            }
            Base::Replace(base) => install(dir, &staged.file, || {
                ensure!(fingerprint(dir)? == base, "档案已变化，请重新预览");
                Ok(())
            })?,
        }
        Ok(staged.file)
    }
}

#[cfg(target_os = "android")]
pub(crate) mod android {
    use super::*;
    use crate::extensions::AppHandleExt;
    use tauri_plugin_fs::{FsExt, OpenOptions};
    static STORE: Mutex<Store> = Mutex::new(Store { pending: None });
    fn reply(local: Local, data: Overview) -> eyre::Result<Value> {
        Ok(json!({"revision":local.revision,"archive":Archive::from_overview(data)?}))
    }
    fn saved(file: Snapshot) -> eyre::Result<Value> {
        Ok(json!({"revision":file.local.revision,"archive":file.archive}))
    }
    pub(crate) fn record(
        app: &AppHandle,
        uid: &str,
        name: &str,
        id: i64,
        book: Option<&crate::responses::GetComicRespData>,
    ) -> eyre::Result<()> {
        let mut guard = STORE.lock().map_err(|_| eyre::eyre!("档案忙"))?;
        let dir = app.path().app_data_dir()?;
        let (local, mut data) = load_at(&dir)?;
        let label = data
            .accounts
            .get(uid)
            .map(|a| a.username.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(name)
            .to_string();
        changes::apply(&mut data, uid, &label, id, book);
        persist(&dir, &snapshot(local, data)?)?;
        guard.pending = None;
        Ok(())
    }
    async fn dispatch(app: AppHandle, action: Action) -> eyre::Result<Value> {
        if let Action::Add { ref uid, id } = action {
            let _gate = crate::mobile_accounts::GATE.lock().await;
            let client = app.get_jm_client();
            let line = client.verified_favorite_line(uid).await?;
            let c = client.cross_favorite_detail(&line, id).await?;
            ensure!(
                c.is_favorite && client.favorite_line_matches(&line, uid).await,
                "账号或收藏状态已变化，请刷新"
            );
            record(&app, uid, uid, id, Some(&c))?;
        }
        tauri::async_runtime::spawn_blocking(move || -> eyre::Result<Value> {
            let dir = app.path().app_data_dir()?;
            if matches!(action, Action::Pick | Action::PickReplacement) {
                let Some(path) = app.dialog().file().blocking_pick_file() else {
                    return Ok(Value::Null);
                };
                ensure!(
                    matches!(&path,tauri_plugin_fs::FilePath::Url(u) if u.scheme()=="content"),
                    "请选择系统文件管理器中的 JSON 档案"
                );
                let mut opts = OpenOptions::new();
                opts.read(true);
                let incoming = input(app.fs().open(path, opts)?)?;
                let mut store = STORE.lock().map_err(|_| eyre::eyre!("档案忙"))?;
                return if matches!(action, Action::PickReplacement) {
                    store.replacement(&dir, incoming)
                } else {
                    store.preview(&dir, incoming)
                };
            }
            let mut store = STORE.lock().map_err(|_| eyre::eyre!("档案忙"))?;
            match action {
                Action::Replace { token } => saved(store.commit(&dir, &token, true)?),
                Action::Confirm { token } => saved(store.confirm(&dir, &token)?),
                Action::Cancel { token } => {
                    if store.pending.as_ref().is_some_and(|p| p.token == token) {
                        store.pending = None
                    }
                    Ok(Value::Null)
                }
                Action::SetHidden { revision, id, hidden } => {
                    saved(store.set_hidden(&dir, &revision, id, hidden)?)
                }
                Action::Edit {
                    revision,
                    id,
                    note,
                    uid,
                    tags,
                } => {
                    let (mut local, mut data) = load_at(&dir)?;
                    edit(&mut local, &mut data, &revision, id, note, uid, tags)?;
                    let file = snapshot(local, data)?;
                    persist(&dir, &file)?;
                    store.pending = None;
                    saved(file)
                }
                Action::Load | Action::Add { .. } => {
                    let (local, data) = load_at(&dir)?;
                    reply(local, data)
                }
                Action::Pick | Action::PickReplacement => unreachable!(),
            }
        })
        .await?
    }
    #[tauri::command]
    pub(crate) async fn mobile_library(app: AppHandle, action: Action) -> Result<Value, String> {
        dispatch(app, action).await.map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "android")]
pub(crate) use android::record;

#[cfg(all(test, desktop))]
#[path = "mobile_tests.rs"]
mod tests;
