//! Read-only projection. No sessions, account switching or live requests.
use super::*;

pub(crate) const ARCHIVE: &str = FILE_NAME;

#[derive(Default, Serialize)]
pub(crate) struct Source {
    name: String,
    count: Option<u64>,
    ids: BTreeSet<i64>,
    removed: Vec<i64>,
}

fn project(
    data: Overview,
    uid: &str,
    index: impl FnOnce() -> Vec<i64>,
    counts: BTreeMap<String, u64>,
) -> BTreeMap<String, Source> {
    let use_index = data.accounts.get(uid).is_none_or(|a| a.synced_at == 0);
    let mut sources = BTreeMap::<String, Source>::new();
    if use_index {
        sources
            .entry(uid.to_owned())
            .or_default()
            .ids
            .extend(index());
    }
    for (owner, account) in data.accounts {
        let source = sources.entry(owner).or_default();
        source.name = account.username;
        for (id, member) in account.comics {
            if member.confirmed {
                source.ids.insert(id);
            } else {
                source.ids.remove(&id);
            }
        }
    }
    for (owner, changes) in data.changes {
        let source = sources.entry(owner).or_default();
        for (id, change) in changes {
            if !change.present {
                source.ids.remove(&id);
                source.removed.push(id);
            }
        }
    }
    for (uid, source) in &mut sources {
        source.count = counts.get(uid).copied();
    }
    sources
}

#[tauri::command(async)]
pub(crate) fn get_bookmark_sources(
    app: AppHandle,
    account_uid: String,
) -> Result<BTreeMap<String, Source>, String> {
    let profile = app.state::<AccountProfile>();
    let root = profile.shared_data_dir();
    let result = || -> eyre::Result<_> {
        let accounts = profile.classification_profiles()?;
        ensure!(
            accounts.iter().any(|a| a.0 == account_uid),
            "当前账号未绑定"
        );
        let mut sources = project(
            load(root)?,
            &account_uid,
            || crate::favorites_index::bookmark_ids(&app, &account_uid),
            cross::counts(root).unwrap_or_default(),
        );
        for (uid, name, _) in accounts {
            if let Some(source) = sources.get_mut(&uid) {
                source.name = name;
            }
        }
        Ok(sources)
    };
    result().map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmed_hidden_and_removed_are_distinct() {
        let mut data = Overview::default();
        let book = crate::responses::GetComicRespData {
            id: 41,
            ..Default::default()
        };
        changes::apply(&mut data, "1", "A", 41, Some(&book));
        changes::apply(&mut data, "2", "B", 41, Some(&book));
        changes::apply(&mut data, "1", "A", 42, None);
        changes::apply(&mut data, "1", "A", 43, Some(&book));
        data.accounts
            .get_mut("1")
            .unwrap()
            .comics
            .get_mut(&43)
            .unwrap()
            .confirmed = false;
        data.hidden.insert(41);
        let result = project(data, "1", || vec![42, 43, 44], [("1".into(), 1980)].into());
        assert_eq!(result["1"].count, Some(1980));
        assert_eq!(result["1"].ids, BTreeSet::from([41, 44]));
        assert_eq!(result["1"].removed, vec![42]);
        assert_eq!(result["2"].ids, BTreeSet::from([41]));
    }
    #[test]
    fn synced_account_does_not_resurrect_old_index_rows() {
        let mut data = Overview::default();
        data.accounts.insert(
            "1".into(),
            AccountSnapshot {
                synced_at: 1,
                ..Default::default()
            },
        );
        let result = project(
            data,
            "1",
            || panic!("no index lookup needed"),
            BTreeMap::new(),
        );
        assert!(result["1"].ids.is_empty());
    }
}
