use super::*;
use crate::jm_client::author;
use serde_json::Value;
static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Query {
    Page { page: u32 },
    Detail { id: i64 },
}

async fn check(app: &AppHandle, uid: &str, name: &str, followed_at: u64) -> Result<(), String> {
    with_account(app, uid, |root| {
        let list = load(
            &root.join("author-following").join(format!("{uid}.json")),
            uid,
        )?;
        ensure!(
            list.authors
                .iter()
                .any(|e| e.name == name && e.followed_at == followed_at),
            "关注关系已改变，请刷新"
        );
        Ok(())
    })
    .await
}

#[tauri::command]
pub(crate) async fn author_works(
    app: AppHandle,
    uid: String,
    name: String,
    followed_at: u64,
    request: Query,
) -> Result<Value, String> {
    let _slot = SLOTS.acquire().await.map_err(|_| "查询已停止")?;
    check(&app, &uid, &name, followed_at).await?;
    // Do not retain the account lock across the network request, or forward raw HTTP errors.
    let result = match request {
        Query::Page { page } if page > 0 => author::search(&app, &name, page)
            .await
            .map(|p| serde_json::json!(p)),
        Query::Detail { id } => author::authors(&app, id)
            .await
            .map(|v| serde_json::json!(v)),
        _ => return Err("无效页码".into()),
    }
    .map_err(|_| "作者作品查询失败，请稍后重试")?;
    check(&app, &uid, &name, followed_at).await?;
    Ok(result)
}
