// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod cycle;
mod geometry;
mod hotkeys;
mod logging;
mod overlay;
mod settings;
mod state;
mod tokens;
mod tray;
mod updater;
mod windows;

use discord_ipc::auth::HttpOAuth;
use discord_ipc::{Deps, SessionConfig};
use settings::Settings;
use state::AppState;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use tauri_plugin_autostart::MacosLauncher;

const CLIENT_ID: &str = match option_env!("DISCORD_CLIENT_ID") { Some(v) => v, None => "" };
const CLIENT_SECRET: &str = match option_env!("DISCORD_CLIENT_SECRET") { Some(v) => v, None => "" };
/// Token of the bot that sits in the server and sees who is screen-sharing (optional: without it
/// there is simply no stream indicator). See README, "Stream indicator".
const BOT_TOKEN: &str = match option_env!("DISCORD_BOT_TOKEN") { Some(v) => v, None => "" };
/// Must be registered as a redirect URI of the Discord application.
const REDIRECT_URI: &str = "http://localhost";

fn main() {
    let app = tauri::Builder::default()
        // A second launch (e.g. autostart + manual start) must not create a second process:
        // it would fight over the global shortcuts and the Discord connection.
        .on_page_load(|webview, payload| {
            tracing::debug!("page {:?} in '{}': {}", payload.event(), webview.label(), payload.url());
        })
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| windows::show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::save_settings,
            commands::list_guilds,
            commands::list_voice_channels,
            commands::switch_channel,
            commands::leave_channel,
            commands::read_log_tail,
            commands::overlay_label,
            commands::set_hotkeys_paused,
            commands::list_monitors,
            commands::overlay_edit_start,
            commands::overlay_edit_finish,
            commands::overlay_edit_reset,
            commands::overlay_edit_nudge,
            commands::overlay_edit_drag,
            commands::js_log,
            commands::overlay_fit,
            commands::check_for_updates,
            commands::install_update,
        ])
        .setup(|app| {
            setup(app).map_err(|e| e as Box<dyn std::error::Error>)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the application");

    app.run(|app, event| match event {
        // The app lives in the tray: closing the last window must not exit it.
        RunEvent::ExitRequested { api, code, .. } => {
            if code.is_none() {
                api.prevent_exit();
            }
        }
        // macOS: clicking the Dock icon. The (invisible) overlay counts as a visible window, so the
        // OS would do nothing by itself; always bring up the settings window.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => windows::show_main(app),
        _ => {
            let _ = app;
        }
    });
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let handle = app.handle().clone();
    let data_dir = handle.path().app_data_dir()?;
    let log_dir = handle.path().app_log_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    logging::init(&log_dir);
    tracing::info!("GP Discord Switcher {} starting (data: {data_dir:?})", env!("CARGO_PKG_VERSION"));

    let settings_path = data_dir.join("settings.json");
    let (settings, first_run) = Settings::load(&settings_path);

    if CLIENT_ID.is_empty() {
        tracing::error!("built without DISCORD_CLIENT_ID; Discord login will fail");
    }

    // The session supervisor runs for the life of the app on Tauri's tokio runtime.
    let cfg = SessionConfig::new(CLIENT_ID);
    let deps = Deps {
        connector: discord_ipc::session::default_connector(),
        oauth: Arc::new(HttpOAuth::new(CLIENT_ID, CLIENT_SECRET, REDIRECT_URI)),
        store: Arc::new(tokens::FileTokenStore { path: data_dir.join("auth.json") }),
    };
    let (session, _task) = tauri::async_runtime::block_on(async { discord_ipc::spawn(cfg, deps) });

    app.manage(AppState {
        settings: RwLock::new(settings.clone()),
        settings_path,
        log_dir,
        session,
        client_id_configured: !CLIENT_ID.is_empty(),
        hotkey_reports: Mutex::new(vec![]),
        intended: Mutex::new(None),
        tray_items: Mutex::new(None),
        overlay_editing: Default::default(),
        snap_generation: Default::default(),
        last_anchor: Mutex::new(None),
        edit_zoom: Mutex::new(None),
        update_status: Mutex::new(updater::UpdateStatus::Idle),
        pending_update: Mutex::new(None),
    });

    spawn_stream_watcher(&handle);

    tray::create(&handle)?;

    let reports = hotkeys::apply(&handle, &settings.bindings);
    *handle.state::<AppState>().hotkey_reports.lock().unwrap() = reports;

    overlay::sync(&handle, &settings.overlay);
    commands::apply_autostart(&handle, settings.launch_at_startup);
    spawn_snapshot_pump(handle.clone());
    updater::spawn_background(handle.clone());

    // Launched by Windows at login (`--hidden`) → stay silent in the tray.
    let hidden = std::env::args().any(|a| a == "--hidden");
    if first_run || !hidden {
        windows::show_main(&handle);
    }
    Ok(())
}

/// Feeds "who is sharing their screen" (from the bot's Gateway connection) into the snapshot.
fn spawn_stream_watcher(app: &AppHandle) {
    if BOT_TOKEN.is_empty() {
        tracing::info!("built without DISCORD_BOT_TOKEN; no stream indicator");
        return;
    }
    let session = app.state::<AppState>().session.clone();
    tauri::async_runtime::spawn(async move {
        let (mut rx, _task) = discord_ipc::gateway::spawn(discord_ipc::gateway::GatewayConfig::new(BOT_TOKEN));
        while rx.changed().await.is_ok() {
            let ids: Vec<String> = rx.borrow_and_update().iter().cloned().collect();
            session.set_streaming(ids);
        }
    });
}

/// Forwards session changes to the UI and tray. Purely event-driven: no polling, no timers
/// while nothing changes. A short sleep coalesces bursts (e.g. several people speaking at once).
fn spawn_snapshot_pump(app: AppHandle) {
    let mut rx = app.state::<AppState>().session.subscribe();
    tauri::async_runtime::spawn(async move {
        while rx.changed().await.is_ok() {
            let snapshot = rx.borrow_and_update().clone();
            let _ = app.emit("snapshot", &snapshot);
            tray::update(&app, &snapshot);
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    });
}
