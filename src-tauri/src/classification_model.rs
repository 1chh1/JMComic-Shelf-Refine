use eyre::{ensure, eyre};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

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
    pub(crate) fn add_tag(&mut self, name: &str) -> eyre::Result<String> {
        let name = validate_tag(name)?;
        let key = name.to_lowercase();
        if let Some(existing) = self.tags.iter().find(|tag| tag.to_lowercase() == key) {
            return Ok(existing.clone());
        }
        self.tags.push(name.to_owned());
        Ok(name.to_owned())
    }

    pub(crate) fn edit(&mut self, edit: ClassificationEdit) -> eyre::Result<()> {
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

    pub(crate) fn remove_comics(&mut self, ids: &HashSet<i64>) -> bool {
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
