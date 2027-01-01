use super::*;

#[test]
fn shared_command_contract() {
    let tmp = tempfile::tempdir().unwrap();
    let request: Request =
        serde_json::from_str(r#"{"action":"set","name":"Ａ\uFEFF B","following":true}"#).unwrap();
    let list = run(tmp.path(), Some("42"), "42", request).unwrap();
    let json = serde_json::to_value(&list).unwrap();
    assert_eq!(json["authors"][0]["name"], "A B");
    assert!(json["authors"][0]["followedAt"].as_u64().unwrap() > 0);
    let read: Request = serde_json::from_str(r#"{"action":"list"}"#).unwrap();
    assert_eq!(run(tmp.path(), Some("42"), "42", read).unwrap(), list);
    assert!(serde_json::from_str::<Request>(r#"{"action":"set","name":"A"}"#).is_err());
}
fn set(name: &str, following: bool) -> Request {
    Request::Set {
        name: name.into(),
        following,
    }
}
#[test]
fn independent_accounts_reload_order_and_idempotence() {
    let tmp = tempfile::tempdir().unwrap();
    let call = |uid: &str, r| run(tmp.path(), Some(uid), uid, r).unwrap();
    let first = call("1", set("  Ａ　 画社 ", true));
    assert_eq!(first.authors[0].name, "A 画社");
    call("1", set("乙", true));
    let list = call("1", set("A 画社", true));
    assert_eq!(list.authors.len(), 2);
    assert_eq!(list.authors[1], first.authors[0]);
    assert_eq!(list, call("1", Request::List));
    assert!(call("2", Request::List).authors.is_empty());
    let other = call("2", set("乙", true));
    assert_eq!(first, call("1", set("乙", false)));
    assert_eq!(first, call("1", set("乙", false)));
    assert_eq!(other, call("2", Request::List));
    call("1", set("乙", true));
    call("1", set("A 画社", false));
    assert_eq!(call("1", set("A 画社", true)).authors[0].name, "A 画社");
}
#[test]
fn deny_guest_stale_invalid_uid_and_compound_name() {
    let tmp = tempfile::tempdir().unwrap();
    for uid in ["", "0", "01", "../1", "+1"] {
        assert!(run(tmp.path(), Some(uid), uid, Request::List).is_err());
    }
    for active in [None, Some("2")] {
        assert!(run(tmp.path(), active, "1", Request::List).is_err());
        assert!(run(tmp.path(), active, "1", set("甲", true)).is_err());
    }
    for name in [" ", "甲／乙", "甲，乙", "x\0y"] {
        assert!(run(tmp.path(), Some("1"), "1", set(name, true)).is_err());
    }
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
}
#[test]
fn corrupt_or_wrong_owner_file_is_never_overwritten() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("author-following");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("1.json");
    for raw in [
        "{",
        r#"{"uid":"2","version":1,"authors":[]}"#,
        r#"{"uid":"1","version":2,"authors":[]}"#,
        r#"{"uid":"1","version":1,"authors":[{"name":"A","followedAt":1},{"name":"A","followedAt":1}]}"#,
    ] {
        fs::write(&path, raw).unwrap();
        assert!(run(tmp.path(), Some("1"), "1", set("A", true)).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
    }
}
#[test]
fn busy_writer_does_not_overwrite() {
    let tmp = tempfile::tempdir().unwrap();
    let call = |r| run(tmp.path(), Some("7"), "7", r);
    let before = call(set("A", true)).unwrap();
    let lock = File::open(tmp.path().join("author-following/7.lock")).unwrap();
    lock.try_lock().unwrap();
    assert!(call(set("B", true)).is_err());
    assert_eq!(before, call(Request::List).unwrap());
    drop(lock);
    assert_eq!(call(set("B", true)).unwrap().authors.len(), 2);
}
