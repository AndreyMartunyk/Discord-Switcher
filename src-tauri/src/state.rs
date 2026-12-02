use crate::settings::{Position, Settings};
use crate::updater::UpdateStatus;
use discord_ipc::SessionHandle;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Mutex, RwLock};
use std::time::Instant;
use tauri::menu::MenuItem;
use tauri::Wry;

#[derive(Debug, Clone, Serialize)]
pub struct HotkeyReport {
    pub accelerator: String,
    pub ok: bool,
    pub error: Option<String>,
}

/// The tray menu entries whose text depends on the language / connection state.
pub struct TrayItems {
    pub status: MenuItem<Wry>,
    pub update: MenuItem<Wry>,
    pub settings: MenuItem<Wry>,
    pub quit: MenuItem<Wry>,
}

pub struct AppState {
    pub settings: RwLock<Settings>,
    pub settings_path: PathBuf,
    pub log_dir: PathBuf,
    pub session: SessionHandle,
    pub client_id_configured: bool,
    pub hotkey_reports: Mutex<Vec<HotkeyReport>>,
    /// Channel we just asked Discord to switch to. Lets rapid repeated key presses chain
    /// (A→B→C) instead of all computing "next" from the stale current channel.
    pub intended: Mutex<Option<(String, Instant)>>,
    pub tray_items: Mutex<Option<TrayItems>>,
    pub update_status: Mutex<UpdateStatus>,
    /// The update found by the last check, kept until the user installs it.
    pub pending_update: Mutex<Option<tauri_plugin_updater::Update>>,
    /// True while the overlay is in move/resize mode.
    pub overlay_editing: AtomicBool,
    /// Last anchor corner sent to the overlay while editing (to avoid event spam).
    pub last_anchor: Mutex<Option<Position>>,
    /// Zoom last reported by the overlay page while editing; saved as `overlay.scale` on Save.
    pub edit_zoom: Mutex<Option<f64>>,
    /// Debounce counter for snap-to-edge after dragging.
    pub snap_generation: AtomicU64,
}
