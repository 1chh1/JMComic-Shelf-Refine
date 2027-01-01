//! Read-only guest transport: no account cookies, persistent history, or automatic login.
use super::*;
use eyre::ensure;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

type Pool = (String, ClientWithMiddleware);
static POOL: Mutex<Option<Pool>> = Mutex::new(None);
fn transport(app: &AppHandle) -> eyre::Result<(String, ClientWithMiddleware)> {
    let state = app.get_config();
    let config = state.read();
    let domain = lines::active_api_domain(&config.get_api_domain());
    let key = format!(
        "{:?}:{}:{}",
        config.proxy_mode, config.proxy_host, config.proxy_port
    );
    let mut pool = POOL.lock().map_err(|_| eyre!("网络初始化失败"))?;
    if let Some((old, client)) = pool.as_ref() {
        if *old == key {
            return Ok((domain, client.clone()));
        }
    }
    let client = apply_proxy(reqwest::ClientBuilder::new(), &config)?
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(12))
        .build()?;
    let client = reqwest_middleware::ClientBuilder::new(client).build();
    *pool = Some((key, client.clone()));
    Ok((domain, client))
}

async fn get(app: &AppHandle, path: ApiPath, query: serde_json::Value) -> eyre::Result<String> {
    let (domain, client) = transport(app)?;
    let ts = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut response = client::build_api_request(
        &client,
        &domain,
        &reqwest::Method::GET,
        path,
        Some(&query),
        ts,
    )
    .send()
    .await?
    .error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(bytes.len() + chunk.len() <= 8 * 1024 * 1024, "响应过大");
        bytes.extend_from_slice(&chunk);
    }
    let envelope: JmResp = serde_json::from_slice(&bytes)?;
    ensure!(envelope.code == 200, "查询失败");
    decrypt_data(ts, envelope.data.as_str().ok_or_eyre("无结果")?)
}

// Accept both numbers and decimal strings. Malformed totals must not end a scan.
fn number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    use serde::de::Error;
    let v = serde_json::Value::deserialize(d)?;
    v.as_i64()
        .or_else(|| v.as_str()?.parse().ok())
        .ok_or_else(|| D::Error::custom("编号或数量无效"))
}
const MAX_ID: i64 = 9_007_199_254_740_991;
#[derive(Deserialize, Serialize)]
struct Item {
    #[serde(deserialize_with = "number")]
    id: i64,
    name: String,
    author: String,
    #[serde(rename = "updateAt", alias = "update_at", default)]
    update_at: Option<i64>,
}
#[derive(Deserialize, Serialize)]
pub(crate) struct Page {
    #[serde(deserialize_with = "number")]
    total: i64,
    content: Vec<Item>,
}
#[derive(Deserialize)]
struct Detail {
    #[serde(deserialize_with = "number")]
    id: i64,
    author: Vec<String>,
}
fn parse_page(text: &str) -> eyre::Result<Page> {
    let page: Page = serde_json::from_str(text)?;
    ensure!(
        (0..=MAX_ID).contains(&page.total)
            && page.content.len() <= 80
            && page.content.iter().all(|x| (1..=MAX_ID).contains(&x.id)
                && !x.name.trim().is_empty()
                && x.name.len() <= 4096
                && x.author.len() <= 4096),
        "作品数据异常"
    );
    Ok(page)
}
fn parse_detail(text: &str, id: i64) -> eyre::Result<Vec<String>> {
    let detail: Detail = serde_json::from_str(text)?;
    ensure!(
        detail.id == id
            && !detail.author.is_empty()
            && detail.author.len() <= 256
            && detail.author.iter().all(|s| s.len() <= 4096),
        "作品身份异常"
    );
    Ok(detail.author)
}
fn query(name: &str, page: u32) -> serde_json::Value {
    json!({"main_tag":2,"search_query":name,"page":page,"o":SearchSort::Latest.as_str(),"y":0,"m":0})
}
pub(crate) async fn search(app: &AppHandle, name: &str, page: u32) -> eyre::Result<Page> {
    parse_page(&get(app, ApiPath::Search, query(name, page)).await?)
}
pub(crate) async fn authors(app: &AppHandle, id: i64) -> eyre::Result<Vec<String>> {
    ensure!((1..=MAX_ID).contains(&id), "无效作品");
    parse_detail(&get(app, ApiPath::GetComic, json!({"id":id})).await?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_search_and_public_fields_only() {
        assert_eq!(
            query("甲", 2),
            json!({"main_tag":2,"search_query":"甲","page":2,"o":"mr","y":0,"m":0})
        );
        let page=parse_page(r#"{"total":"1","content":[{"id":"123","name":"作","author":"甲","is_favorite":true,"liked":true,"update_at":33}]}"#).unwrap();
        assert_eq!(
            serde_json::to_value(page).unwrap(),
            json!({"total":1,"content":[{"id":123,"name":"作","author":"甲","updateAt":33}]})
        );
    }
    #[test]
    fn invalid_page_and_wrong_detail_are_rejected() {
        for data in [
            r#"{"total":"?","content":[]}"#,
            r#"{"total":-1,"content":[]}"#,
            r#"{"total":1,"content":[{"id":"0","name":"作","author":"甲"}]}"#,
            r#"{"redirect_aid":10}"#,
        ] {
            assert!(parse_page(data).is_err())
        }
        let sample = r#"{"id":"101","author":["甲","乙"]}"#;
        assert!(parse_detail(sample, 100).is_err());
        assert_eq!(parse_detail(sample, 101).unwrap(), ["甲", "乙"]);
    }
}
