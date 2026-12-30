use super::*;
#[cfg(test)]
mod tests;
#[cfg(desktop)]
use crate::favorites_index::FavoritesFolderIndex;
use std::collections::{HashMap, HashSet};

// Compatible with upstream favorites-backup-{uid}.json and temp-favorites-backup.json.
// Neither envelope proves membership in an account. Always merge into the shared list.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub(crate) struct Book {
    id: i64,
    name: String,
    author: String,
}
#[derive(Deserialize, Serialize)]
struct Library {
    version: u32,
    comics: Vec<Book>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Source {
    Temp,
    Favorites,
    Tags,
    Group,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    comic_ids: Vec<i64>,
    #[serde(default)]
    meta: HashMap<String, Meta>,
}
#[derive(Deserialize)]
struct Meta {
    name: String,
    #[serde(default)]
    author: String,
}

fn validate(book: &Book) -> Result<()> {
    ensure!(
        book.id > 0
            && book.id <= 9_007_199_254_740_991
            && book.name.len() <= 16384
            && book.author.len() <= 16384,
        "漫画编号或名称异常，未修改任何记录"
    );
    Ok(())
}
fn read_library(path: &Path) -> Result<Library> {
    if !path.try_exists()? {
        return Ok(Library {
            version: 1,
            comics: vec![],
        });
    }
    let library: Library = read_json(path)?;
    ensure!(library.version == 1, "本地临时收藏版本不支持");
    let mut seen = HashSet::new();
    for book in &library.comics {
        validate(book)?;
        ensure!(seen.insert(book.id), "本地临时收藏存在重复编号");
    }
    Ok(library)
}
fn parse_backup(raw: Value) -> Result<(Vec<Book>, bool)> {
    ensure!(
        raw["version"] == 1 && raw.get("accounts").is_none(),
        "请使用原版收藏、分组或临时收藏备份。扩展版档案请从收藏总览导入"
    );
    if raw.get("comics").is_some() && raw.get("groups").is_none() {
        let library: Library = serde_json::from_value(raw).wrap_err("原版收藏备份格式无效")?;
        return Ok((library.comics, false));
    }
    ensure!(raw.get("comics").is_none(), "无法区分备份类型");
    let groups: Vec<Group> =
        serde_json::from_value(raw["groups"].clone()).wrap_err("无法识别分组备份")?;
    let mut books = Vec::new();
    for group in groups {
        for id in group.comic_ids {
            let meta = group.meta.get(&id.to_string());
            books.push(Book {
                id,
                name: meta
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| format!("JM{id}")),
                author: meta.map(|m| m.author.clone()).unwrap_or_default(),
            });
        }
    }
    Ok((books, true))
}
fn additions(current: &[Book], incoming: Vec<Book>) -> Result<Vec<Book>> {
    let mut seen: HashSet<_> = current.iter().map(|book| book.id).collect();
    let mut added = Vec::new();
    for book in incoming {
        validate(&book)?;
        if seen.insert(book.id) {
            added.push(book)
        }
    }
    Ok(added)
}
pub(super) fn edit(path: &Path, action: Action) -> Result<Value> {
    // Main and reader windows can issue local commands in the same process.
    static WRITING: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    let _guard = WRITING.lock();
    let mut library = read_library(path)?;
    let books = &mut library.comics;
    let count = match action {
        Action::Books => return Ok(json!(books)),
        Action::Add { mut book } => {
            validate(&book)?;
            if let Some(pos) = books.iter().position(|row| row.id == book.id) {
                let previous = books.remove(pos);
                if book.author.trim().is_empty() {
                    book.author = previous.author;
                }
                if book.name.trim().is_empty() {
                    book.name = previous.name;
                }
            }
            books.insert(0, book);
            1
        }
        Action::Remove { ids } => {
            let selected: HashSet<_> = ids.into_iter().collect();
            let before = books.len();
            books.retain(|row| !selected.contains(&row.id));
            before - books.len()
        }
        Action::Merge { comics } => {
            let new = additions(books, comics)?;
            let n = new.len();
            books.extend(new);
            n
        }
        _ => return Err(eyre!("未知的临时收藏操作")),
    };
    if count > 0 {
        write_json(path, &library)?;
    }
    Ok(json!(count))
}
fn group_backup(library: Library) -> Value {
    let mut meta = serde_json::Map::new();
    let mut ids = Vec::new();
    for book in library.comics {
        ids.push(book.id);
        meta.insert(
            book.id.to_string(),
            json!({"name":book.name,"author":book.author}),
        );
    }
    json!({"version":1,"groups":[{"id":uuid::Uuid::new_v4().to_string(),"name":"临时收藏",
        "createdAt":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64,
        "comicIds":ids,"meta":meta}]})
}
#[cfg(desktop)]
pub(super) fn execute(app: &AppHandle, dir: &Path, action: Action) -> Result<Value> {
    let file = dir.join("temp-favorites.json");
    match action {
        Action::Preview => {
            let Some(input) = choose(app, "", "json", false)? else {
                return Ok(Value::Null);
            };
            let (comics, groups) = parse_backup(read_json(&input)?)?;
            let total = comics.len();
            let new = additions(&read_library(&file)?.comics, comics)?;
            Ok(json!({"total":total,"groups":groups,"comics":new}))
        }
        Action::Export { source } => {
            let (name, body) = match source {
                Source::Temp => (
                    "temp-favorites-backup.json".to_string(),
                    json!(read_library(&file)?),
                ),
                Source::Group => (
                    "favorite-groups-backup.json".to_string(),
                    group_backup(read_library(&file)?),
                ),
                Source::Favorites => {
                    let uid = FAVORITE_ACCOUNT.blocking_lock().uid()?.to_owned();
                    ensure!(
                        !uid.is_empty() && uid.bytes().all(|b| b.is_ascii_digit()),
                        "无法确认当前账号"
                    );
                    let path = crate::favorites_index::index_dir(app)?
                        .join(format!("favorites-index-{uid}.json"));
                    ensure!(path.try_exists()?, "请先在当前账号的全部收藏中建立索引");
                    let mut index: HashMap<String, FavoritesFolderIndex> = read_json(&path)?;
                    let all = index
                        .remove("0")
                        .ok_or_else(|| eyre!("请先为全部收藏建立索引"))?;
                    (
                        format!("favorites-backup-{uid}.json"),
                        json!({"version":1,"comics":all.comics}),
                    )
                }
                Source::Tags => {
                    let path = crate::favorites_index::index_dir(app)?.join("comic-tags.json");
                    ensure!(path.try_exists()?, "当前账号还没有漫画标签索引");
                    let tags: HashMap<i64, Vec<String>> = read_json(&path)?;
                    ("comic-tags.json".to_owned(), json!(tags))
                }
            };
            let Some(dest) = choose(app, &name, "json", true)? else {
                return Ok(Value::Null);
            };
            write_json(&dest, &body)?;
            Ok(json!(true))
        }
        _ => edit(&file, action),
    }
}
