use crate::{
    extensions::AppHandleExt,
    jm_client::JmClient,
    mobile_write::{self, Endpoint},
    responses::{GetComicRespData as Book, GetUserProfileRespData as Profile},
    session::Restored,
};
use eyre::{ensure, eyre, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use tauri::{AppHandle, Emitter, Manager};

pub(crate) type Active = parking_lot::RwLock<(Option<String>, JmClient)>;
pub(crate) static GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const INVALID: &str = "无法核实登录，请检查网络、线路或重新添加账号";
const STORAGE: &str = "无法读写加密账号库，未覆盖原文件";
const UNCERTAIN: &str = "收藏结果待核实，请稍后再次点此操作核对，不会自动重发";
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Serialize, Deserialize)]
struct Account {
    name: String,
    session: Restored,
    count: Option<u64>,
    used: u64,
}
#[derive(Default, Serialize, Deserialize)]
struct Vault {
    current: Option<String>,
    accounts: BTreeMap<String, Account>,
    pending: BTreeMap<String, BTreeMap<i64, (bool, u64)>>,
}
fn access(bytes: &[u8]) -> Result<Vec<u8>> {
    vault_access(bytes, "access")
}
pub(crate) fn vault_access(bytes: &[u8], method: &str) -> Result<Vec<u8>> {
    use jni::{
        objects::{JByteArray, JClass, JObject, JValue},
        JavaVM,
    };
    let context = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }?;
    let mut env = vm.attach_current_thread()?;
    let ctx = unsafe { JObject::from_raw(context.context().cast()) };
    let result = env.with_local_frame(12, |env| -> jni::errors::Result<Vec<u8>> {
        let loader = env
            .call_method(&ctx, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let name = env.new_string("com.slumber999.jmcomic_shelf.AccountVault")?;
        let class = JClass::from(
            env.call_method(
                &loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?,
        );
        let input = env.byte_array_from_slice(bytes)?;
        let output = env
            .call_static_method(
                class,
                method,
                "(Landroid/content/Context;[B)[B",
                &[JValue::Object(&ctx), JValue::Object(&input)],
            )?
            .l()?;
        env.convert_byte_array(JByteArray::from(output))
    });
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result.map_err(|_| eyre!(STORAGE))
}
impl Vault {
    fn load() -> Result<Self> {
        let bytes = access(&[]).map_err(|_| eyre!(STORAGE))?;
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        serde_json::from_slice(&bytes).map_err(|_| eyre!(STORAGE))
    }
    fn save(&self) -> Result<()> {
        access(&serde_json::to_vec(self)?).map_err(|_| eyre!(STORAGE))?;
        Ok(())
    }
    fn client(&self, app: &AppHandle, uid: &str) -> Result<JmClient> {
        let a = self
            .accounts
            .get(uid)
            .ok_or_else(|| eyre!("未保存此账号"))?;
        ensure!(
            now().saturating_sub(a.used) <= 7 * 86400,
            "会话已过期，请重新添加账号"
        );
        app.get_jm_client()
            .isolated_favorites(a.session.clone())
            .map_err(|_| eyre!(INVALID))
    }
    fn list(&self) -> Value {
        Value::Array(self.accounts.iter().map(|(uid,a)|json!({"uid":uid,"name":a.name,"count":a.count,
            "current":self.current.as_ref()==Some(uid),"expired":now().saturating_sub(a.used)>7*86400})).collect())
    }
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Action {
    ResetSessions,
    ResetModels,
    Restore { uid: Option<String> },
    List,
    Login {
        username: String,
        password: String,
    },
    Switch {
        uid: String,
    },
    Forget {
        uid: String,
    },
    Refresh {
        uid: String,
    },
    Favorite {
        uid: String,
        id: i64,
        desired: bool,
        cross: bool,
        current: Option<String>,
    },
}
struct Pinned {
    client: JmClient,
    domain: String,
}
impl Endpoint for Pinned {
    async fn identity(&self) -> Result<String> {
        Ok(self.client.mobile_profile().await?.uid)
    }
    async fn detail(&self, id: i64) -> Result<Book> {
        self.client.cross_favorite_detail(&self.domain, id).await
    }
    async fn toggle(&self, id: i64) -> Result<bool> {
        self.client.mobile_toggle_once(&self.domain, id).await
    }
}

fn activate(app: &AppHandle, v: &mut Vault, client: JmClient, mut p: Profile) -> Result<Value> {
    ensure!(mobile_write::valid_uid(&p.uid), INVALID);
    let uid = p.uid.clone();
    v.accounts.insert(
        uid.clone(),
        Account {
            name: p.username.clone(),
            session: client.mobile_session()?,
            count: p.album_favorites.try_into().ok(),
            used: now(),
        },
    );
    v.current = Some(uid.clone());
    v.save()?;
    crate::session::clear(app);
    *app.state::<Active>().write() = (Some(uid), client);
    crate::favorites_index::reset_account_uid();
    p.jar.clear();
    p.s.clear();
    Ok(json!(p))
}
async fn favorite(
    app: &AppHandle,
    v: &mut Vault,
    uid: String,
    id: i64,
    want: bool,
    cross: bool,
    current: Option<String>,
) -> Result<Value> {
    ensure!(
        mobile_write::authorized(
            app.state::<Active>().read().0.as_deref(),
            current.as_deref(),
            &uid,
            cross,
            want
        ),
        "当前账号已变化，请重新打开"
    );
    let client = v.client(app, &uid)?;
    let domain = client
        .mobile_session()?
        .sessions
        .into_keys()
        .next()
        .unwrap();
    let api = Pinned { client, domain };
    let pending = v.pending.get(&uid).and_then(|p| p.get(&id)).copied();
    let (book, changed) = if let Some((expected, at)) = pending {
        let book = mobile_write::check(&api, &uid, id)
            .await
            .map_err(|_| eyre!(UNCERTAIN))?;
        if book.is_favorite != expected {
            if now().saturating_sub(at) >= 60 {
                v.pending.entry(uid.clone()).or_default().remove(&id);
                v.save()?;
                return Err(eyre!("核对后仍未达到上次目标，本次未写入，请刷新后再决定"));
            }
            return Err(eyre!(UNCERTAIN));
        }
        (book, true)
    } else {
        let mut sent = false;
        let result = mobile_write::apply(&api, &uid, id, want, || {
            v.pending
                .entry(uid.clone())
                .or_default()
                .insert(id, (want, now()));
            v.save()?;
            sent = true;
            Ok(())
        })
        .await;
        result.map_err(|e| {
            if sent {
                eyre!(UNCERTAIN)
            } else if e.to_string() == STORAGE {
                eyre!(STORAGE)
            } else {
                eyre!("未写入，无法核实账号、漫画或收藏状态，请检查网络或重新登录")
            }
        })?
    };
    let actual = book.is_favorite;
    let a = v.accounts.get_mut(&uid).unwrap();
    a.used = now();
    if pending.is_some() {
        // A manual refresh or re-login may have counted the pending change already.
        a.count = api
            .client
            .mobile_profile()
            .await
            .ok()
            .filter(|p| p.uid == uid)
            .and_then(|p| p.album_favorites.try_into().ok());
    } else if changed {
        a.count = a.count.map(|n| {
            if actual {
                n.saturating_add(1)
            } else {
                n.saturating_sub(1)
            }
        });
    }
    let count = a.count;
    let local_failed =
        crate::favorites_overview::mobile::record(app, &uid, &a.name, id, actual.then_some(&book))
            .is_err();
    if !actual && current.as_ref() == Some(&uid) {
        let _ = crate::favorites_index::remove_comic_for_uid(app, &uid, id).await;
    }
    v.pending.entry(uid.clone()).or_default().remove(&id);
    let cache_failed = v.save().is_err();
    Ok(
        json!({"favorite":actual,"changed":changed,"localFailed":local_failed,"cacheFailed":cache_failed,"count":count,"verifiedOnly":pending.is_some()}),
    )
}
async fn run(app: &AppHandle, action: Action) -> Result<Value> {
    // Recovery must remain reachable when Vault::load itself fails.
    if matches!(action, Action::ResetSessions | Action::ResetModels) {
        let _guard = GATE.try_lock().map_err(|_| eyre!("账号操作中，请稍后再试"))?;
        if matches!(action, Action::ResetModels) {
            crate::ai::reset_models().map_err(|e| eyre!(e))?;
        } else {
            crate::session::reset_legacy(app).map_err(|_| eyre!("旧登录记录清理失败，请重试"))?;
            *app.state::<Active>().write() = (None, JmClient::new(app.clone()));
            crate::favorites_index::reset_account_uid();
            // Even a partial failure must leave the running client signed out.
            if vault_access(&[], "resetSessions").is_err() {
                return Ok(json!({"incomplete":true}));
            }
        }
        return Ok(Value::Null);
    }
    let _guard = GATE.lock().await;
    let mut v = Vault::load()?;
    match action {
        Action::ResetSessions | Action::ResetModels => unreachable!(),
        Action::List => Ok(v.list()),
        Action::Login { username, password } => {
            let client = app
                .get_jm_client()
                .isolated_favorites(Restored::default())
                .map_err(|_| eyre!(INVALID))?;
            // Share one retry budget. Never repeat a successful password login to retry a profile read.
            let mut retry = crate::mobile_auth_retry::Budget::default();
            let progress = |n| { let _ = app.emit("mobile-auth-attempt", n); };
            let login = retry.run(|| client.login(&username, &password), progress,
                "登录失败，请检查账号、密码或账号限制").await?;
            let profile = retry.run(|| client.mobile_profile(), progress, INVALID).await?;
            ensure!(login.uid == profile.uid, INVALID);
            activate(app, &mut v, client, profile)
        }
        Action::Restore { .. } | Action::Switch { .. } => {
            let restore = matches!(action, Action::Restore { .. });
            if let Action::Restore { uid: Some(ref uid) } = action {
                ensure!(v.current.as_ref()==Some(uid), "上次登录账号已变化，请重新打开");
            }
            let (client, expected) = if let Action::Switch { uid } = action {
                (v.client(app, &uid)?, Some(uid))
            } else if let Some(uid) = v.current.clone() {
                (v.client(app, &uid)?, Some(uid))
            } else if v.accounts.is_empty() && app.get_config().read().auto_login {
                let Some(old) = crate::session::load(app) else {
                    return Ok(Value::Null);
                };
                ensure!(
                    old.sessions.len() == 1
                        && old
                            .sessions
                            .keys()
                            .all(|domain| crate::config::api_line_domains()
                                .iter()
                                .any(|(_, d)| *d == domain)),
                    "旧会话线路不唯一，请重新登录"
                );
                let client = app
                    .get_jm_client()
                    .isolated_favorites(old)
                    .map_err(|_| eyre!(INVALID))?;
                client.mobile_session().map_err(|_| eyre!(INVALID))?;
                (client, None)
            } else {
                return Ok(Value::Null);
            };
            let profile = if restore {
                crate::mobile_auth_retry::Budget::default().run(
                    || client.mobile_profile(),
                    |n| { let _ = app.emit("mobile-auth-attempt", n); },
                    INVALID,
                ).await?
            } else {
                client.mobile_profile().await.map_err(|_| eyre!(INVALID))?
            };
            ensure!(expected.is_none_or(|uid| uid == profile.uid), "账号身份不匹配，已停止恢复");
            activate(app, &mut v, client, profile)
        }
        Action::Forget { uid } => {
            ensure!(v.accounts.remove(&uid).is_some(), "账号已移除");
            if v.current.as_ref() == Some(&uid) {
                v.current = None;
            }
            v.save()?;
            if app.state::<Active>().read().0.as_ref() == Some(&uid) {
                *app.state::<Active>().write() = (None, JmClient::new(app.clone()));
                crate::favorites_index::reset_account_uid();
            }
            Ok(v.list())
        }
        Action::Refresh { uid } => {
            let profile = v
                .client(app, &uid)?
                .mobile_profile()
                .await
                .map_err(|_| eyre!(INVALID))?;
            ensure!(profile.uid == uid && profile.album_favorites >= 0, INVALID);
            let a = v.accounts.get_mut(&uid).unwrap();
            a.count = Some(profile.album_favorites as u64);
            a.used = now();
            v.save()?;
            Ok(v.list())
        }
        Action::Favorite {
            uid,
            id,
            desired,
            cross,
            current,
        } => favorite(app, &mut v, uid, id, desired, cross, current).await,
    }
}
#[tauri::command]
pub(crate) async fn mobile_accounts(app: AppHandle, action: Action) -> Result<Value, String> {
    run(&app, action).await.map_err(|e| e.to_string())
}
