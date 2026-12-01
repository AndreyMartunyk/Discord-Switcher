//! The always-on-top, click-through overlay window and its move/resize ("edit") mode.
//!
//! The window only exists while enabled: disabling destroys the webview (freeing its memory)
//! instead of merely hiding it. Dragging and resizing are done by the OS itself
//! (`start_dragging` / `start_resize_dragging`), so no mouse maths runs in JavaScript.

use crate::geometry::{self, Rect};
use crate::settings::{OverlaySettings, Position};
use crate::state::AppState;
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_runtime::ResizeDirection;

pub const LABEL: &str = "overlay";

// ── Monitors ─────────────────────────────────────────────────────────────────

fn area_of(m: &Monitor) -> Rect {
    let wa = m.work_area();
    Rect { x: wa.position.x, y: wa.position.y, w: wa.size.width as i32, h: wa.size.height as i32 }
}

/// The monitor called `name`, else the primary one (e.g. the saved monitor was unplugged).
fn find_monitor(app: &AppHandle, name: Option<&str>) -> Option<Monitor> {
    if let Some(name) = name {
        if let Ok(all) = app.available_monitors() {
            if let Some(m) = all.into_iter().find(|m| m.name().map(String::as_str) == Some(name)) {
                return Some(m);
            }
        }
    }
    app.primary_monitor().ok().flatten()
}

#[derive(Serialize)]
pub struct MonitorInfo {
    pub name: String,
    pub label: String,
    pub primary: bool,
}

pub fn list_monitors(app: &AppHandle) -> Vec<MonitorInfo> {
    let primary = app.primary_monitor().ok().flatten().and_then(|m| m.name().cloned());
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let name = m.name().cloned().unwrap_or_else(|| format!("monitor-{i}"));
            let is_primary = primary.as_deref() == Some(name.as_str());
            MonitorInfo {
                label: format!("Monitor {} — {}×{}{}", i + 1, m.size().width, m.size().height, if is_primary { " (primary)" } else { "" }),
                primary: is_primary,
                name,
            }
        })
        .collect()
}

// ── Lifecycle ────────────────────────────────────────────────────────────────

pub fn is_editing(app: &AppHandle) -> bool {
    app.state::<AppState>().overlay_editing.load(Ordering::SeqCst)
}

/// Creates/destroys/repositions the overlay to match the saved settings.
pub fn sync(app: &AppHandle, o: &OverlaySettings) {
    let existing = app.get_webview_window(LABEL);

    if is_editing(app) {
        // Don't yank the window out from under the user's hands; edit mode owns it now.
        return;
    }
    if !o.enabled {
        if let Some(w) = existing {
            let _ = w.destroy();
        }
        return;
    }

    let win = match existing {
        Some(w) => w,
        None => match create(app) {
            Ok(w) => w,
            Err(e) => {
                tracing::error!("could not create overlay window: {e}");
                return;
            }
        },
    };
    place(app, &win, o);
    // Never leave the overlay swallowing clicks outside edit mode.
    let _ = win.set_ignore_cursor_events(true);
    let _ = win.show();
}

fn create(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("overlay.html".into()))
        .title("GP Discord Overlay")
        .inner_size(geometry::BASE_W, geometry::BASE_H)
        .min_inner_size(geometry::MIN_W, geometry::MIN_H)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        // The edit-mode buttons must react to the very first click, even on an inactive window.
        .accept_first_mouse(true)
        .visible(false)
        .build()?;
    // Clicks and hovers go to whatever is underneath.
    win.set_ignore_cursor_events(true)?;

    let handle = app.clone();
    win.on_window_event(move |event| {
        match event {
            WindowEvent::Moved(_) => {
                schedule_snap(&handle);
                emit_anchor(&handle, false);
            }
            WindowEvent::Resized(_) => emit_anchor(&handle, false),
            _ => {}
        }
    });
    Ok(win)
}

/// Applies the saved rectangle (custom bounds, or the corner preset) to the window.
fn place(app: &AppHandle, win: &WebviewWindow, o: &OverlaySettings) {
    let Some(monitor) = find_monitor(app, o.monitor.as_deref()) else { return };
    let area = area_of(&monitor);
    let scale = monitor.scale_factor();
    let rect = match o.bounds {
        Some(b) => geometry::from_bounds(b, area, scale),
        None => geometry::preset(o.position, area, scale),
    };
    let _ = win.set_size(PhysicalSize::new(rect.w as u32, rect.h as u32));
    let _ = win.set_position(PhysicalPosition::new(rect.x, rect.y));
}

// ── Edit mode ────────────────────────────────────────────────────────────────

fn current_rect(win: &WebviewWindow) -> Option<Rect> {
    let p = win.outer_position().ok()?;
    let s = win.outer_size().ok()?;
    Some(Rect { x: p.x, y: p.y, w: s.width as i32, h: s.height as i32 })
}

/// The monitor the window is mostly on (falls back to the saved/primary one).
fn window_monitor(app: &AppHandle, win: &WebviewWindow) -> Option<Monitor> {
    win.current_monitor().ok().flatten().or_else(|| app.primary_monitor().ok().flatten())
}

pub fn start_edit(app: &AppHandle) -> Result<(), String> {
    let st = app.state::<AppState>();
    let was_editing = st.overlay_editing.swap(true, Ordering::SeqCst);
    let settings = st.settings.read().unwrap().overlay.clone();

    let win = match app.get_webview_window(LABEL) {
        Some(w) => w,
        None => match create(app) {
            Ok(w) => w,
            Err(e) => {
                // Don't leave the flag stuck on, or the button would never work again.
                st.overlay_editing.store(false, Ordering::SeqCst);
                return Err(e.to_string());
            }
        },
    };
    // Idempotent on purpose: if a previous session left things half-way, pressing the button again
    // simply puts the window (back) into edit mode.
    if !was_editing {
        place(app, &win, &settings);
    }
    let _ = win.set_resizable(true);
    let _ = win.set_focusable(true);
    let _ = win.set_ignore_cursor_events(false);
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit("overlay-edit", true);
    emit_anchor(app, true);
    tracing::info!("overlay edit mode on (was already on: {was_editing})");
    Ok(())
}

/// Leaves edit mode. `save` keeps the new rectangle; otherwise the saved one is restored.
pub fn finish_edit(app: &AppHandle, save: bool) {
    let st = app.state::<AppState>();
    if !st.overlay_editing.swap(false, Ordering::SeqCst) {
        return;
    }
    let Some(win) = app.get_webview_window(LABEL) else {
        let _ = app.emit("overlay-edit", false);
        return;
    };

    if save {
        if let (Some(rect), Some(monitor)) = (current_rect(&win), window_monitor(app, &win)) {
            let area = area_of(&monitor);
            let snapped = geometry::clamp_into(
                geometry::snap(rect, area, snap_px(&monitor), pad_px(&monitor)),
                area,
                1,
                1,
            );
            let updated = {
                let mut s = st.settings.write().unwrap();
                s.overlay.bounds = Some(geometry::to_bounds(snapped, area));
                s.overlay.position = geometry::anchor(snapped, area);
                s.overlay.monitor = monitor.name().cloned();
                s.clone()
            };
            if let Err(e) = updated.save(&st.settings_path) {
                tracing::error!("could not save overlay position: {e}");
            }
            let _ = app.emit("settings", &updated);
            tracing::info!("overlay placement saved: {:?}", updated.overlay.bounds);
        }
    }

    let overlay = st.settings.read().unwrap().overlay.clone();
    let _ = win.set_resizable(false);
    let _ = win.set_focusable(false);
    let _ = win.set_ignore_cursor_events(true);
    if overlay.enabled {
        place(app, &win, &overlay);
    } else {
        let _ = win.destroy();
    }
    *st.last_anchor.lock().unwrap() = None;
    let _ = app.emit("overlay-edit", false);
    tracing::info!("overlay edit mode off (saved: {save})");
}

pub fn toggle_edit(app: &AppHandle) -> Result<(), String> {
    if is_editing(app) {
        finish_edit(app, true);
        Ok(())
    } else {
        start_edit(app)
    }
}

/// Forget the custom placement: back to the default size in the default corner, primary monitor.
pub fn reset_placement(app: &AppHandle) {
    let st = app.state::<AppState>();
    let updated = {
        let mut s = st.settings.write().unwrap();
        s.overlay.bounds = None;
        s.overlay.monitor = None;
        s.overlay.position = Position::BottomRight;
        s.clone()
    };
    let _ = updated.save(&st.settings_path);
    let _ = app.emit("settings", &updated);
    if let Some(win) = app.get_webview_window(LABEL) {
        place(app, &win, &updated.overlay);
    }
    if is_editing(app) {
        emit_anchor(app, true);
    }
}

pub fn nudge(app: &AppHandle, dx: i32, dy: i32) {
    let Some(win) = app.get_webview_window(LABEL) else { return };
    if let Some(r) = current_rect(&win) {
        let _ = win.set_position(PhysicalPosition::new(r.x + dx, r.y + dy));
    }
}

pub fn start_drag(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.start_dragging();
    }
}

pub fn start_resize(app: &AppHandle, direction: &str) {
    let dir = match direction {
        "North" => ResizeDirection::North,
        "South" => ResizeDirection::South,
        "East" => ResizeDirection::East,
        "West" => ResizeDirection::West,
        "NorthEast" => ResizeDirection::NorthEast,
        "NorthWest" => ResizeDirection::NorthWest,
        "SouthEast" => ResizeDirection::SouthEast,
        "SouthWest" => ResizeDirection::SouthWest,
        _ => return,
    };
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.as_ref().window().start_resize_dragging(dir);
    }
}

fn snap_px(m: &Monitor) -> i32 {
    (geometry::SNAP_DISTANCE * m.scale_factor()) as i32
}
fn pad_px(m: &Monitor) -> i32 {
    (geometry::PAD * m.scale_factor()) as i32
}

/// While dragging, "moved" fires continuously. Once the window has been still for a moment,
/// pull it onto the screen margin if it's close. The snap itself fires another "moved", but
/// `snap` is idempotent, so the chain ends after one extra round.
fn schedule_snap(app: &AppHandle) {
    if !is_editing(app) {
        return;
    }
    let st = app.state::<AppState>();
    let generation = st.snap_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let st = app.state::<AppState>();
        if st.snap_generation.load(Ordering::SeqCst) != generation || !is_editing(&app) {
            return;
        }
        let Some(win) = app.get_webview_window(LABEL) else { return };
        let (Some(rect), Some(monitor)) = (current_rect(&win), window_monitor(&app, &win)) else { return };
        let snapped = geometry::snap(rect, area_of(&monitor), snap_px(&monitor), pad_px(&monitor));
        if snapped != rect {
            let _ = win.set_position(PhysicalPosition::new(snapped.x, snapped.y));
        }
    });
}

/// Tells the overlay page which corner its content will be anchored to if the window were saved
/// right now, so the preview shows exactly what saving will produce (WYSIWYG).
fn emit_anchor(app: &AppHandle, force: bool) {
    if !is_editing(app) {
        return;
    }
    let Some(win) = app.get_webview_window(LABEL) else { return };
    let (Some(rect), Some(monitor)) = (current_rect(&win), window_monitor(app, &win)) else { return };
    let pos = geometry::anchor(rect, area_of(&monitor));

    let st = app.state::<AppState>();
    let mut last = st.last_anchor.lock().unwrap();
    if force || *last != Some(pos) {
        *last = Some(pos);
        let _ = app.emit("overlay-anchor", pos);
    }
}
