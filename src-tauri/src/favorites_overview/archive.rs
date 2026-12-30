#[cfg(desktop)]
use super::AccountProfile;
#[cfg(desktop)]
use crate::local_classification::read_account_library;
use super::{AccountSnapshot, Membership, Overview};
use crate::classification_model::{
    validate_tag, Classification, ClassifiedComic, ComicLabel,
};
use eyre::{ensure, Context};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 每个编号只有一条作品记录。账号只保留收藏位置和标签归属，不复制作品元数据。
#[derive(Serialize, Deserialize)]
pub(crate) struct Archive {
    version: u32,
    #[serde(default)]
    pub(super) epoch: String,
    #[serde(default)]
    hidden: BTreeSet<i64>,
    #[serde(default)]
    changes: super::changes::Changes,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) notes: super::notes::Notes,
    accounts: BTreeMap<String, Owner>,
    comics: BTreeMap<i64, Book>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Owner {
    username: String,
    synced_at: u64,
    limited: bool,
    folders: BTreeMap<i64, String>,
    custom_tags: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Book {
    title: String,
    author: String,
    tags: Option<Vec<String>>,
    custom_tags: Vec<String>,
    sources: BTreeMap<String, Source>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    favorite: Option<Favorite>,
    custom_tags: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Favorite {
    folders: BTreeSet<i64>,
    rank: Option<usize>,
    confirmed: bool,
}

// 与本地分类一致，忽略首尾空白和大小写，显示时保留第一次出现的写法。
fn extend_tags(dest: &mut Vec<String>, tags: &[String]) -> eyre::Result<()> {
    if tags.is_empty() {
        return Ok(());
    }
    let mut keys: BTreeSet<_> = dest.iter().map(|name| name.to_lowercase()).collect();
    for name in tags {
        let name = validate_tag(name)?;
        if keys.insert(name.to_lowercase()) {
            dest.push(name.to_owned());
        }
    }
    Ok(())
}

impl Archive {
    pub(super) fn title(&self, id: i64) -> String {
        self.comics
            .get(&id)
            .map(|b| b.title.clone())
            .unwrap_or_default()
    }
    pub(super) fn hidden(&self, id: i64) -> bool {
        self.hidden.contains(&id)
    }
    pub(super) fn confirmed(&self, id: i64, uid: &str) -> bool {
        self.comics
            .get(&id)
            .and_then(|b| b.sources.get(uid))
            .and_then(|s| s.favorite.as_ref())
            .is_some_and(|entry| entry.confirmed)
    }
    pub(super) fn sources(&self, id: i64) -> impl Iterator<Item = &str> {
        self.comics
            .get(&id)
            .into_iter()
            .flat_map(|b| b.sources.keys().map(String::as_str))
    }
    #[cfg(desktop)]
    pub(super) fn merge_labels(
        &self,
        id: i64,
        from: &str,
        into: &str,
        dir: &std::path::Path,
    ) -> eyre::Result<()> {
        let book = self
            .comics
            .get(&id)
            .ok_or_else(|| eyre::eyre!("漫画已不在总览中"))?;
        let mut tags = Vec::new();
        for uid in [into, from] {
            let source = book
                .sources
                .get(uid)
                .ok_or_else(|| eyre::eyre!("分类来源已变化"))?;
            extend_tags(&mut tags, &source.custom_tags)?;
        }
        crate::local_classification::merge_for_profile(
            dir,
            into,
            ComicLabel {
                id,
                title: book.title.clone(),
                author: book.author.clone(),
            },
            &tags,
        )
    }

    pub(super) fn contains(&self, id: i64) -> bool {
        self.comics.contains_key(&id)
    }
    #[cfg(desktop)]
    pub(super) fn external_sources(
        &self,
        ids: &BTreeSet<i64>,
        profiles: &[(String, String, std::path::PathBuf)],
    ) -> Vec<String> {
        self.accounts
            .iter()
            .filter(|(uid, _)| {
                !profiles.iter().any(|p| &p.0 == *uid)
                    && ids.iter().any(|id| {
                        self.comics
                            .get(id)
                            .is_some_and(|c| c.sources.contains_key(*uid))
                    })
            })
            .map(|(_, a)| a.username.clone())
            .collect()
    }
    pub(super) fn from_overview(overview: Overview) -> eyre::Result<Self> {
        let mut file = Self {
            version: 3,
            notes: overview.notes,
            epoch: overview.epoch,
            hidden: overview.hidden,
            changes: overview.changes,
            accounts: BTreeMap::new(),
            comics: BTreeMap::new(),
        };
        let mut metadata_priority = BTreeMap::new();
        for (uid, owner) in overview.accounts {
            file.accounts.insert(
                uid.clone(),
                Owner {
                    username: owner.username,
                    synced_at: owner.synced_at,
                    limited: owner.limited,
                    folders: owner.folders,
                    custom_tags: Vec::new(),
                },
            );
            for (id, item) in owner.comics {
                let book = file.comics.entry(id).or_default();
                let priority = (item.confirmed, owner.synced_at);
                if metadata_priority.get(&id).is_none_or(|old| priority > *old) {
                    metadata_priority.insert(id, priority);
                    book.title = item.title;
                    book.author = item.author;
                }
                book.sources.entry(uid.clone()).or_default().favorite = Some(Favorite {
                    folders: item.folders,
                    rank: item.rank,
                    confirmed: item.confirmed,
                });
            }
        }
        for (uid, library) in overview.imported {
            file.add_library(&uid, library)?;
        }
        for (id, tags) in overview.tags {
            if let Some(book) = file.comics.get_mut(&id) {
                book.tags = Some(tags);
            }
        }
        Ok(file)
    }

    fn add_library(&mut self, uid: &str, library: Classification) -> eyre::Result<()> {
        let owner = self
            .accounts
            .get_mut(uid)
            .ok_or_else(|| eyre::eyre!("找不到分类所属账号"))?;
        let mut names = library.tags;
        for item in library.comics {
            ensure!(item.comic.id > 0, "分类记录中的漫画编号无效");
            if item.tags.is_empty() {
                continue;
            }
            let book = self.comics.entry(item.comic.id).or_insert_with(|| Book {
                title: item.comic.title,
                author: item.comic.author,
                ..Book::default()
            });
            let source = book.sources.entry(uid.to_owned()).or_default();
            extend_tags(&mut source.custom_tags, &item.tags)?;
            extend_tags(&mut book.custom_tags, &item.tags)?;
            names.extend(item.tags);
        }
        extend_tags(&mut owner.custom_tags, &names)
    }

    pub(super) fn into_overview(self) -> eyre::Result<Overview> {
        ensure!(
            self.hidden.iter().all(|id| *id > 0)
                && self
                    .changes
                    .iter()
                    .all(|(uid, entries)| self.accounts.contains_key(uid)
                        && entries.iter().all(|(id, x)| *id > 0 && x.at > 0)),
            "档案内的变更记录无效"
        );
        super::notes::validate(&self.notes)?;
        let mut data = Overview {
            notes: self.notes,
            epoch: self.epoch,
            hidden: self.hidden,
            changes: self.changes,
            ..Default::default()
        };
        for (uid, owner) in self.accounts {
            let mut library = Classification::default();
            extend_tags(&mut library.tags, &owner.custom_tags)?;
            data.imported.insert(uid.clone(), library);
            data.accounts.insert(
                uid,
                AccountSnapshot {
                    username: owner.username,
                    synced_at: owner.synced_at,
                    limited: owner.limited,
                    folders: owner.folders,
                    comics: BTreeMap::new(),
                },
            );
        }
        for (id, book) in self.comics {
            ensure!(
                id > 0 && !book.sources.is_empty(),
                "档案中的漫画编号或来源无效"
            );
            if let Some(tags) = book.tags {
                data.tags.insert(id, tags);
            }
            let mut union = Vec::new();
            for (uid, source) in book.sources {
                let owner = data
                    .accounts
                    .get_mut(&uid)
                    .ok_or_else(|| eyre::eyre!("漫画来源账号不存在"))?;
                ensure!(
                    source.favorite.is_some() || !source.custom_tags.is_empty(),
                    "档案含有空的漫画来源"
                );
                if let Some(item) = source.favorite {
                    owner.comics.insert(
                        id,
                        Membership {
                            title: book.title.clone(),
                            author: book.author.clone(),
                            folders: item.folders,
                            rank: item.rank,
                            confirmed: item.confirmed,
                        },
                    );
                }
                if !source.custom_tags.is_empty() {
                    extend_tags(&mut union, &source.custom_tags)?;
                    let library = data.imported.entry(uid).or_default();
                    library.comics.push(ClassifiedComic {
                        comic: ComicLabel {
                            id,
                            title: book.title.clone(),
                            author: book.author.clone(),
                        },
                        tags: source.custom_tags,
                    });
                }
            }
            let keys = |tags: &[String]| {
                tags.iter()
                    .map(|t| t.trim().to_lowercase())
                    .collect::<BTreeSet<_>>()
            };
            ensure!(
                keys(&union) == keys(&book.custom_tags),
                "自定义标签与账号分类记录不一致，请检查档案"
            );
        }
        Ok(data)
    }
}

/// 只在呈现和导出时叠加本机各账号的实时分类，避免把已经删除的本机标签长期留在总览缓存。
#[cfg(desktop)]
pub(super) fn with_local_tags(profile: &AccountProfile, file: &mut Archive) -> eyre::Result<()> {
    overlay_profiles(file, profile.classification_profiles()?)
}
#[cfg(desktop)]
fn overlay_profiles(
    file: &mut Archive,
    profiles: Vec<(String, String, std::path::PathBuf)>,
) -> eyre::Result<()> {
    for (uid, username, directory) in profiles {
        // A reset must not repopulate the overview from independent account libraries.
        if !file.epoch.is_empty() && !file.accounts.contains_key(&uid) {
            continue;
        }
        let mut library = read_account_library(&directory, &uid)
            .wrap_err_with(|| format!("读取「{username}」的自定义标签失败"))?;
        if !file.epoch.is_empty() && file.accounts.get(&uid).is_some_and(|a| a.synced_at == 0) {
            library.comics.retain(|item| {
                file.comics
                    .get(&item.comic.id)
                    .is_some_and(|book| book.sources.contains_key(&uid))
            });
            library.tags.clear();
        }
        if library.tags.is_empty() && library.comics.is_empty() {
            continue;
        }
        file.accounts.entry(uid.clone()).or_default().username = username;
        file.add_library(&uid, library)?;
    }
    Ok(())
}

#[cfg(all(test,desktop))]
mod reset_tests {
    use super::*;
    #[test]
    fn standalone_labels_survive_reset_without_repopulating_the_empty_archive() {
        let d = tempfile::tempdir().unwrap();
        let profiles = vec![("1".to_string(), "mock".into(), d.path().to_owned())];
        for id in [11, 22] {
            crate::local_classification::merge_for_profile(
                d.path(),
                "1",
                ComicLabel {
                    id,
                    title: format!("book {id}"),
                    author: String::new(),
                },
                &["tag".into()],
            )
            .unwrap();
        }
        let mut old = Archive::from_overview(Overview::default()).unwrap();
        overlay_profiles(&mut old, profiles.clone()).unwrap();
        assert!(old.contains(11) && old.contains(22));
        let mut data = Overview {
            epoch: "after-reset".into(),
            ..Default::default()
        };
        let mut empty = Archive::from_overview(data).unwrap();
        overlay_profiles(&mut empty, profiles.clone()).unwrap();
        assert!(empty.comics.is_empty() && empty.accounts.is_empty());
        data = empty.into_overview().unwrap();
        let book = crate::responses::GetComicRespData {
            id: 11,
            ..Default::default()
        };
        super::super::changes::apply(&mut data, "1", "mock", 11, Some(&book));
        let mut updated = Archive::from_overview(data).unwrap();
        overlay_profiles(&mut updated, profiles.clone()).unwrap();
        assert!(updated.contains(11) && !updated.contains(22));
        updated.accounts.get_mut("1").unwrap().synced_at = 100;
        overlay_profiles(&mut updated, profiles).unwrap();
        assert!(updated.contains(22));
        assert_eq!(read_account_library(d.path(), "1").unwrap().comics.len(), 2);
    }
}
