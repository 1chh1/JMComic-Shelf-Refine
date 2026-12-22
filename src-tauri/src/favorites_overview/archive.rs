use super::{AccountProfile, AccountSnapshot, Membership, Overview};
use crate::local_classification::{
    read_account_library, validate_tag, Classification, ClassifiedComic, ComicLabel,
};
use eyre::{ensure, Context};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 每个编号只有一条作品记录。账号只保留收藏位置和标签归属，不复制作品元数据。
#[derive(Serialize, Deserialize)]
pub(crate) struct Archive {
    version: u32,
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
    pub(super) fn from_overview(overview: Overview) -> eyre::Result<Self> {
        let mut file = Self {
            version: 2,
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
        let mut data = Overview::default();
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
pub(super) fn with_local_tags(profile: &AccountProfile, file: &mut Archive) -> eyre::Result<()> {
    for (uid, username, directory) in profile.classification_profiles()? {
        let library = read_account_library(&directory, &uid)
            .wrap_err_with(|| format!("读取「{username}」的自定义标签失败"))?;
        if library.tags.is_empty() && library.comics.is_empty() {
            continue;
        }
        file.accounts.entry(uid.clone()).or_default().username = username;
        file.add_library(&uid, library)?;
    }
    Ok(())
}
