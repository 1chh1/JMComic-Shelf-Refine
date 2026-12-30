//! Opt-in native smoke test. No account initialization, uploads, or application data.
use super::*;
use tauri::Manager;

#[test]
#[ignore = "opens a real WebView2 window and contacts the public site"]
fn native_soutu_smoke() {
    let mut context = crate::generate_context();
    context.config_mut().app.windows.clear();
    context.config_mut().identifier = "local.refine.soutu-smoke".into();
    let (tx, rx) = std::sync::mpsc::channel();
    let app = tauri::Builder::default()
        .any_thread()
        .setup(move |app| {
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let test = async {
                    platform(&handle, false).await?;
                    let w = handle
                        .get_webview_window(LABEL)
                        .ok_or_else(|| eyre::eyre!("missing"))?;
                    let id = w.hwnd()?.0 as usize;
                    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                    eyre::ensure!(w.is_visible()? && allowed(&w.url()?), "navigation failed");
                    w.minimize()?;
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                    platform(&handle, false).await?;
                    let again = handle.get_webview_window(LABEL).unwrap();
                    eyre::ensure!(
                        again.hwnd()?.0 as usize == id
                            && !again.is_minimized()?
                            && handle.webview_windows().len() == 1
                    );
                    let (check, result) = tokio::sync::oneshot::channel();
                    again.with_webview(move |view| unsafe {
                        let settings = view
                            .controller()
                            .CoreWebView2()
                            .unwrap()
                            .Settings()
                            .unwrap();
                        let mut messages = Default::default();
                        let mut hosts = Default::default();
                        settings.IsWebMessageEnabled(&mut messages).unwrap();
                        settings.AreHostObjectsAllowed(&mut hosts).unwrap();
                        let _ = check.send(!messages.as_bool() && !hosts.as_bool());
                    })?;
                    eyre::ensure!(result.await?, "native bridge enabled");
                    Ok::<_, eyre::Report>(())
                };
                let result = tokio::time::timeout(std::time::Duration::from_secs(25), test).await;
                let ok = matches!(result, Ok(Ok(())));
                eprintln!(
                    "native SoutuBot navigation, reuse, restore and disabled bridges: {result:?}"
                );
                let _ = tx.send(result);
                handle.exit(if ok { 0 } else { 1 });
            });
            Ok(())
        })
        .build(context)
        .unwrap();
    app.run(|_, _| {});
    rx.recv().unwrap().unwrap().unwrap();
}
