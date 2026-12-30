use crate::errors::{CommandError, CommandResult};
use tauri::AppHandle;

pub const LABEL: &str = "soutubot";
pub fn trusted(label: &str) -> bool {
    matches!(label, "main" | crate::reader_window::READER_WINDOW_LABEL)
}

#[tauri::command(async)]
#[specta::specta]
pub async fn open_soutubot_window(app: AppHandle, browser: bool) -> CommandResult<()> {
    platform(&app, browser)
        .await
        .map_err(|e| CommandError::from("打开以图搜源失败", e))
}

#[cfg(mobile)]
async fn platform(_: &AppHandle, _: bool) -> eyre::Result<()> {
    eyre::bail!("移动端不支持独立搜图窗口，请改用系统浏览器")
}

#[cfg(desktop)]
const HOME: &str = "https://soutubot.moe/";

#[cfg(desktop)]
fn allowed(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("soutubot.moe")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

#[cfg(desktop)]
async fn platform(app: &AppHandle, browser: bool) -> eyre::Result<()> {
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
    use tauri_plugin_opener::OpenerExt;
    if browser {
        app.opener().open_url(HOME, None::<String>)?;
        return Ok(());
    }
    static OPENING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = OPENING.lock().await;
    if let Some(window) = app.get_webview_window(LABEL) {
        if window.is_minimized()? {
            window.unminimize()?;
        }
        window.show()?;
        window.set_focus()?;
        return Ok(());
    }
    // Do not load any remote document until native restrictions are installed.
    let builder =
        WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External("about:blank".parse()?))
            .visible(false)
            .title(crate::account_profiles::window_title(app, " · 以图搜源"))
            .inner_size(920., 760.)
            .min_inner_size(440., 480.)
            .data_directory(app.path().app_local_data_dir()?.join("soutubot-webview"))
            .disable_drag_drop_handler()
            .on_navigation(|url| url.as_str() == "about:blank" || allowed(url))
            .on_download(|_, _| false);
    let window = builder.build()?;
    let load = async {
        #[cfg(windows)]
        restrict(&window).await?;
        window.navigate(HOME.parse()?)?;
        window.show()?;
        window.set_focus()?;
        Ok(())
    }
    .await;
    if load.is_err() {
        let _ = window.destroy();
    }
    load
}

#[cfg(all(desktop, windows))]
async fn restrict(window: &tauri::WebviewWindow) -> eyre::Result<()> {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PERMISSION_STATE_DENY,
        NewWindowRequestedEventHandler, PermissionRequestedEventHandler,
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    window.with_webview(move |view| {
        // WebView2 interfaces are used only on their owning UI thread.
        let result = (|| unsafe {
            let core = view.controller().CoreWebView2()?;
            let settings = core.Settings()?;
            settings.SetIsWebMessageEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            settings.SetAreDevToolsEnabled(false)?;
            let mut token = 0;
            // File-picker and explicit paste/drop events need no background browser grants.
            core.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            core.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )
        })();
        let _ = tx.send(result.map_err(|e| e.to_string()));
    })?;
    rx.await?.map_err(|e| eyre::eyre!(e))
}

#[cfg(all(test, desktop, windows))]
#[path = "soutubot_smoke.rs"]
mod smoke;

#[cfg(all(test, desktop))]
mod tests {
    use super::*;
    #[test]
    fn isolates_external_window() {
        assert!(trusted("main") && trusted("reader"));
        assert!(!trusted(LABEL) && !trusted("other"));
        assert!(allowed(&HOME.parse().unwrap()));
        for u in [
            "http://soutubot.moe",
            "https://soutubot.moe.example/",
            "https://soutubot.moe:444/",
            "https://user@soutubot.moe/",
            "https://tauri.localhost",
            "comic://localhost/cover",
            "file:///test",
        ] {
            assert!(!allowed(&u.parse().unwrap()));
        }
    }
}
