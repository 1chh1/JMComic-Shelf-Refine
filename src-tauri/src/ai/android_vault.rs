use crate::mobile_accounts::vault_access;
use std::{collections::BTreeMap, sync::Mutex};

static LOCK: Mutex<()> = Mutex::new(());
type Keys = BTreeMap<String, String>;

pub(crate) fn reset() -> Result<(), String> {
    let _guard = LOCK.try_lock().map_err(|_| "密钥操作中，请稍后再试")?;
    vault_access(&[], "resetModels").map_err(|_| "AI 密钥重置可能未完成，请重试")?;
    Ok(())
}
fn load() -> Result<Keys, String> {
    let bytes = vault_access(&[], "aiAccess").map_err(|_| "vault")?;
    if bytes.is_empty() {
        return Ok(Keys::new());
    }
    serde_json::from_slice(&bytes).map_err(|_| "vault".into())
}
pub(super) fn read(name: &str) -> Result<Option<String>, String> {
    let _guard = LOCK.lock().map_err(|_| "vault")?;
    Ok(load()?.remove(name))
}
pub(super) fn set(name: &str, value: &str) -> Result<(), String> {
    let _guard = LOCK.lock().map_err(|_| "vault")?;
    let mut keys = load()?;
    if value.is_empty() {
        keys.remove(name);
    } else {
        keys.insert(name.into(), value.into());
    }
    vault_access(&serde_json::to_vec(&keys).map_err(|_| "vault")?, "aiAccess")
        .map_err(|_| "vault")?;
    Ok(())
}
