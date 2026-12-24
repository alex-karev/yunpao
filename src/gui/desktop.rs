use super::{Dashboard, shutdown_signal};
use crate::config::{Global, Project};
use anyhow::{Context, Result};
use tauri::{RunEvent, Url, WebviewUrl, WebviewWindowBuilder, webview::NewWindowResponse};

/// Open YunPao in a native window with a private loopback port for the dashboard.
pub fn open_desktop(config: &Global, project: &Project) -> Result<()> {
    let dashboard =
        Dashboard::bind(config, project, 0).context("Could not start the desktop dashboard")?;
    let url = Url::parse(&format!("http://127.0.0.1:{}", dashboard.port))?;
    let origin = url.origin();
    let runtime = tokio::runtime::Runtime::new().context("Failed to create async runtime")?;

    // Keep the dashboard in its own window and open source links in the user's browser.
    let app = tauri::Builder::default()
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("YunPao")
                .inner_size(1280.0, 860.0)
                .on_navigation(move |target| target.origin() == origin)
                .on_new_window(|target, _features| {
                    if matches!(target.scheme(), "http" | "https") {
                        let _ = open::that_detached(target.as_str());
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .context("Could not launch the YunPao desktop window")?;

    // Let closing the window or sending a signal stop local agents along with the dashboard.
    let handle = app.handle().clone();
    runtime.spawn(async move {
        tokio::select! {
            result = dashboard.run() => {
                if let Err(error) = result {
                    log::error!("{error:#}");
                }
                handle.exit(1);
            }
            _ = shutdown_signal() => handle.exit(130),
        }
    });
    app.run(|_, event| {
        if matches!(event, RunEvent::Exit) {
            crate::research::stop_all();
        }
    });
    Ok(())
}
