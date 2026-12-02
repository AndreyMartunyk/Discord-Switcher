//! Commands callable from the frontend (`invoke`). Errors are plain strings for the UI.

use crate::settings::Settings;
use crate::state::{AppState, HotkeyReport};
use crate::{hotkeys, logging, overlay};
use discord_ipc::{GuildInfo, Snapshot, VoiceChannelInfo};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

#[derive(Serialize)]
pub struct AppStateDto {
    snapshot: Snapshot,
    settings: Settings,
    hotkeys: Vec<HotkeyReport>,
    version: &'static str,
    log_dir: String,
    client_id_configured: bool,
    overlay_editing: bool,
    update: crate::updater::UpdateStatus,
}

#[tauri::command]
pub fn get_app_state(app: AppHandle, state: State<'_, AppState>) -> AppStateDto {
    AppStateDto {
        snapshot: state.session.snapshot(),
        settings: state.settings.read().unwrap().clone(),
        hotkeys: state.hotkey_reports.lock().unwrap().clone(),
        version: env!("CARGO_PKG_VERSION"),
        log_dir: state.log_dir.display().to_string(),
        client_id_configured: state.client_id_configured,
        overlay_editing: state.overlay_editing.load(std::sync::atomic::Ordering::SeqCst),
        update: crate::updater::current(&app),
    }
}

pub fn apply_autostart(app: &AppHandle, enabled: bool) {
    let launcher = app.autolaunch();
    let current = launcher.is_enabled().unwrap_or(false);
    // Only touch the registry when something actually changes; always re-enable when on, so a
    // moved/updated executable path gets rewritten.
    let result = if enabled { launcher.enable() } else if current { launcher.disable() } else { Ok(()) };
    if let Err(e) = result {
        tracing::warn!("could not update launch-at-startup: {e}");
    }
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<'_, AppState>, mut settings: Settings) -> Result<Vec<HotkeyReport>, String> {
    settings.sanitize();
    settings.save(&state.settings_path).map_err(|e| format!("could not save settings: {e}"))?;
    *state.settings.write().unwrap() = settings.clone();

    let reports = hotkeys::apply(&app, &settings.bindings);
    *state.hotkey_reports.lock().unwrap() = reports.clone();

    overlay::sync(&app, &settings.overlay);
    crate::tray::apply_language(&app);
    apply_autostart(&app, settings.launch_at_startup);

    let _ = app.emit("settings", &settings);
    let _ = app.emit("hotkeys", &reports);
    tracing::info!("settings saved ({} bindings, {} channels)", settings.bindings.len(), settings.channel_ids.len());
    Ok(reports)
}

#[tauri::command]
pub async fn list_guilds(state: State<'_, AppState>) -> Result<Vec<GuildInfo>, String> {
    state.session.get_guilds().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_voice_channels(app: AppHandle, state: State<'_, AppState>, guild_id: String) -> Result<Vec<VoiceChannelInfo>, String> {
    let channels = state.session.get_voice_channels(&guild_id).await.map_err(|e| e.to_string())?;

    // Remember names so the UI and tray can show them without a live Discord connection.
    let changed = {
        let mut s = state.settings.write().unwrap();
        let mut changed = false;
        for c in &channels {
            if s.channel_names.get(&c.id) != Some(&c.name) {
                s.channel_names.insert(c.id.clone(), c.name.clone());
                changed = true;
            }
        }
        changed.then(|| s.clone())
    };
    if let Some(s) = changed {
        let _ = s.save(&state.settings_path);
        let _ = app.emit("settings", &s);
    }
    Ok(channels)
}

#[tauri::command]
pub async fn switch_channel(app: AppHandle, channel_id: String) -> Result<(), String> {
    hotkeys::run(&app, crate::settings::Action::Channel { channel_id }).await;
    Ok(())
}

#[tauri::command]
pub async fn leave_channel(app: AppHandle) -> Result<(), String> {
    hotkeys::run(&app, crate::settings::Action::Leave).await;
    Ok(())
}

#[tauri::command]
pub fn read_log_tail(state: State<'_, AppState>, lines: usize) -> String {
    logging::tail(&state.log_dir, lines.clamp(1, 500))
}

#[tauri::command]
pub fn overlay_label() -> &'static str {
    overlay::LABEL
}

#[allow(dead_code)]
fn _assert_manager(app: &AppHandle) {
    let _ = app.state::<AppState>();
}

/// While the UI is recording a new shortcut, existing global shortcuts must not swallow the keys.
#[tauri::command]
pub fn set_hotkeys_paused(app: AppHandle, state: State<'_, AppState>, paused: bool) {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    if paused {
        let _ = app.global_shortcut().unregister_all();
    } else {
        let bindings = state.settings.read().unwrap().bindings.clone();
        let reports = hotkeys::apply(&app, &bindings);
        *state.hotkey_reports.lock().unwrap() = reports;
    }
}

#[tauri::command]
pub fn list_monitors(app: AppHandle) -> Vec<overlay::MonitorInfo> {
    overlay::list_monitors(&app)
}

#[tauri::command]
pub fn overlay_edit_start(app: AppHandle) -> Result<(), String> {
    overlay::start_edit(&app)
}

#[tauri::command]
pub fn overlay_edit_finish(app: AppHandle, save: bool) {
    overlay::finish_edit(&app, save);
}

#[tauri::command]
pub fn overlay_edit_reset(app: AppHandle) {
    overlay::reset_placement(&app);
}

#[tauri::command]
pub fn overlay_edit_nudge(app: AppHandle, dx: i32, dy: i32) {
    overlay::nudge(&app, dx.clamp(-200, 200), dy.clamp(-200, 200));
}

#[tauri::command]
pub fn overlay_edit_drag(app: AppHandle) {
    overlay::start_drag(&app);
}

#[tauri::command]
pub fn js_log(level: String, msg: String) {
    let msg: String = msg.chars().take(500).collect();
    match level.as_str() {
        "error" => tracing::error!(target: "ui", "{msg}"),
        "warn" => tracing::warn!(target: "ui", "{msg}"),
        _ => tracing::info!(target: "ui", "{msg}"),
    }
}

#[tauri::command]
pub fn overlay_fit(app: AppHandle, width: f64, height: f64, keep_right: Option<bool>, zoom: f64) {
    overlay::fit(&app, width, height, keep_right, zoom);
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) {
    crate::updater::check(&app, true).await;
}

#[tauri::command]
pub async fn install_update(app: AppHandle) {
    crate::updater::install(&app).await;
}
