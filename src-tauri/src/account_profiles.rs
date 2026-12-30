use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use eyre::{eyre, Context};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

use crate::local_classification;
use crate::responses::GetUserProfileRespData;

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Profile {
    id: Uuid,
    account: Option<Account>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
struct Account {
    uid: u64,
    username: String,
}

#[derive(Deserialize, Serialize)]
struct Registry {
    startup: Uuid,
    profiles: Vec<Profile>,
}

impl Registry {
    fn profile(&self, id: Uuid) -> eyre::Result<&Profile> {
        self.profiles
            .iter()
            .find(|profile| profile.id == id)
            .ok_or_else(|| eyre!("找不到这个账号窗口"))
    }

    fn add(&mut self) -> Uuid {
        if let Some(profile) = self
            .profiles
            .iter()
            .find(|profile| profile.account.is_none())
        {
            return profile.id;
        }
        let id = Uuid::new_v4();
        self.profiles.push(Profile { id, account: None });
        id
    }

    fn bind(&mut self, id: Uuid, account: Account) -> eyre::Result<bool> {
        let current = self.profile(id)?;
        if let Some(existing) = &current.account {
            if existing.uid != account.uid {
                return Err(eyre!(
                    "这个窗口属于 {}。请从右上角的账号管理打开其他账号。",
                    existing.username
                ));
            }
            if *existing == account {
                return Ok(false);
            }
        }
        if self.profiles.iter().any(|profile| {
            profile.id != id
                && profile
                    .account
                    .as_ref()
                    .is_some_and(|existing| existing.uid == account.uid)
        }) {
            return Err(eyre!("这个账号已经添加。请从右上角的账号管理打开它。"));
        }
        if let Some(profile) = self.profiles.iter_mut().find(|profile| profile.id == id) {
            profile.account = Some(account);
        }
        Ok(true)
    }
}

struct RegistryDirectory(PathBuf);

fn open_lock(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

impl RegistryDirectory {
    fn read(&self) -> eyre::Result<Registry> {
        let file = File::open(self.0.join("profiles.json"))?;
        Ok(serde_json::from_reader(file).wrap_err("账号列表无法读取")?)
    }

    fn update<T>(
        &self,
        change: impl FnOnce(&mut Registry) -> eyre::Result<(T, bool)>,
    ) -> eyre::Result<T> {
        fs::create_dir_all(&self.0)?;
        let lock = open_lock(&self.0.join("profiles.lock"))?;
        lock.lock()?;
        let (mut registry, created) = match self.read() {
            Ok(registry) => (registry, false),
            Err(error)
                if error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == ErrorKind::NotFound) =>
            {
                let mut registry = Registry {
                    startup: Uuid::nil(),
                    profiles: Vec::new(),
                };
                registry.startup = registry.add();
                (registry, true)
            }
            Err(error) => return Err(error),
        };
        let (result, changed) = change(&mut registry)?;
        if created || changed {
            let mut staged = tempfile::NamedTempFile::new_in(&self.0)?;
            serde_json::to_writer_pretty(staged.as_file_mut(), &registry)?;
            staged.as_file().sync_all()?;
            staged.persist(self.0.join("profiles.json"))?;
        }
        Ok(result)
    }

    fn window_lock(&self, id: Uuid) -> eyre::Result<Option<File>> {
        let file = open_lock(&self.0.join(format!("{id}.lock")))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    }

    fn focus_request(&self, id: Uuid) -> PathBuf {
        self.0.join(format!("{id}.focus"))
    }

    fn request_focus(&self, id: Uuid) -> std::io::Result<()> {
        #[cfg(windows)]
        if let Ok(pid) = fs::read_to_string(self.0.join(format!("{id}.pid"))) {
            if let Ok(pid) = pid.parse::<u32>() {
                #[link(name = "user32")]
                unsafe extern "system" {
                    fn AllowSetForegroundWindow(process_id: u32) -> i32;
                }
                // 点击账号按钮的前台进程允许目标窗口把自己切换到前台。
                unsafe { AllowSetForegroundWindow(pid) };
            }
        }
        File::create(self.focus_request(id))?;
        Ok(())
    }
}

pub(crate) struct AccountProfile {
    directory: RegistryDirectory,
    legacy_data: PathBuf,
    id: Uuid,
    explicit_launch: bool,
    _window_lock: File,
}

impl AccountProfile {
    pub(crate) fn shared_data_dir(&self) -> &Path {
        &self.directory.0
    }

    pub(crate) fn classification_profiles(&self) -> eyre::Result<Vec<(String, String, PathBuf)>> {
        let registry = self.directory.read()?;
        // 与 start 设置的每个窗口的 Tauri identifier 一致。
        Ok(registry.profiles.into_iter().filter_map(|profile| {
            let account = profile.account?;
            let mut path = self.directory.0.as_os_str().to_owned();
            path.push(format!(".p{}", profile.id.simple()));
            Some((account.uid.to_string(), account.username, PathBuf::from(path)))
        }).collect())
    }

    pub(crate) fn start(context: &mut tauri::Context<tauri::Wry>) -> eyre::Result<Option<Self>> {
        let data = dirs::data_dir().ok_or_else(|| eyre!("无法定位账号数据目录"))?;
        let legacy_identifier = &context.config().identifier;
        let legacy_data = data.join(legacy_identifier);
        let namespace = format!("{legacy_identifier}.account-manager");
        let directory = RegistryDirectory(data.join(&namespace));
        let mut args = std::env::args_os().skip(1);
        let requested = match args.next().as_deref() {
            Some(arg) if arg == "--profile" => Some(
                args.next()
                    .and_then(|id| id.into_string().ok())
                    .and_then(|id| Uuid::parse_str(&id).ok())
                    .ok_or_else(|| eyre!("账号窗口参数无效"))?,
            ),
            _ => None,
        };
        let id = directory.update(|registry| {
            let id = requested.unwrap_or(registry.startup);
            registry.profile(id)?;
            Ok((id, false))
        })?;
        let Some(window_lock) = directory.window_lock(id)? else {
            directory.request_focus(id)?;
            return Ok(None);
        };
        #[cfg(windows)]
        fs::write(
            directory.0.join(format!("{id}.pid")),
            std::process::id().to_string(),
        )?;
        // Tauri 用此标识定位配置、任务、缓存和 WebView2 的数据目录。
        context.config_mut().identifier = format!("{namespace}.p{}", id.simple());
        Ok(Some(Self {
            directory,
            legacy_data,
            id,
            explicit_launch: requested.is_some(),
            _window_lock: window_lock,
        }))
    }

    pub(crate) fn start_focus_listener(&self, window: tauri::WebviewWindow) {
        let signal = window
            .app_handle()
            .path()
            .app_data_dir()
            .ok()
            .map(|p| p.join("overview-refresh.flag"));
        let overview = self.shared_data_dir().join(crate::favorites_overview::bookmarks::ARCHIVE);
        let request = self.directory.focus_request(self.id);
        tauri::async_runtime::spawn(async move {
            // Other account windows may update the shared archive without touching this profile.
            let modified = || fs::metadata(&overview).and_then(|m| m.modified()).ok();
            let mut previous = modified();
            let mut interval = tokio::time::interval(Duration::from_millis(250));
            loop {
                interval.tick().await;
                let latest = modified();
                if latest != previous {
                    previous = latest;
                    let _ = window.emit("bookmark-sources-changed", ());
                }
                if let Some(path) = &signal {
                    if path.is_file() && fs::remove_file(path).is_ok() {
                        let _ = window.emit("overview-profile-updated", ());
                    }
                }
                if !request.is_file() {
                    continue;
                }
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
                let _ = fs::remove_file(&request);
            }
        });
    }
}

pub(crate) fn window_title(app: &AppHandle, suffix: &str) -> String {
    let username = app.try_state::<AccountProfile>().and_then(|state| {
        let registry = state.directory.read().ok()?;
        Some(
            registry
                .profile(state.id)
                .ok()?
                .account
                .as_ref()?
                .username
                .clone(),
        )
    });
    let account = username.unwrap_or_else(|| "未登录账号".to_owned());
    format!("禁漫书架 Refine · {account}{suffix}")
}

pub(crate) fn verify_account(
    app: &AppHandle,
    profile: &GetUserProfileRespData,
) -> eyre::Result<()> {
    let state = app.state::<AccountProfile>();
    let uid = profile
        .uid
        .parse::<u64>()
        .ok()
        .filter(|uid| *uid > 0 && profile.uid.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or_else(|| eyre!("无法识别当前账号，请重新登录"))?;
    let username = profile.username.clone();
    let changed = state.directory.update(|registry| {
        let first_login = registry.profile(state.id)?.account.is_none();
        let changed = registry.bind(state.id, Account { uid, username })?;
        if first_login {
            if let Err(error) = local_classification::import_account_library(
                &state.legacy_data,
                &app.path().app_data_dir()?,
                &profile.uid,
            ) {
                tracing::warn!(message = %error, "导入旧版账号标签失败");
            }
        }
        Ok((changed, changed))
    })?;
    if changed {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.set_title(&window_title(app, ""));
        }
        if let Some(window) = app.get_webview_window(crate::reader_window::READER_WINDOW_LABEL) {
            let _ = window.set_title(&window_title(app, " · 阅读"));
        }
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProfileList {
    current_id: Uuid,
    suggested_login: bool,
    profiles: Vec<ProfileView>,
}

#[derive(Serialize)]
struct ProfileView {
    id: Uuid,
    count: Option<u64>,
    username: String,
    running: bool,
}

#[tauri::command]
pub(crate) fn get_account_profiles(
    state: State<'_, AccountProfile>,
) -> Result<ProfileList, String> {
    let load = || -> eyre::Result<ProfileList> {
        let registry = state.directory.read()?;
        let suggested_login =
            state.explicit_launch && registry.profile(state.id)?.account.is_none();
        // Advisory only. Missing or damaged counts must never prevent switching profiles.
        let counts = crate::favorites_overview::cross::counts(state.shared_data_dir())
            .unwrap_or_default();
        let profiles = registry
            .profiles
            .iter()
            .filter_map(|profile| {
                let account = profile.account.as_ref()?;
                Some(
                    state
                        .directory
                        .window_lock(profile.id)
                        .map(|lock| ProfileView {
                            id: profile.id,
                            count: counts.get(&account.uid.to_string()).copied(),
                            username: account.username.clone(),
                            running: lock.is_none(),
                        }),
                )
            })
            .collect::<eyre::Result<Vec<_>>>()?;
        Ok(ProfileList {
            current_id: state.id,
            suggested_login,
            profiles,
        })
    };
    load().map_err(|error| error.to_string())
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum ProfileAction {
    Add,
    Open { id: Uuid },
    Switch { id: Uuid },
}

#[tauri::command]
pub(crate) async fn open_account_profile(
    app: AppHandle,
    action: ProfileAction,
) -> Result<bool, String> {
    let run = async {
        let state = app.state::<AccountProfile>();
        let switching = matches!(action, ProfileAction::Switch { .. });
        let id = match action {
            ProfileAction::Add => state.directory.update(|registry| {
                let old_len = registry.profiles.len();
                let id = registry.add();
                Ok((id, old_len != registry.profiles.len()))
            })?,
            ProfileAction::Open { id } | ProfileAction::Switch { id } => {
                if state.directory.read()?.profile(id)?.account.is_none() {
                    return Err(eyre!("请先在这个窗口登录账号"));
                }
                id
            }
        };
        if id == state.id {
            return Ok(matches!(action, ProfileAction::Add));
        }

        let request = state.directory.focus_request(id);
        let mut child = if state.directory.window_lock(id)?.is_some() {
            File::create(&request)?;
            Some(
                Command::new(std::env::current_exe()?)
                    .arg("--profile")
                    .arg(id.to_string())
                    .spawn()
                    .wrap_err("无法启动账号窗口")?,
            )
        } else {
            state.directory.request_focus(id)?;
            None
        };
        let deadline = Instant::now() + Duration::from_secs(25);
        while request.try_exists()? {
            if let Some(child) = &mut child {
                if let Some(status) = child.try_wait()? {
                    if !status.success() {
                        return Err(eyre!("账号窗口启动失败"));
                    }
                }
            }
            if Instant::now() >= deadline {
                return Err(eyre!("账号窗口启动超时"));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if switching {
            state.directory.update(|registry| {
                let changed = registry.startup != id;
                registry.startup = id;
                Ok(((), changed))
            })?;
            if let Some(window) = app.get_webview_window("main") {
                window.close()?;
            }
        }
        Ok(false)
    };
    run.await.map_err(|error: eyre::Report| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_reuses_pending_profile_and_keeps_accounts_separate() {
        let temp = tempfile::tempdir().unwrap();
        let directory = RegistryDirectory(temp.path().join("accounts"));
        let first = directory.update(|r| Ok((r.startup, false))).unwrap();
        let alice = Account {
            uid: 10,
            username: "Alice".into(),
        };
        let bob = Account {
            uid: 20,
            username: "Bob".into(),
        };
        let second = directory
            .update(|r| {
                assert_eq!(r.add(), first);
                assert!(r.bind(first, alice.clone())?);
                let second = r.add();
                assert_ne!(first, second);
                assert_eq!(r.add(), second);
                assert!(r.bind(second, alice.clone()).is_err());
                assert!(r.bind(second, bob.clone())?);
                assert!(r.bind(first, bob.clone()).is_err());
                r.startup = second;
                Ok((second, true))
            })
            .unwrap();
        let saved = directory.read().unwrap();
        assert_eq!(saved.startup, second);
        assert_eq!(saved.profile(first).unwrap().account.as_ref(), Some(&alice));
        assert_eq!(saved.profile(second).unwrap().account.as_ref(), Some(&bob));
        assert!(!directory
            .update(|r| Ok((r.bind(second, bob)?, false)))
            .unwrap());
    }

    #[test]
    fn one_window_per_profile_and_independent_focus_signals() {
        let temp = tempfile::tempdir().unwrap();
        let directory = RegistryDirectory(temp.path().to_owned());
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let lock = directory.window_lock(first).unwrap().unwrap();
        assert!(directory.window_lock(first).unwrap().is_none());
        assert!(directory.window_lock(second).unwrap().is_some());
        File::create(directory.focus_request(first)).unwrap();
        assert!(!directory.focus_request(second).exists());
        drop(lock);
        assert!(directory.window_lock(first).unwrap().is_some());
    }
}
