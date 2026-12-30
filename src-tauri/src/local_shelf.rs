//! Device-local shared collections. No official favorite mutations or account-library writes.
#[cfg(desktop)]
use crate::{account_profiles::AccountProfile, local_classification::FAVORITE_ACCOUNT};
use eyre::{ensure, eyre, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};
#[cfg(desktop)]
use tauri_plugin_dialog::DialogExt;
mod books;
mod gallery;
pub(crate) use gallery::gallery_response;

const MAX_JSON: u64 = 64 * 1024 * 1024;
fn read_limited(input: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "文件过大，已停止读取");
    Ok(bytes)
}
fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    Ok(
        serde_json::from_slice(&read_limited(File::open(path)?, MAX_JSON)?)
            .wrap_err("文件格式不正确，保留原数据")?,
    )
}
fn atomic(path: &Path, write: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let mut staged =
        tempfile::NamedTempFile::new_in(path.parent().ok_or_else(|| eyre!("目录无效"))?)?;
    write(staged.as_file_mut())?;
    staged.as_file().sync_all()?;
    staged.persist(path)?;
    Ok(())
}
fn write_json(path: &Path, data: &impl Serialize) -> Result<()> {
    atomic(path, |file| {
        serde_json::to_writer(&mut *file, data)?;
        ensure!(
            file.metadata()?.len() <= MAX_JSON,
            "文件超过容量限制，保留原数据"
        );
        Ok(())
    })
}
#[cfg(desktop)]
fn root(app: &AppHandle) -> PathBuf {
    app.state::<AccountProfile>()
        .shared_data_dir()
        .join("desktop-library")
}
#[cfg(desktop)]
fn choose(app: &AppHandle, name: &str, ext: &str, save: bool) -> Result<Option<PathBuf>> {
    let dialog = app.dialog().file().add_filter(ext, &[ext]);
    let picked = if save {
        dialog.set_file_name(name).blocking_save_file()
    } else {
        dialog.blocking_pick_file()
    };
    let Some(picked) = picked else {
        return Ok(None);
    };
    let mut path = picked.into_path()?;
    if save && path.extension().is_none() {
        path.set_extension(ext);
        ensure!(!path.try_exists()?, "同名文件已存在，请另选文件名");
    }
    ensure!(
        path.extension()
            .is_some_and(|v| v.eq_ignore_ascii_case(ext)),
        "请选择 .{ext} 文件"
    );
    if save {
        let profile = app.state::<AccountProfile>();
        let parent = path
            .parent()
            .ok_or_else(|| eyre!("目录无效"))?
            .canonicalize()?;
        for dir in [
            profile.shared_data_dir().to_owned(),
            app.path().app_data_dir()?,
        ]
        .into_iter()
        .chain(
            profile
                .classification_profiles()?
                .into_iter()
                .map(|(_, _, d)| d),
        ) {
            if let Ok(internal) = dir.canonicalize() {
                ensure!(!parent.starts_with(&internal), "请保存到应用数据目录之外");
            }
        }
    }
    Ok(Some(path))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Action {
    Books,
    Add {
        book: books::Book,
    },
    Remove {
        ids: Vec<i64>,
    },
    Preview,
    Merge {
        comics: Vec<books::Book>,
    },
    Export {
        source: books::Source,
    },
    Gallery,
    Collect {
        page: gallery::Page,
    },
    SavePage {
        page: gallery::Page,
    },
    CropPage {
        page: gallery::Page,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    SaveImage {
        id: String,
    },
    DeleteImage {
        id: String,
    },
    Crop {
        id: String,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    ExportGallery,
    ImportGallery {
        folder: bool,
    },
}

#[cfg(desktop)]
fn execute(app: &AppHandle, action: Action) -> Result<Value> {
    let dir = root(app);
    fs::create_dir_all(&dir)?;
    match action {
        Action::Books
        | Action::Add { .. }
        | Action::Remove { .. }
        | Action::Preview
        | Action::Merge { .. }
        | Action::Export { .. } => books::execute(app, &dir, action),
        _ => gallery::execute(app, &dir.join("gallery"), action),
    }
}

#[cfg(mobile)]
fn root(app: &AppHandle) -> PathBuf {
    app.path().app_data_dir().expect("app data").join("mobile-library")
}

#[cfg(mobile)]
fn execute(app: &AppHandle, action: Action) -> Result<Value> {
    let dir = root(app);
    fs::create_dir_all(&dir)?;
    match action {
        Action::Books | Action::Add { .. } | Action::Remove { .. } =>
            books::edit(&dir.join("temp-favorites.json"), action),
        Action::Gallery | Action::Collect { .. } | Action::DeleteImage { .. } =>
            gallery::execute(app, &dir.join("gallery"), action),
        _ => Err(eyre!("移动端不支持此操作")),
    }
}

#[tauri::command]
pub(crate) async fn local_shelf(
    app: AppHandle,
    action: Action,
) -> std::result::Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || execute(&app, action))
        .await
        .map_err(|_| "本地操作未完成，请重试".to_owned())?
        .map_err(|e| format!("{e:#}"))
}
