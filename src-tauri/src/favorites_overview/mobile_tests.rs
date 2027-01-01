use super::*;
use crate::classification_model::Classification;
use std::io::Cursor;

fn note(alias: &str, description: &str) -> notes::Note {
    serde_json::from_value(json!({"alias":alias,"description":description})).unwrap()
}
fn desktop(n: i64) -> Vec<u8> {
    let mut data = Overview::default();
    for uid in ["101", "202"] {
        let mut a = AccountSnapshot {
            username: format!("测试{uid}"),
            synced_at: 100,
            limited: uid == "202",
            ..Default::default()
        };
        a.folders.insert(1, "周末".into());
        let mut lib = Classification::default();
        for id in 1..=n {
            if uid == "202" && id % 2 == 0 {
                continue;
            }
            a.comics.insert(
                id,
                Membership {
                    title: format!("作品{id}"),
                    author: "作者".into(),
                    folders: [1].into(),
                    rank: Some(id as usize),
                    confirmed: id != 4,
                },
            );
            if id == 1 {
                let tags: Vec<String> = if uid == "101" {
                    vec!["标签1".into(), "标签2".into()]
                } else {
                    vec!["标签2".into(), "标签3".into()]
                };
                lib.edit(ClassificationEdit::Assign {
                    comic: ComicLabel {
                        id,
                        title: "作品1".into(),
                        author: "作者".into(),
                    },
                    tags: tags.clone(),
                    new_tags: tags,
                })
                .unwrap();
            }
        }
        data.accounts.insert(uid.into(), a);
        data.imported.insert(uid.into(), lib);
    }
    data.hidden.insert(3);
    data.tags.insert(1, vec!["原站".into()]);
    data.notes.insert(1, note("别名", "第一行\n第二行"));
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("JMComic-收藏总览.json");
    write_file(&path, &Archive::from_overview(data).unwrap()).unwrap();
    std::fs::read(path).unwrap()
}
fn import(store: &mut Store, dir: &Path, bytes: &[u8]) -> Snapshot {
    let p = store.preview(dir, input(bytes).unwrap()).unwrap();
    store.confirm(dir, p["token"].as_str().unwrap()).unwrap()
}
#[test]
fn desktop_export_6000_books_repeat_and_preserve_edits() {
    let file = desktop(6000);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut store = Store::default();
    let p = store.preview(dir, input(&file[..]).unwrap()).unwrap();
    assert_eq!(p["added"], 6000);
    assert_eq!(p["hidden"], 1);
    assert_eq!(p["limited"], 1);
    assert!(!dir.join(NAME).exists());
    assert!(store.confirm(dir, "stale").is_err());
    let snap = store.confirm(dir, p["token"].as_str().unwrap()).unwrap();
    let json = serde_json::to_value(&snap.archive).unwrap();
    assert_eq!(
        json["comics"]["1"]["customTags"],
        json!(["标签1", "标签2", "标签3"])
    );
    assert_eq!(json["notes"]["1"]["description"], "第一行\n第二行");
    assert_eq!(json["comics"]["1"]["tags"], json!(["原站"]));
    assert_eq!(json["accounts"]["101"]["folders"]["1"], "周末");
    let (mut local, mut data) = load_at(dir).unwrap();
    let rev = local.revision.clone();
    edit(
        &mut local,
        &mut data,
        &rev,
        1,
        note("手机版", "手写简介"),
        Some("101".into()),
        Some(vec![" ABC ".into(), "abc".into()]),
    )
    .unwrap();
    persist(dir, &snapshot(local, data).unwrap()).unwrap();
    for _ in 0..2 {
        let snap = import(&mut store, dir, &file);
        let v = serde_json::to_value(snap.archive).unwrap();
        assert_eq!(v["comics"].as_object().unwrap().len(), 6000);
        assert_eq!(v["notes"]["1"]["alias"], "手机版");
        assert_eq!(
            v["comics"]["1"]["sources"]["101"]["customTags"],
            json!(["ABC"])
        );
        assert_eq!(
            v["comics"]["1"]["sources"]["202"]["customTags"],
            json!(["标签2", "标签3"])
        );
        assert_eq!(v["accounts"]["101"]["customTags"], json!(["ABC"]));
    }
}
#[test]
fn stale_preview_unconfirmed_labels_and_deletions() {
    let bytes = desktop(5);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut store = Store::default();
    import(&mut store, dir, &bytes);
    let pending = store.preview(dir, input(&bytes[..]).unwrap()).unwrap();
    let (mut local, mut data) = load_at(dir).unwrap();
    let rev = local.revision.clone();
    for (id, uid) in [(4, "101"), (1, "999")] {
        assert!(edit(
            &mut local,
            &mut data,
            &rev,
            id,
            note("", ""),
            Some(uid.into()),
            Some(vec!["非法".into()])
        )
        .is_err());
    }
    assert!(edit(&mut local, &mut data, "wrong", 1, note("", ""), None, None).is_err());
    edit(
        &mut local,
        &mut data,
        &rev,
        1,
        note("", ""),
        Some("101".into()),
        Some(vec![]),
    )
    .unwrap();
    persist(dir, &snapshot(local, data).unwrap()).unwrap();
    assert!(store
        .confirm(dir, pending["token"].as_str().unwrap())
        .is_err());
    let file = import(&mut store, dir, &bytes);
    assert!(file.archive.notes.is_empty());
    let (local, mut data) = load_at(dir).unwrap();
    changes::apply(&mut data, "101", "甲", 1, None);
    changes::apply(&mut data, "202", "乙", 1, None);
    persist(dir, &snapshot(local, data).unwrap()).unwrap();
    assert!(!import(&mut store, dir, &bytes).archive.contains(1));
}
#[test]
fn legacy_bom_invalid_and_source_validation() {
    let v1 = json!({"version":1,"accounts":{"1":{"username":"甲","syncedAt":1,"limited":false,"comics":{"1":{"title":"甲","author":"乙","rank":null,"confirmed":true,"folders":[]}}}},"tags":{}});
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::default();
    let mut rebuild = |bytes: String| {
        let p = store
            .replacement(dir.path(), input(Cursor::new(bytes)).unwrap())
            .unwrap();
        store
            .commit(dir.path(), p["token"].as_str().unwrap(), true)
            .unwrap();
        ids(&load_at(dir.path()).unwrap().1).len()
    };
    assert_eq!(rebuild(format!("\u{feff}{v1}")), 1);
    let mut v: Value = serde_json::from_slice(&desktop(3)).unwrap();
    v["version"] = json!(2);
    v.as_object_mut().unwrap().remove("notes");
    assert_eq!(rebuild(v.to_string()), 3);
    v["comics"]["1"]["customTags"] = json!([]);
    assert!(input(Cursor::new(v.to_string())).is_err());
    for bad in ["{", "{}", "{\"version\":4}"] {
        assert!(input(bad.as_bytes()).is_err())
    }
}

#[test]
fn shared_labels_release_after_last_book_and_account() {
    let bytes = desktop(5);
    let mut data = input(&bytes[..]).unwrap();
    let mut local = Local::default();
    edit(
        &mut local,
        &mut data,
        "",
        2,
        note("二", "本机"),
        Some("101".into()),
        Some(vec!["标签1".into()]),
    )
    .unwrap();
    changes::apply(&mut data, "101", "甲", 1, None);
    assert!(data.imported["101"].tags.contains(&"标签1".to_string()));
    assert!(!data.imported["101"].tags.contains(&"标签2".to_string()));
    assert!(data.notes.contains_key(&1));
    assert_eq!(data.imported["202"].comics.len(), 1);
    changes::apply(&mut data, "101", "甲", 2, None);
    assert!(data.imported["101"].tags.is_empty());
    assert!(!data.notes.contains_key(&2));
    changes::apply(&mut data, "202", "乙", 1, None);
    assert!(!data.notes.contains_key(&1));
    let file = snapshot(local, data).unwrap();
    assert!(file.local.edits.is_empty() && file.local.annotations.is_empty());
}
#[test]
fn newer_export_refreshes_unedited_notes_and_limited_snapshot_keeps_history() {
    let bytes = desktop(6);
    let mut data = input(&bytes[..]).unwrap();
    let mut other = input(&bytes[..]).unwrap();
    other.accounts.get_mut("101").unwrap().synced_at = 110;
    other.accounts.get_mut("101").unwrap().limited = true;
    other.accounts.get_mut("101").unwrap().comics.remove(&2);
    other.notes.insert(1, note("桌面更新", "新简介"));
    let local = Local::default();
    merge(&local, &mut data, other);
    assert!(!data.accounts["101"].comics[&2].confirmed);
    assert_eq!(data.notes[&1], note("桌面更新", "新简介"));
    let old = input(&bytes[..]).unwrap();
    // Both accounts in this fixture owned book 1. Advance both to test a stale file.
    data.accounts.get_mut("202").unwrap().synced_at = 110;
    merge(&local, &mut data, old);
    assert_eq!(data.notes[&1], note("桌面更新", "新简介"));
}
#[test]
fn failed_import_never_replaces_valid_phone_state() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let mut store = Store::default();
    import(&mut store, d, &desktop(3));
    let before = std::fs::read(d.join(NAME)).unwrap();
    let mut v: Value = serde_json::from_slice(&desktop(5)).unwrap();
    v["accounts"].as_object_mut().unwrap().remove("101");
    assert!(input(Cursor::new(v.to_string())).is_err());
    assert_eq!(std::fs::read(d.join(NAME)).unwrap(), before);
    assert!(load_at(d).is_ok());
}

#[test]
fn rebuild_is_independent_and_bound_to_mode_and_file() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let mut store = Store::default();
    let mut old = input(&desktop(7)[..]).unwrap();
    let mut local = Local::default();
    edit(
        &mut local,
        &mut old,
        "",
        1,
        note("旧别名", "旧简介"),
        Some("101".into()),
        Some(vec!["仅手机".into()]),
    )
    .unwrap();
    old.hidden.insert(2);
    old.accounts
        .insert("303".into(), AccountSnapshot::default());
    changes::apply(&mut old, "101", "甲", 7, None);
    persist(d, &snapshot(local, old).unwrap()).unwrap();
    let before = std::fs::read(d.join(NAME)).unwrap();
    let mut new = input(&desktop(4)[..]).unwrap();
    changes::apply(&mut new, "202", "测试202", 9, None);
    let expected =
        serde_json::to_value(Archive::from_overview(input(&desktop(4)[..]).unwrap()).unwrap())
            .unwrap();
    let p = store.replacement(d, new).unwrap();
    assert_eq!(p["books"], 4);
    assert_eq!(p["accounts"], 2);
    let token = p["token"].as_str().unwrap();
    assert!(store.confirm(d, token).is_err());
    assert_eq!(std::fs::read(d.join(NAME)).unwrap(), before);
    let result = store.commit(d, token, true).unwrap();
    assert!(store.commit(d, token, true).is_err());
    assert!(result.local.edits.is_empty() && result.local.annotations.is_empty());
    let got = serde_json::to_value(result.archive).unwrap();
    for field in ["comics", "accounts", "notes", "hidden"] {
        assert_eq!(got[field], expected[field], "{field}");
    }
    assert_eq!(got["changes"]["202"]["9"]["present"], false);
    assert!(got["changes"]["101"]["7"].is_null());
    let normal = store.preview(d, input(&desktop(5)[..]).unwrap()).unwrap();
    assert!(store
        .commit(d, normal["token"].as_str().unwrap(), true)
        .is_err());
}

#[test]
fn damaged_target_can_be_rebuilt_but_changed_bytes_invalidate_preview() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let mut store = Store::default();
    std::fs::write(d.join(NAME), b"bad").unwrap();
    assert!(store.replacement(d, Overview::default()).is_err());
    assert!(input(std::io::repeat(0).take(MAX_BYTES + 1)).is_err());
    assert_eq!(std::fs::read(d.join(NAME)).unwrap(), b"bad");
    let new = || input(&desktop(3)[..]).unwrap();
    let p = store.replacement(d, new()).unwrap();
    std::fs::write(d.join(NAME), b"BAD").unwrap();
    assert!(store.commit(d, p["token"].as_str().unwrap(), true).is_err());
    assert_eq!(std::fs::read(d.join(NAME)).unwrap(), b"BAD");
    let p = store.replacement(d, new()).unwrap();
    store.commit(d, p["token"].as_str().unwrap(), true).unwrap();
    assert_eq!(ids(&load_at(d).unwrap().1).len(), 3);
}

#[cfg(windows)]
#[test]
fn failed_atomic_rename_keeps_previous_snapshot_and_consumes_token() {
    use std::os::windows::fs::OpenOptionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let mut store = Store::default();
    import(&mut store, d, &desktop(3));
    let before = std::fs::read(d.join(NAME)).unwrap();
    let p = store
        .replacement(d, input(&desktop(5)[..]).unwrap())
        .unwrap();
    let token = p["token"].as_str().unwrap();
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(d.join(NAME))
        .unwrap();
    let revision = load_at(d).unwrap().0.revision;
    assert!(store.set_hidden(d, &revision, 1, true).is_err());
    assert!(store.pending.is_some());
    assert_eq!(std::fs::read(d.join(NAME)).unwrap(), before);
    assert!(store.commit(d, token, true).is_err());
    drop(lock);
    assert!(store.commit(d, token, true).is_err());
    assert_eq!(std::fs::read(d.join(NAME)).unwrap(), before);
    assert_eq!(std::fs::read_dir(d).unwrap().count(), 1);
}

#[test]
fn visibility_is_local_reversible_and_revision_checked() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut store = Store::default();
    let bytes = desktop(4);
    let first = import(&mut store, dir, &bytes);
    let original = serde_json::to_value(&first.archive).unwrap();
    let rev = &first.local.revision;
    let preview = store.preview(dir, input(&bytes[..]).unwrap()).unwrap();
    let before = std::fs::read(dir.join(NAME)).unwrap();
    for id in [-1, 0, 99] {
        assert!(store.set_hidden(dir, rev, id, true).is_err());
    }
    assert_eq!(std::fs::read(dir.join(NAME)).unwrap(), before);
    let action: Action = serde_json::from_value(json!({
        "kind": "setHidden", "revision": rev, "id": 1, "hidden": true
    })).unwrap();
    let Action::SetHidden { revision, id, hidden } = action else {
        panic!("unexpected library action");
    };
    let hidden = store.set_hidden(dir, &revision, id, hidden).unwrap();
    assert!(store.pending.is_none());
    assert!(store.confirm(dir, preview["token"].as_str().unwrap()).is_err());
    assert!(store.set_hidden(dir, rev, 1, false).is_err());
    let (local, data) = load_at(dir).unwrap();
    assert_eq!(local.revision, hidden.local.revision);
    assert_eq!(data.hidden, [1, 3].into());
    let mut expected = original.clone();
    expected["hidden"] = json!([1, 3]);
    assert_eq!(serde_json::to_value(&hidden.archive).unwrap(), expected);
    let restored = store.set_hidden(dir, &local.revision, 1, false).unwrap();
    assert_eq!(serde_json::to_value(&restored.archive).unwrap(), original);
    let shown = store.set_hidden(dir, &restored.local.revision, 3, false).unwrap();
    store.set_hidden(dir, &shown.local.revision, 4, true).unwrap();
    import(&mut store, dir, &bytes);
    assert_eq!(load_at(dir).unwrap().1.hidden, [3, 4].into());
}

#[test]
fn visibility_includes_classification_only_sources() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let mut data = input(&desktop(3)[..]).unwrap();
    for account in data.accounts.values_mut() {
        account.comics.remove(&1);
    }
    let file = snapshot(Local::default(), data).unwrap();
    persist(dir, &file).unwrap();
    let mut store = Store::default();
    store.set_hidden(dir, &file.local.revision, 1, true).unwrap();
    let (local, data) = load_at(dir).unwrap();
    assert!(data.hidden.contains(&1));
    let restored = store.set_hidden(dir, &local.revision, 1, false).unwrap();
    assert_eq!(serde_json::to_value(restored.archive).unwrap(), serde_json::to_value(file.archive).unwrap());
}
