use super::*;
use crate::responses::GetComicRespData;

pub(super) type Changes = BTreeMap<String, BTreeMap<i64, Change>>;
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Change {
    pub(super) at: u64,
    pub(super) present: bool,
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(desktop)]
pub(super) fn guard(dir: &Path, exclusive: bool) -> eyre::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("favorites-operation.lock"))?;
    if exclusive {
        file.try_lock()
    } else {
        file.try_lock_shared()
    }
    .map_err(|_| eyre::eyre!("其他窗口正在处理收藏，请稍后重试"))?;
    Ok(file)
}

#[cfg(desktop)]
pub(crate) fn shared_guard(app: &AppHandle) -> eyre::Result<File> {
    guard(app.state::<AccountProfile>().shared_data_dir(), false)
}

fn forget(data: &mut Overview, uid: &str, id: i64) {
    if let Some(a) = data.accounts.get_mut(uid) {
        a.comics.remove(&id);
    }
    if let Some(lib) = data.imported.get_mut(uid) {
        lib.remove_comics(&[id].into());
    }
    notes::remove_if_absent(data,id);
}

pub(super) fn apply(
    data: &mut Overview,
    uid: &str,
    name: &str,
    id: i64,
    book: Option<&GetComicRespData>,
) {
    let owner = data.accounts.entry(uid.into()).or_default();
    owner.username = name.into();
    let at = now();
    data.changes.entry(uid.into()).or_default().insert(
        id,
        Change {
            at,
            present: book.is_some(),
        },
    );
    if let Some(book) = book {
        let row = owner.comics.entry(id).or_insert_with(|| Membership {
            title: book.name.clone(),
            author: book.author.join("、"),
            folders: Default::default(),
            rank: None,
            confirmed: true,
        });
        row.confirmed = true;
        data.tags.insert(id, book.tags.clone());
    } else {
        forget(data, uid, id);
    }
}

#[cfg(desktop)]
pub(crate) fn record_current(
    app: &AppHandle,
    uid: &str,
    book: &GetComicRespData,
    present: bool,
) -> eyre::Result<()> {
    let name = app
        .state::<AccountProfile>()
        .classification_profiles()?
        .into_iter()
        .find(|x| x.0 == uid)
        .ok_or_else(|| eyre::eyre!("账号不匹配"))?
        .1;
    update(app, |data| {
        apply(data, uid, &name, book.id, present.then_some(book))
    })?;
    Ok(())
}

// A single-book change is not a complete account snapshot. Preserve it across older imports.
pub(super) fn merge_import(data: &mut Overview, mut other: Overview) {
    data.hidden.extend(other.hidden);
    // A newer single-book addition can be temporarily absent while replacing a
    // snapshot. Decide whether a note is orphaned only after all sources merge.
    let mut pending = other.notes;
    // Tag-only local rows do not take part in snapshot replacement.
    let existing: Vec<_> = data.notes.keys().copied()
        .filter(|id| notes::has_source(data, *id)).collect();
    for id in existing {
        if let Some(note) = data.notes.remove(&id) {
            pending.insert(id, note);
        }
    }
    for (id, tags) in other.tags {
        data.tags.entry(id).or_insert(tags);
    }
    for (uid, snapshot) in other.accounts {
        let new_time = snapshot.synced_at;
        let old_time = data.accounts.get(&uid).map_or(0, |a| a.synced_at);
        let mut merged = data.changes.remove(&uid).unwrap_or_default();
        let incoming = other.changes.remove(&uid).unwrap_or_default();
        let mut additions = BTreeMap::new();
        for (&id, c) in &merged {
            if c.present && c.at >= new_time {
                if let Some(m) = data.accounts.get(&uid).and_then(|a| a.comics.get(&id)) {
                    additions.insert(id, m.clone());
                }
            }
        }
        merged.retain(|id, c| {
            c.at >= new_time
                || (!c.present && !snapshot.comics.get(id).is_some_and(|m| m.confirmed))
        });
        for (id, c) in incoming {
            if c.at <= old_time || merged.get(&id).is_some_and(|old| old.at >= c.at) {
                continue;
            }
            if c.present {
                if let Some(m) = snapshot.comics.get(&id) {
                    additions.insert(id, m.clone());
                } else {
                    continue;
                }
            }
            merged.insert(id, c);
        }
        insert_account(data, uid.clone(), snapshot);
        if let Some(mut lib) = other.imported.remove(&uid) {
            let existing = data.imported.entry(uid.clone()).or_default();
            existing.tags.append(&mut lib.tags);
            existing.comics.append(&mut lib.comics);
        }
        data.accounts
            .entry(uid.clone())
            .or_default()
            .comics
            .extend(additions);
        for (&id, c) in &merged {
            if !c.present {
                forget(data, &uid, id);
            }
        }
        data.changes.insert(uid, merged);
    }
    for (id, note) in pending {
        if notes::has_source(data, id) {
            data.notes.entry(id).or_insert(note);
        }
    }
}

#[cfg(all(test,desktop))]
mod tests {
    use super::*;
    fn comic(id: i64) -> GetComicRespData {
        GetComicRespData {
            id,
            name: format!("item {id}"),
            ..Default::default()
        }
    }
    fn roundtrip(d: Overview) -> Overview {
        Archive::from_overview(d).unwrap().into_overview().unwrap()
    }

    #[test]
    fn old_import_cannot_revive_one_removed_source_or_override_an_addition() {
        let mut d = Overview::default();
        for uid in ["1", "2"] {
            apply(&mut d, uid, uid, 42, Some(&comic(42)));
        }
        let mut old = roundtrip(d);
        old.changes.clear();
        old.accounts.get_mut("1").unwrap().synced_at = 50;
        let mut current = Overview::default();
        apply(&mut current, "1", "first", 42, None);
        apply(&mut current, "1", "first", 50, Some(&comic(50)));
        current.hidden.insert(50);
        merge_import(&mut current, old);
        let after = roundtrip(current);
        assert!(after.hidden.contains(&50));
        assert!(!after.accounts["1"].comics.contains_key(&42));
        assert!(after.accounts["2"].comics.contains_key(&42));
        assert!(after.accounts["1"].comics.contains_key(&50));
    }
    #[test]
    fn local_add_after_deletion_replaces_tombstone() {
        let mut data = Overview::default();
        apply(&mut data, "1", "a", 42, None);
        apply(&mut data, "1", "a", 42, Some(&comic(42)));
        assert!(data.changes["1"][&42].present);
        assert!(roundtrip(data).accounts["1"].comics[&42].confirmed);
    }
    #[test]
    fn v2_seeds_v3_and_old_file_stays_intact() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join(PREVIOUS_FILE);
        let v2 = r#"{"version":2,"accounts":{},"comics":{}}"#;
        std::fs::write(&old, v2).unwrap();
        let mut data = load(dir.path()).unwrap();
        data.hidden.insert(1);
        write_file(
            &dir.path().join(FILE_NAME),
            &Archive::from_overview(data).unwrap(),
        )
        .unwrap();
        assert!(load(dir.path()).unwrap().hidden.contains(&1));
        assert_eq!(std::fs::read_to_string(&old).unwrap(), v2);
    }
    #[test]
    fn concurrent_destructive_actions_are_excluded() {
        let dir = tempfile::tempdir().unwrap();
        let lock = guard(dir.path(), true).unwrap();
        assert!(guard(dir.path(), false).is_err());
        assert!(guard(dir.path(), true).is_err());
        drop(lock);
        let _normal = guard(dir.path(), false).unwrap();
        assert!(guard(dir.path(), true).is_err());
    }
    #[test]
    fn never_load_logged_out_or_expired_session() {
        let dir = tempfile::tempdir().unwrap();
        let files = dir.path().join("files");
        std::fs::create_dir(&files).unwrap();
        let config = dir.path().join("config.json");
        let session = files.join("session.json");
        let write = |time: u64| {
            std::fs::write(
                &session,
                serde_json::json!({"sessions":{"example.org":"mock"},"saved_at":time}).to_string(),
            )
            .unwrap()
        };
        write(now() / 1000);
        std::fs::write(&config, r#"{"autoLogin":false}"#).unwrap();
        assert!(crate::session::for_overview(dir.path()).is_err());
        std::fs::write(&config, r#"{"autoLogin":true}"#).unwrap();
        assert!(crate::session::for_overview(dir.path()).is_ok());
        write(1);
        assert!(crate::session::for_overview(dir.path()).is_err());
        assert!(session.exists());
    }
}

#[cfg(desktop)]
#[tauri::command(async)]
pub(crate) fn set_overview_hidden(
    app: AppHandle,
    ids: Vec<i64>,
    hidden: bool,
    epoch: String,
) -> Result<Archive, String> {
    let run = || -> eyre::Result<_> {
        ensure!(
            !ids.is_empty() && ids.iter().all(|x| *x > 0),
            "没有有效的漫画编号"
        );
        let _guard = shared_guard(&app)?;
        ensure!(
            load(app.state::<AccountProfile>().shared_data_dir())?.epoch == epoch,
            "总览已清空，请刷新"
        );
        update(&app, |o| {
            for id in ids {
                if hidden {
                    o.hidden.insert(id);
                } else {
                    o.hidden.remove(&id);
                }
            }
        })
    };
    run().map_err(|e| e.to_string())
}
