use super::*;

fn entry(name: &str, t: u64) -> Entry {
    Entry {
        name: name.into(),
        followed_at: t,
    }
}
fn list(root: &Path, uid: &str) -> List {
    run(root, Some(uid), uid, Request::List).unwrap()
}
fn seed(root: &Path, uid: &str, authors: Vec<Entry>) {
    let (p, _) = preview(list(root, uid), authors, Mode::Replace);
    commit(root, uid, p, Mode::Replace, true).unwrap();
}
#[test]
fn portable_roundtrip_merge_and_replace() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let (a, b) = (a.path(), b.path());
    seed(a, "11", vec![entry("甲", 90), entry("乙", 60)]);
    seed(b, "22", vec![entry("乙", 70), entry("丙", 20)]);
    seed(b, "33", vec![entry("独立", 5)]);
    let bytes = encode(list(a, "11").authors).unwrap();
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(json.get("uid").is_none());
    let (p, r) = preview(
        list(b, "22"),
        decode(bytes.as_slice()).unwrap(),
        Mode::Merge,
    );
    assert_eq!(
        (
            r["added"].as_u64(),
            r["overlap"].as_u64(),
            r["removed"].as_u64()
        ),
        (Some(1), Some(1), Some(0))
    );
    assert_eq!(commit(b, "22", p, Mode::Merge, false).unwrap(), 3);
    assert_eq!(
        list(b, "22").authors,
        vec![entry("甲", 90), entry("乙", 70), entry("丙", 20)]
    );
    let (p, r) = preview(
        list(b, "22"),
        decode(bytes.as_slice()).unwrap(),
        Mode::Replace,
    );
    assert_eq!(r["removed"], 1);
    commit(b, "22", p, Mode::Replace, true).unwrap();
    assert_eq!(list(b, "33").authors, vec![entry("独立", 5)]);
    assert_eq!(list(b, "22").authors, list(a, "11").authors);
    let back = encode(list(b, "22").authors).unwrap();
    assert_eq!(back, bytes);
    let (p, _) = preview(list(a, "11"), decode(back.as_slice()).unwrap(), Mode::Merge);
    assert_eq!(commit(a, "11", p, Mode::Merge, false).unwrap(), 2);
}
#[test]
fn duplicate_names_equal_times_and_empty_replace() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let bytes = encode(vec![entry("Ａ", 1), entry("乙", 10), entry("A", 10)]).unwrap();
    let (p, r) = preview(
        list(root, "1"),
        decode(bytes.as_slice()).unwrap(),
        Mode::Merge,
    );
    assert_eq!(r["duplicates"], 1);
    commit(root, "1", p, Mode::Merge, false).unwrap();
    assert_eq!(
        list(root, "1").authors,
        vec![entry("乙", 10), entry("A", 10)]
    );
    let (p, _) = preview(list(root, "1"), vec![], Mode::Replace);
    assert!(commit(root, "1", p, Mode::Replace, false).is_err());
    let (p, r) = preview(list(root, "1"), vec![], Mode::Replace);
    assert_eq!(r["removed"], 2);
    assert_eq!(commit(root, "1", p, Mode::Replace, true).unwrap(), 0);
}
#[test]
fn stale_wrong_mode_account_expired_or_replayed() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let plan = || preview(list(root, "1"), vec![], Mode::Replace).0;
    assert!(commit(root, "2", plan(), Mode::Replace, true).is_err());
    assert!(commit(root, "1", plan(), Mode::Merge, true).is_err());
    let mut old = plan();
    old.start -= Duration::from_secs(601);
    assert!(commit(root, "1", old, Mode::Replace, true).is_err());
    let p = plan();
    let token = p.token.clone();
    *PENDING.lock() = Some(p);
    assert!(take("wrong").is_none());
    let p = take(&token).unwrap();
    assert!(take(&token).is_none());
    seed(root, "1", vec![entry("新", 100)]);
    assert!(commit(root, "1", p, Mode::Replace, true).is_err());
    assert_eq!(list(root, "1").authors, vec![entry("新", 100)]);
}
#[test]
fn replacement_failure_keeps_original_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    seed(root, "1", vec![entry("保留", 12)]);
    let dir = root.join("author-following");
    let path = dir.join("1.json");
    let before = fs::read(&path).unwrap();
    let (p, _) = preview(list(root, "1"), vec![], Mode::Replace);
    let guard = lock_list(&dir, "1").unwrap();
    assert!(commit(root, "1", p, Mode::Replace, true).is_err());
    drop(guard);
    assert_eq!(fs::read(&path).unwrap(), before);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let (p, _) = preview(list(root, "1"), vec![], Mode::Replace);
        // Allow reading the old snapshot but deny replacing the target.
        let held = File::options()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        assert!(commit(root, "1", p, Mode::Replace, true).is_err());
        drop(held);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}
#[test]
fn reject_bad_archives() {
    for raw in [
        "{",
        "{}",
        r#"{"format":"other","version":1,"authors":[]}"#,
        r#"{"format":"jmcomic-shelf.author-following","version":2,"authors":[]}"#,
        r#"{"format":"jmcomic-shelf.author-following","version":1,"uid":"1","authors":[]}"#,
    ] {
        assert!(decode(raw.as_bytes()).is_err());
    }
    for bad in [entry("  ", 10), entry("甲/乙", 1), entry("a", 0)] {
        assert!(decode(encode(vec![bad]).unwrap().as_slice()).is_err());
    }
    assert!(decode(std::io::repeat(0)).is_err());
}

#[test]
fn search_tags_round_trip_and_reject_invalid_archives() {
    let data = json!({"format":"jmcomic-shelf.search-tags","version":1,
        "tags":["旅行","校園"],"blocked":["旅行"]});
    let parsed = parse_search_tags(&serde_json::to_vec(&data).unwrap()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), data);
    for (key, value) in [
        ("version", json!(2)), ("format", json!("other")), ("uid", json!(1)),
        ("blocked", json!(vec!["test";11])), ("tags", json!(vec!["test";20001])),
        ("tags", json!([" "])), ("tags", json!(["😀".repeat(65)]))
    ] {
        let mut bad = data.clone();
        bad[key] = value;
        assert!(parse_search_tags(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    assert!(parse_search_tags(b"{").is_err());
    assert!(parse_search_tags(&vec![0; LIMIT as usize+1]).is_err());
}
