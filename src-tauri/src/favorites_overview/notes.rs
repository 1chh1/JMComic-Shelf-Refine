//! One personal annotation per JM ID in the shared local overview only.
use super::*;

pub(super) type Notes = BTreeMap<i64, Note>;
#[derive(Default, Serialize, Deserialize, PartialEq, Debug)]
pub(crate) struct Note {
    alias: String,
    description: String,
}

impl Note {
    fn valid(&self) -> bool {
        self.alias.chars().count() <= 200
            && !self.alias.contains(['\r', '\n'])
            && self.description.chars().count() <= 10000
    }
}

pub(super) fn validate(notes: &Notes) -> eyre::Result<()> {
    ensure!(
        notes.iter().all(|(&id, n)| id > 0 && n.valid()),
        "总览中的别名或简介无效"
    );
    Ok(())
}

pub(super) fn has_source(data: &Overview, id: i64) -> bool {
    data.accounts.values().any(|a| a.comics.contains_key(&id))
        || data
            .imported
            .values()
            .any(|l| l.comics.iter().any(|c| c.comic.id == id))
}

pub(super) fn remove_if_absent(data: &mut Overview, id: i64) {
    if data.notes.contains_key(&id) && !has_source(data, id) {
        data.notes.remove(&id);
    }
}

pub(super) fn set_note(notes: &mut Notes, id: i64, note: Note) -> eyre::Result<()> {
    ensure!(id > 0 && note.valid(), "别名最多 200 字，简介最多 10000 字");
    let note = Note {
        alias: note.alias.trim().to_owned(),
        description: note.description.trim().to_owned(),
    };
    if note == Note::default() {
        notes.remove(&id);
    } else {
        notes.insert(id, note);
    }
    Ok(())
}

#[cfg(desktop)]
#[tauri::command(async)]
pub(crate) fn save_overview_note(
    app: AppHandle,
    comic_id: i64,
    epoch: String,
    note: Note,
) -> Result<Archive, String> {
    let run = || -> eyre::Result<Archive> {
        let profile = app.state::<AccountProfile>();
        let dir = profile.shared_data_dir();
        let _guard = shared_guard(&app)?;
        let _lock = lock_archive(dir)?;
        let mut file = Archive::from_overview(load(dir)?)?;
        ensure!(file.epoch == epoch, "总览已清空，请刷新");
        // Local tag-only rows may exist solely in the presentation overlay.
        if !file.contains(comic_id) {
            ensure!(
                current_archive(&app)?.contains(comic_id),
                "漫画已从总览移除，请刷新"
            );
        }
        set_note(&mut file.notes, comic_id, note)?;
        write_file(&dir.join(FILE_NAME), &file)?;
        with_local_tags(&profile, &mut file)?;
        Ok(file)
    };
    run().map_err(|e| e.to_string())
}

#[cfg(all(test,desktop))]
mod tests {
    use super::*;
    fn note() -> Note {
        Note {
            alias: "译名".into(),
            description: "第一行\n第二行".into(),
        }
    }
    fn sample() -> Overview {
        let mut data = Overview::default();
        let b = crate::responses::GetComicRespData {
            id: 11,
            name: "original".into(),
            ..Default::default()
        };
        for uid in ["1", "2"] {
            changes::apply(&mut data, uid, uid, 11, Some(&b));
        }
        set_note(&mut data.notes, 11, note()).unwrap();
        data
    }
    #[test]
    fn notes_survive_archive_hide_and_partial_removal() {
        let mut data = sample();
        data.hidden.insert(11);
        let dir = tempfile::tempdir().unwrap();
        write_file(
            &dir.path().join(FILE_NAME),
            &Archive::from_overview(data).unwrap(),
        )
        .unwrap();
        let mut restored = load(dir.path()).unwrap();
        assert_eq!(restored.accounts["1"].comics[&11].title, "original");
        changes::apply(&mut restored, "1", "a", 11, None);
        assert_eq!(restored.notes[&11], note());
        changes::apply(&mut restored, "2", "b", 11, None);
        assert!(restored.notes.is_empty());
    }
    #[test]
    fn import_and_sync_prune_only_after_last_source() {
        let mut data = Overview::default();
        changes::merge_import(&mut data, sample());
        assert_eq!(data.notes[&11], note());
        data.notes.get_mut(&11).unwrap().alias = "new".into();
        changes::merge_import(&mut data, sample());
        assert_eq!(data.notes[&11].alias, "new");
        for uid in ["1", "2"] {
            insert_account(
                &mut data,
                uid.into(),
                AccountSnapshot {
                    synced_at: changes::now() + 1,
                    ..Default::default()
                },
            );
        }
        assert!(data.notes.is_empty());
    }
    #[test]
    fn older_snapshot_does_not_erase_note_on_a_newer_single_addition() {
        let mut data = sample();
        changes::apply(&mut data, "2", "b", 11, None);
        let mut older = Overview::default();
        older.accounts.insert(
            "1".into(),
            AccountSnapshot {
                synced_at: 1,
                ..Default::default()
            },
        );
        changes::merge_import(&mut data, older);
        assert!(data.accounts["1"].comics.contains_key(&11));
        assert_eq!(data.notes[&11], note());
    }

    #[test]
    fn clear_and_validate() {
        let mut data = sample();
        set_note(&mut data.notes, 11, Note::default()).unwrap();
        assert!(data.notes.is_empty());
        assert!(set_note(
            &mut data.notes,
            11,
            Note {
                alias: "a".repeat(201),
                ..note()
            }
        )
        .is_err());
    }
}
