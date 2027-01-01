use serde::Deserialize;
use std::time::Duration;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
    draft: bool,
    prerelease: bool,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
}

#[tauri::command]
pub(crate) async fn android_release(
    window: tauri::WebviewWindow,
) -> Result<(String, Vec<String>), &'static str> {
    if window.label() != "main" {
        return Err("window");
    }
    // No shared client, credentials, cookie jar or response-controlled redirect.
    let mut response = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .user_agent("JMComic-Shelf-Refine-Android")
        .build()
        .map_err(|_| "network")?
        .get("https://api.github.com/repos/1chh1/JMComic-Shelf-Refine/releases/latest")
        .send()
        .await
        .map_err(connection_error)?;
    match response.status().as_u16() {
        200 => (),
        403 | 429 => return Err("rate"),
        404 => return Err("missing"),
        _ => return Err("github"),
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(connection_error)? {
        if body.len() + chunk.len() > 2_000_000 {
            return Err("format");
        }
        body.extend_from_slice(&chunk);
    }
    let release: Release = serde_json::from_slice(&body).map_err(|_| "format")?;
    if release.draft || release.prerelease {
        return Err("missing");
    }
    Ok((
        release.tag_name,
        release
            .assets
            .into_iter()
            .filter(|a| a.state == "uploaded")
            .map(|a| a.name)
            .collect(),
    ))
}

fn connection_error(e: reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "timeout"
    } else {
        "network"
    }
}
