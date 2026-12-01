use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAIN: &str = "main";

/// Shows the settings window, creating it on demand. It is destroyed when closed, so while the
/// app sits in the tray no settings webview is kept alive.
pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("GP Discord Switcher")
        .inner_size(560.0, 820.0)
        .min_inner_size(480.0, 560.0)
        .center()
        .build();
    if let Err(e) = built {
        tracing::error!("could not open settings window: {e}");
    }
}
