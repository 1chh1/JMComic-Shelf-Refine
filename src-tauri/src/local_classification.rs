use std::{
    collections::HashSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use eyre::{ensure, eyre, WrapErr};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

use crate::extensions::AppHandleExt;

pub(crate) static FAVORITE_ACCOUNT: Mutex<FavoriteAccount> = Mutex::const_new(FavoriteAccount {
    uid: None,
    revision: 0,
});

pub(crate) struct FavoriteAccount {
    uid: Option<String>,
    revision: u64,
}

impl FavoriteAccount {
    pub(crate) fn set(&mut self, uid: Option<String>) {
        self.uid = uid;
        self.changed();
    }

    pub(crate) fn uid(&self) -> eyre::Result<&str> {
        self.uid
            .as_deref()
            .ok_or_else(|| eyre!("登录后才能管理收藏标签"))
    }

    pub(crate) fn changed(&mut self) {
        self.revision += 1;
    }

    pub(crate) fn require(&self, expected_uid: &str) -> eyre::Result<()> {
        ensure!(self.uid()? == expected_uid, "当前账号已切换，请重试");
        Ok(())
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct ComicLabel {
    pub id: i64,
    pub title: String,
    pub author: String,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct ClassifiedComic {
    #[serde(flatten)]
    pub(crate) comic: ComicLabel,
    pub(crate) tags: Vec<String>,
}

#[derive(Default, Deserialize, Serialize)]
pub struct Classification {
    pub(crate) tags: Vec<String>,
    pub(crate) comics: Vec<ClassifiedComic>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ClassificationEdit {
    #[serde(rename_all = "camelCase")]
    Assign {
        comic: ComicLabel,
        tags: Vec<String>,
        new_tags: Vec<String>,
    },
    Create {
        name: String,
    },
    Rename {
        from: String,
        to: String,
    },
    Delete {
        name: String,
    },
}

impl Classification {
    fn add_tag(&mut self, name: &str) -> eyre::Result<String> {
        let name = validate_tag(name)?;
        let key = name.to_lowercase();
        if let Some(existing) = self.tags.iter().find(|tag| tag.to_lowercase() == key) {
            return Ok(existing.clone());
        }
        self.tags.push(name.to_owned());
        Ok(name.to_owned())
    }

    fn edit(&mut self, edit: ClassificationEdit) -> eyre::Result<()> {
        match edit {
            ClassificationEdit::Assign {
                comic,
                tags,
                new_tags,
            } => {
                ensure!(comic.id > 0, "漫画编号无效");
                for name in new_tags {
                    self.add_tag(&name)?;
                }
                let mut assigned = Vec::new();
                for name in tags {
                    let key = validate_tag(&name)?.to_lowercase();
                    let tag = self
                        .tags
                        .iter()
                        .find(|tag| tag.to_lowercase() == key)
                        .ok_or_else(|| eyre!("标签已被修改，请重新选择"))?;
                    if !assigned.contains(tag) {
                        assigned.push(tag.clone());
                    }
                }

                let existing = self
                    .comics
                    .iter()
                    .position(|item| item.comic.id == comic.id);
                let released = existing
                    .map(|index| self.comics.remove(index).tags)
                    .unwrap_or_default();
                if !assigned.is_empty() {
                    let index = existing.unwrap_or(self.comics.len());
                    self.comics.insert(
                        index,
                        ClassifiedComic {
                            comic,
                            tags: assigned,
                        },
                    );
                }
                self.prune_released_tags(released);
            }
            ClassificationEdit::Create { name } => {
                self.add_tag(&name)?;
            }
            ClassificationEdit::Rename { from, to } => {
                let to = validate_tag(&to)?;
                let key = to.to_lowercase();
                ensure!(
                    !self
                        .tags
                        .iter()
                        .any(|tag| *tag != from && tag.to_lowercase() == key),
                    "同名标签已存在"
                );
                let old = self
                    .tags
                    .iter_mut()
                    .find(|tag| **tag == from)
                    .ok_or_else(|| eyre!("找不到该标签"))?;
                *old = to.to_owned();
                for item in &mut self.comics {
                    for tag in &mut item.tags {
                        if *tag == from {
                            *tag = to.to_owned();
                        }
                    }
                }
            }
            ClassificationEdit::Delete { name } => {
                self.tags.retain(|tag| *tag != name);
                for item in &mut self.comics {
                    item.tags.retain(|tag| *tag != name);
                }
                self.comics.retain(|item| !item.tags.is_empty());
            }
        }
        Ok(())
    }

    fn remove_comics(&mut self, ids: &HashSet<i64>) -> bool {
        let before = self.comics.len();
        let mut released = Vec::new();
        self.comics.retain(|item| {
            if ids.contains(&item.comic.id) {
                released.extend(item.tags.iter().cloned());
                return false;
            }
            true
        });
        self.prune_released_tags(released);
        self.comics.len() != before
    }

    fn prune_released_tags(&mut self, tags: Vec<String>) {
        if tags.is_empty() {
            return;
        }
        let released: HashSet<_> = tags.iter().collect();
        let still_used: HashSet<_> = self.comics.iter().flat_map(|item| &item.tags).collect();
        self.tags
            .retain(|tag| !released.contains(tag) || still_used.contains(tag));
    }
}

pub(crate) fn validate_tag(name: &str) -> eyre::Result<&str> {
    let name = name.trim();
    ensure!(
        !name.is_empty() && name.chars().count() <= 40 && !name.chars().any(char::is_control),
        "标签名称须为 1 到 40 个字符"
    );
    Ok(name)
}

fn read(path: &Path) -> eyre::Result<Classification> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).wrap_err("本地分类文件格式无效"),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Classification::default()),
        Err(error) => Err(error).wrap_err("无法读取本地分类文件"),
    }
}

fn update(directory: &Path, edit: ClassificationEdit) -> eyre::Result<Classification> {
    change(directory, |data| {
        data.edit(edit)?;
        Ok(true)
    })
}

fn change(
    directory: &Path,
    apply: impl FnOnce(&mut Classification) -> eyre::Result<bool>,
) -> eyre::Result<Classification> {
    fs::create_dir_all(directory).wrap_err("无法创建本地分类目录")?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join("classification.lock"))
        .wrap_err("无法打开本地分类锁")?;
    lock.lock().wrap_err("无法锁定本地分类文件")?;

    let path = directory.join("classification.json");
    let mut data = read(&path)?;
    if !apply(&mut data)? || (data.tags.is_empty() && !path.exists()) {
        return Ok(data);
    }
    let mut staged =
        tempfile::NamedTempFile::new_in(directory).wrap_err("无法创建本地分类临时文件")?;
    serde_json::to_writer_pretty(staged.as_file_mut(), &data).wrap_err("无法写入本地分类数据")?;
    staged
        .as_file()
        .sync_all()
        .wrap_err("无法同步本地分类数据")?;
    staged.persist(path).wrap_err("无法保存本地分类文件")?;
    Ok(data)
}

fn library_directory(app_data: &Path, account_uid: Option<&str>) -> eyre::Result<PathBuf> {
    let root = app_data.join("local-classification");
    let Some(uid) = account_uid else {
        return Ok(root.join("guest"));
    };
    let id = uid
        .parse::<u64>()
        .ok()
        .filter(|id| *id > 0 && uid.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or_else(|| eyre!("无法识别当前账号，请重新登录"))?;
    Ok(root.join("accounts").join(id.to_string()))
}

pub(crate) fn read_account_library(app_data: &Path, uid: &str) -> eyre::Result<Classification> {
    read(&library_directory(app_data, Some(uid))?.join("classification.json"))
}

pub(crate) fn import_account_library(source: &Path, target: &Path, uid: &str) -> eyre::Result<()> {
    let source_file = library_directory(source, Some(uid))?.join("classification.json");
    let target_directory = library_directory(target, Some(uid))?;
    if target_directory.join("classification.json").try_exists()? || !source_file.try_exists()? {
        return Ok(());
    }
    let library = read(&source_file)?;
    if !library.tags.is_empty() {
        change(&target_directory, |target_library| {
            *target_library = library;
            Ok(true)
        })?;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_local_classification(
    app: AppHandle,
    account_uid: Option<String>,
) -> Result<Classification, String> {
    let Some(uid) = account_uid else {
        return Ok(Classification::default());
    };
    FAVORITE_ACCOUNT
        .lock()
        .await
        .require(&uid)
        .map_err(|error| error.to_string())?;
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    let directory = library_directory(&app_data, Some(&uid)).map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || read(&directory.join("classification.json")))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn edit_local_classification(
    app: AppHandle,
    account_uid: String,
    edit: ClassificationEdit,
) -> Result<Classification, String> {
    let mut account = FAVORITE_ACCOUNT.lock().await;
    account
        .require(&account_uid)
        .map_err(|error| error.to_string())?;
    account.changed();
    if let ClassificationEdit::Assign { comic, .. } = &edit {
        require_favorite(&app, &account_uid, comic.id)
            .await
            .map_err(|error| error.to_string())?;
    }
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    let directory =
        library_directory(&app_data, Some(&account_uid)).map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || update(&directory, edit))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

async fn require_favorite(app: &AppHandle, uid: &str, comic_id: i64) -> eyre::Result<()> {
    ensure!(comic_id > 0, "漫画编号无效");
    let statuses = app
        .get_jm_client()
        .favorite_statuses_for_account(uid, &[comic_id])
        .await?;
    match statuses.as_slice() {
        [(_, true)] => Ok(()),
        [(_, false)] => {
            remove_unfavorited(app, uid, HashSet::from([comic_id])).await?;
            Err(eyre!("请先收藏这本漫画，再为它添加标签"))
        }
        _ => Err(eyre!("无法确认这本漫画的收藏状态，请稍后重试")),
    }
}

#[tauri::command]
pub async fn check_local_classification_favorite(
    app: AppHandle,
    account_uid: String,
    comic_id: i64,
) -> Result<(), String> {
    let account = FAVORITE_ACCOUNT.lock().await;
    account
        .require(&account_uid)
        .map_err(|error| error.to_string())?;
    require_favorite(&app, &account_uid, comic_id)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn sync_local_classification_favorites(
    app: AppHandle,
    account_uid: String,
) -> Result<(), String> {
    let revision = {
        let account = FAVORITE_ACCOUNT.lock().await;
        account
            .require(&account_uid)
            .map_err(|error| error.to_string())?;
        account.revision
    };
    let data = get_local_classification(app.clone(), Some(account_uid.clone())).await?;
    let comic_ids: Vec<_> = data.comics.iter().map(|item| item.comic.id).collect();
    if comic_ids.is_empty() {
        return Ok(());
    }
    let statuses = app
        .get_jm_client()
        .favorite_statuses_for_account(&account_uid, &comic_ids)
        .await
        .map_err(|error| error.to_string())?;
    let removed = statuses
        .into_iter()
        .filter_map(|(id, favorited)| (!favorited).then_some(id))
        .collect();
    let account = FAVORITE_ACCOUNT.lock().await;
    if account.revision == revision {
        remove_unfavorited(&app, &account_uid, removed)
            .await
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub(crate) async fn remove_unfavorited(
    app: &AppHandle,
    uid: &str,
    comic_ids: HashSet<i64>,
) -> eyre::Result<()> {
    if comic_ids.is_empty() {
        return Ok(());
    }
    let directory = library_directory(&app.path().app_data_dir()?, Some(uid))?;
    let comic_ids = tauri::async_runtime::spawn_blocking(move || {
        if directory.join("classification.json").try_exists()? {
            change(&directory, |data| Ok(data.remove_comics(&comic_ids)))?;
        }
        Ok::<_, eyre::Report>(comic_ids)
    })
    .await??;
    app.emit(
        "local-classification-favorites-removed",
        serde_json::json!({ "accountUid": uid, "comicIds": comic_ids }),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_only_the_matching_legacy_account_and_keeps_both_libraries_independent() {
        let legacy = tempfile::tempdir().unwrap();
        let profile = tempfile::tempdir().unwrap();
        let legacy_dir = library_directory(legacy.path(), Some("101")).unwrap();
        update(&legacy_dir, assign(1, &["旧标签"], &["旧标签"])).unwrap();
        let other_dir = library_directory(legacy.path(), Some("202")).unwrap();
        update(&other_dir, assign(2, &["其他账号"], &["其他账号"])).unwrap();
        import_account_library(legacy.path(), profile.path(), "101").unwrap();
        let imported = library_directory(profile.path(), Some("101")).unwrap();
        let legacy_file = legacy_dir.join("classification.json");
        let imported_file = imported.join("classification.json");
        assert_eq!(fs::read(&legacy_file).unwrap(), fs::read(&imported_file).unwrap());
        assert!(!library_directory(profile.path(), Some("202")).unwrap().exists());

        update(&imported, assign(3, &["新标签"], &["新标签"])).unwrap();
        let updated = fs::read(&imported_file).unwrap();
        import_account_library(legacy.path(), profile.path(), "101").unwrap();
        assert_eq!(updated, fs::read(&imported_file).unwrap());
        assert_ne!(updated, fs::read(&legacy_file).unwrap());
    }

    fn assign(id: i64, tags: &[&str], new_tags: &[&str]) -> ClassificationEdit {
        ClassificationEdit::Assign {
            comic: ComicLabel {
                id,
                title: format!("测试漫画 {id}"),
                author: String::new(),
            },
            tags: tags.iter().map(|tag| (*tag).into()).collect(),
            new_tags: new_tags.iter().map(|tag| (*tag).into()).collect(),
        }
    }

    #[test]
    fn reusable_labels_survive_reload_and_rename_updates_both_comics() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        update(path, assign(1, &["要重读", "短篇"], &[" 要重读 ", "短篇"])).unwrap();
        update(path, assign(2, &["要重读"], &[])).unwrap();
        update(
            path,
            ClassificationEdit::Rename {
                from: "要重读".into(),
                to: "重读".into(),
            },
        )
        .unwrap();

        let saved = read(&path.join("classification.json")).unwrap();
        assert_eq!(saved.tags, ["重读", "短篇"]);
        assert_eq!(saved.comics[0].tags, ["重读", "短篇"]);
        assert_eq!(saved.comics[1].tags, ["重读"]);

        update(
            path,
            ClassificationEdit::Delete {
                name: "重读".into(),
            },
        )
        .unwrap();
        update(path, assign(1, &[], &[])).unwrap();
        let saved = read(&path.join("classification.json")).unwrap();
        assert!(saved.tags.is_empty());
        assert!(saved.comics.is_empty());
    }

    #[test]
    fn unfavoriting_removes_the_book_and_releases_only_its_last_used_tags() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        update(
            path,
            ClassificationEdit::Create {
                name: "预建标签".into(),
            },
        )
        .unwrap();
        update(path, assign(1, &["共用", "独用"], &["共用", "独用"])).unwrap();
        update(path, assign(2, &["共用"], &[])).unwrap();

        change(path, |data| Ok(data.remove_comics(&HashSet::from([1])))).unwrap();
        let saved = read(&path.join("classification.json")).unwrap();
        assert_eq!(saved.tags, ["预建标签", "共用"]);
        assert_eq!(saved.comics.len(), 1);
        assert_eq!(saved.comics[0].comic.id, 2);

        change(path, |data| {
            Ok(data.remove_comics(&HashSet::from([1, 2, 999])))
        })
        .unwrap();
        let saved = read(&path.join("classification.json")).unwrap();
        assert_eq!(saved.tags, ["预建标签"]);
        assert!(saved.comics.is_empty());
    }

    #[test]
    fn a_previous_account_cannot_edit_the_current_favorite_classification() {
        let mut session = FavoriteAccount {
            uid: None,
            revision: 0,
        };
        assert!(session.require("101").is_err());
        session.set(Some("101".into()));
        assert!(session.require("101").is_ok());
        let previous_revision = session.revision;
        session.set(Some("202".into()));
        assert!(session.require("101").is_err());
        assert!(session.require("202").is_ok());
        assert_ne!(previous_revision, session.revision);
    }

    #[test]
    fn a_stale_assignment_does_not_restore_a_deleted_label_or_save_a_partial_edit() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        update(path, assign(1, &["保留"], &["保留"])).unwrap();
        assert!(update(path, assign(2, &["已删除", "临时"], &["临时"])).is_err());

        let saved = read(&path.join("classification.json")).unwrap();
        assert_eq!(saved.tags, ["保留"]);
        assert_eq!(saved.comics.len(), 1);
    }

    #[test]
    fn each_account_and_guest_have_an_independent_library() {
        let app_data = tempfile::tempdir().unwrap();
        let root = app_data.path();
        let legacy = root.join("local-classification");
        let account_a = library_directory(root, Some("101")).unwrap();
        let account_b = library_directory(root, Some("202")).unwrap();
        let guest = library_directory(root, None).unwrap();
        let classification_file = |dir: &Path| dir.join("classification.json");

        update(&legacy, assign(7, &["旧版本"], &["旧版本"])).unwrap();
        update(&account_a, assign(7, &["账号甲"], &["账号甲"])).unwrap();
        assert!(read(&classification_file(&account_b))
            .unwrap()
            .tags
            .is_empty());
        assert!(read(&classification_file(&guest))
            .unwrap()
            .comics
            .is_empty());
        assert!(!account_b.exists());
        assert!(!guest.exists());

        update(&account_b, assign(7, &[], &[])).unwrap();
        assert!(!classification_file(&account_b).exists());
        update(&account_b, assign(7, &["账号乙"], &["账号乙"])).unwrap();
        update(&guest, assign(7, &["访客"], &["访客"])).unwrap();

        for (directory, expected) in [
            (account_a, "账号甲"),
            (account_b, "账号乙"),
            (guest, "访客"),
            (legacy, "旧版本"),
        ] {
            let loaded = read(&classification_file(&directory)).unwrap();
            assert_eq!(loaded.tags, [expected]);
            assert_eq!(loaded.comics[0].comic.id, 7);
            assert_eq!(loaded.comics[0].tags, [expected]);
        }
    }

    #[test]
    fn an_invalid_account_uid_cannot_select_a_storage_path() {
        for uid in ["", "0", "../guest", "1/202", "guest", "+101"] {
            assert!(library_directory(Path::new("app-data"), Some(uid)).is_err());
        }
    }
}
