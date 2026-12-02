//! In-app updates. The app asks the latest GitHub release for `latest.json`, downloads the installer
//! it points to, verifies its signature against the public key compiled into the app and runs it.
//!
//! * Background check shortly after start and then every 12 h (can be switched off in the settings);
//!   failures there are only logged, nobody wants an error popup because the laptop is offline.
//! * A manual check (settings page or tray menu) reports its result, including errors.
//! * Installing never happens without the user clicking "Install".

use crate::state::AppState;
use crate::tray;
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

/// Dev/testing only: point the updater at another `latest.json` (e.g. a local server).
pub const ENDPOINT_OVERRIDE_ENV: &str = "GP_UPDATE_ENDPOINT";

const FIRST_CHECK_DELAY: Duration = Duration::from_secs(30);
const CHECK_INTERVAL: Duration = Duration::from_secs(12 * 3600);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, notes: Option<String> },
    Downloading { percent: u8 },
    Installing,
    Error { message: String },
}

pub fn current(app: &AppHandle) -> UpdateStatus {
    app.state::<AppState>().update_status.lock().unwrap().clone()
}

fn set(app: &AppHandle, status: UpdateStatus) {
    *app.state::<AppState>().update_status.lock().unwrap() = status.clone();
    let _ = app.emit("update", &status);
    tray::apply_update(app, &status);
}

fn busy(s: &UpdateStatus) -> bool {
    matches!(s, UpdateStatus::Checking | UpdateStatus::Downloading { .. } | UpdateStatus::Installing)
}

async fn query(app: &AppHandle) -> Result<Option<tauri_plugin_updater::Update>, String> {
    let mut builder = app.updater_builder();
    if let Ok(url) = std::env::var(ENDPOINT_OVERRIDE_ENV) {
        let url = url.parse::<tauri::Url>().map_err(|e| format!("bad {ENDPOINT_OVERRIDE_ENV}: {e}"))?;
        builder = builder.endpoints(vec![url]).map_err(|e| e.to_string())?;
    }
    let updater = builder.build().map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

/// Looks for a newer release. `manual`: the user asked, so show progress and errors.
pub async fn check(app: &AppHandle, manual: bool) {
    if busy(&current(app)) {
        return;
    }
    if manual {
        set(app, UpdateStatus::Checking);
    }
    match query(app).await {
        Ok(Some(update)) => {
            tracing::info!("update available: {} (running {})", update.version, update.current_version);
            let status = UpdateStatus::Available { version: update.version.clone(), notes: update.body.clone() };
            *app.state::<AppState>().pending_update.lock().unwrap() = Some(update);
            set(app, status);
        }
        Ok(None) => {
            tracing::info!("no update available");
            if manual {
                set(app, UpdateStatus::UpToDate);
            } else if matches!(current(app), UpdateStatus::Checking) {
                set(app, UpdateStatus::Idle);
            }
        }
        Err(e) => {
            tracing::warn!("update check failed: {e}");
            if manual {
                set(app, UpdateStatus::Error { message: e });
            }
        }
    }
}

/// Downloads and installs the update found by `check`. On Windows the installer takes over and this
/// process exits by itself; elsewhere the app restarts.
pub async fn install(app: &AppHandle) {
    let Some(update) = app.state::<AppState>().pending_update.lock().unwrap().take() else {
        tracing::warn!("install requested but no update is pending");
        return;
    };
    let version = update.version.clone();
    tracing::info!("downloading update {version}");
    set(app, UpdateStatus::Downloading { percent: 0 });

    let (mut downloaded, mut last_percent) = (0u64, 0u8);
    let progress_app = app.clone();
    let result = update
        .clone()
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                if let Some(total) = total.filter(|t| *t > 0) {
                    let percent = ((downloaded * 100) / total).min(100) as u8;
                    if percent != last_percent {
                        last_percent = percent;
                        set(&progress_app, UpdateStatus::Downloading { percent });
                    }
                }
            },
            || {},
        )
        .await;

    match result {
        Ok(()) => {
            tracing::info!("update {version} installed");
            set(app, UpdateStatus::Installing);
            #[cfg(not(windows))]
            app.restart();
        }
        Err(e) => {
            tracing::error!("installing update {version} failed: {e}");
            // Keep it available so the user can simply try again.
            *app.state::<AppState>().pending_update.lock().unwrap() = Some(update);
            set(app, UpdateStatus::Error { message: e.to_string() });
        }
    }
}

/// Quiet checks for the whole lifetime of the app.
pub fn spawn_background(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK_DELAY).await;
        loop {
            if app.state::<AppState>().settings.read().unwrap().auto_update_check {
                check(&app, false).await;
            }
            tokio::time::sleep(CHECK_INTERVAL).await;
        }
    });
}
