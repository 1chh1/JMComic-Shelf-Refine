//! Isolated OpenAI-compatible transport. No application session, cookies or write tools.
pub(crate) mod index;
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{sync::Mutex, time::Duration};
use tauri::{Manager, WebviewWindow};
use tokio::sync::oneshot;

#[cfg(windows)]
mod vault;
#[cfg(target_os = "android")]
#[path = "android_vault.rs"]
mod vault;
#[cfg(target_os = "android")]
pub(crate) use vault::reset as reset_models;
#[cfg(not(any(windows, target_os = "android")))]
mod vault {
    pub(super) fn read(_: &str) -> Result<Option<String>, String> {
        Err("vault".into())
    }
    pub(super) fn set(_: &str, _: &str) -> Result<(), String> {
        Err("vault".into())
    }
}

fn normalize(base: &str) -> Result<String, String> {
    let url = Url::parse(base.trim()).map_err(|_| "address")?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.as_str().len() > 512
    {
        return Err("address".into());
    }
    let base = url.as_str().trim_end_matches('/');
    Ok(base
        .strip_suffix("/chat/completions")
        .unwrap_or(base)
        .to_owned())
}

fn target(window: &WebviewWindow, base: &str) -> Result<String, String> {
    if window.label() != "main" {
        return Err("window".into());
    }
    // Credential names are case insensitive, URL paths may be case sensitive.
    let encoded: String = base.bytes().map(|b| format!("{b:02x}")).collect();
    Ok(format!(
        "ShelfRefine/AI/{}/{}",
        window.app_handle().config().identifier,
        encoded
    ))
}

#[tauri::command]
pub(crate) fn ai_key(
    window: WebviewWindow,
    base: String,
    key: Option<String>,
    embedding: Option<bool>,
) -> Result<bool, String> {
    let mut name = target(&window, &normalize(&base)?)?;
    if embedding == Some(true) {
        name.push_str("/embedding");
    }
    if let Some(key) = key {
        if key.len() > 2048 || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("key".into());
        }
        vault::set(&name, &key)?;
        return Ok(!key.is_empty());
    }
    Ok(vault::read(&name)?.is_some())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Request {
    id: String,
    base: String,
    model: String,
    timeout: u64,
    max_tokens: u32,
    kind: String,
    system: String,
    input: String,
    dimensions: Option<usize>,
}

static RUNNING: Mutex<Option<(String, oneshot::Sender<()>)>> = Mutex::new(None);

static EMBEDDING: Mutex<Option<(String, oneshot::Sender<()>)>> = Mutex::new(None);

#[tauri::command]
pub(crate) fn ai_cancel(window: WebviewWindow, id: String) {
    if window.label() != "main" {
        return;
    }
    for lane in [&RUNNING, &EMBEDDING] {
        if let Ok(mut guard) = lane.lock() {
            if guard.as_ref().is_some_and(|(key, _)| key == &id) {
                if let Some((_, tx)) = guard.take() {
                    let _ = tx.send(());
                }
            }
        }
    }
}

#[tauri::command]
pub(crate) async fn ai_request(window: WebviewWindow, request: Request) -> Result<Value, String> {
    let base = normalize(&request.base)?;
    let mut name = target(&window, &base)?;
    let lane = if request.kind == "embedding" {
        name.push_str("/embedding");
        &EMBEDDING
    } else {
        &RUNNING
    };
    let key = vault::read(&name)?.ok_or("noKey")?;
    let (tx, rx) = oneshot::channel();
    {
        let mut guard = lane.lock().map_err(|_| "busy")?;
        if guard.is_some() {
            return Err("busy".into());
        }
        *guard = Some((request.id.clone(), tx));
    }
    let result = tokio::select! {
        _ = rx => Err("cancelled".into()),
        value = send(&base, &key, &request) => value,
    };
    if let Ok(mut guard) = lane.lock() {
        if guard.as_ref().is_some_and(|(id, _)| id == &request.id) {
            *guard = None;
        }
    }
    result
}

fn chat_body(r: &Request) -> Value {
    json!({
        "model": r.model, "stream":false, "max_tokens": r.max_tokens.clamp(128,8192),
        "messages":[{"role":"system","content":r.system},{"role":"user","content":r.input}]
    })
}

async fn send(base: &str, key: &str, r: &Request) -> Result<Value, String> {
    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(r.timeout.clamp(10, 180)))
        .build()
        .map_err(|_| "network")?;
    let req = match r.kind.as_str() {
        "embedding"
            if !r.model.trim().is_empty() && r.model.len() <= 200 && r.input.len() <= 196608 =>
        {
            let inputs: Vec<String> = serde_json::from_str(&r.input).map_err(|_| "params")?;
            if !(1..=10).contains(&inputs.len())
                || inputs
                    .iter()
                    .any(|s| s.trim().is_empty() || s.len() > 16000)
            {
                return Err("params".into());
            }
            let mut body = json!({"model":r.model, "input":inputs, "encoding_format":"float"});
            if let Some(d) = r.dimensions {
                if !(64..=4096).contains(&d) {
                    return Err("params".into());
                }
                body["dimensions"] = json!(d);
            }
            client.post(format!("{base}/embeddings")).json(&body)
        }
        "models" => client.get(format!("{base}/models")),
        "chat"
            if !r.model.trim().is_empty()
                && r.model.len() <= 256
                && r.system.len() <= 8192
                && r.input.len() <= 196608 =>
        {
            client
                .post(format!("{base}/chat/completions"))
                .json(&chat_body(r))
        }
        _ => return Err("params".into()),
    };
    let mut response = req
        .bearer_auth(key)
        .send()
        .await
        .map_err(|e| if e.is_timeout() { "timeout" } else { "network" })?;
    if !response.status().is_success() {
        return Err(format!("http{}", response.status().as_u16()));
    }
    let mut body = vec![];
    while let Some(chunk) =
        response
            .chunk()
            .await
            .map_err(|e| if e.is_timeout() { "timeout" } else { "network" })?
    {
        if body.len() + chunk.len() > 2_097_152 {
            return Err("large".into());
        }
        body.extend_from_slice(&chunk);
    }
    let data: Value = serde_json::from_slice(&body).map_err(|_| "format")?;
    if r.kind == "embedding" {
        let inputs: Vec<String> = serde_json::from_str(&r.input).map_err(|_| "params")?;
        let items = data["data"].as_array().ok_or("format")?;
        if items.len() != inputs.len() {
            return Err("format".into());
        }
        let mut vectors = vec![Value::Null; inputs.len()];
        for item in items {
            let i = item["index"].as_u64().ok_or("format")? as usize;
            let slot = vectors.get_mut(i).ok_or("format")?;
            let values = item["embedding"].as_array().ok_or("format")?;
            if !slot.is_null()
                || !(64..=4096).contains(&values.len())
                || values.iter().any(|v| !v.is_number())
            {
                return Err("format".into());
            }
            *slot = item["embedding"].clone();
        }
        return Ok(
            json!({"vectors":vectors, "tokens":data.pointer("/usage/total_tokens").and_then(Value::as_u64)}),
        );
    }
    if r.kind == "models" {
        let list = data["data"].as_array().ok_or("format")?;
        let ids: Vec<_> = list
            .iter()
            .filter_map(|v| v["id"].as_str())
            .filter(|s| !s.is_empty() && s.len() <= 256)
            .take(1000)
            .collect();
        if ids.is_empty() {
            return Err("format".into());
        }
        return Ok(json!({"models":ids}));
    }
    completion(&data, cfg!(target_os = "android"))
}

fn completion(data: &Value, mobile: bool) -> Result<Value, String> {
    let content = data.pointer("/choices/0/message/content").ok_or("format")?;
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) if mobile => parts
            .iter()
            .filter(|p| matches!(p["type"].as_str(), Some("text" | "output_text") | None))
            .filter_map(|p| p["text"].as_str())
            .collect(),
        Value::Object(_) if mobile => content.to_string(),
        _ => return Err("format".into()),
    };
    if text.trim().is_empty() {
        return Err("format".into());
    }
    Ok(json!({"text":text,"tokens":data.pointer("/usage/total_tokens").and_then(Value::as_u64)}))
}

#[cfg(test)]
mod tests {
    #[test]
    fn compatible_chat_json() {
        use super::{chat_body, completion, Request};
        use serde_json::json;
        let request: Request = serde_json::from_value(json!({
            "id":"offline", "kind":"chat", "model":"other", "base":"https://example.org/v1",
            "timeout":60, "maxTokens":512, "system":"JSON", "input":"query"
        }))
        .unwrap();
        let body = chat_body(&request);
        assert_eq!(body["stream"], false);
        assert_eq!(body["model"], "other");
        assert_eq!(body["max_tokens"], 512);
        assert!(body.get("response_format").is_none() && body.get("thinking").is_none());
        let reply = |content| json!({"choices":[{"message":{"content":content,"reasoning_content":"ignored"}}]});
        let plain = reply(json!("<think>ignore</think>{}"));
        assert_eq!(completion(&plain, false), completion(&plain, true));
        let blocks = reply(
            json!([{"type":"reasoning","text":"ignore"},{"type":"text","text":"{"},{"text":"}"}]),
        );
        assert_eq!(completion(&blocks, true).unwrap()["text"], "{}");
        assert!(completion(&blocks, false).is_err());
        assert_eq!(
            completion(&reply(json!({"terms":[]})), true).unwrap()["text"],
            r#"{"terms":[]}"#
        );
        assert!(completion(&reply(json!("  ")), true).is_err());
    }

    #[test]
    fn endpoint_binding() {
        assert_eq!(
            super::normalize("https://EXAMPLE.org/api/v3/chat/completions/").unwrap(),
            "https://example.org/api/v3"
        );
        for s in [
            "http://example.org",
            "https://u@example.org",
            "https://example.org?key=x",
            "https://example.org/#frag",
        ] {
            assert!(super::normalize(s).is_err());
        }
    }
}
