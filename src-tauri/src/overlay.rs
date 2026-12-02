//! The always-on-top, click-through overlay window and its move/resize ("edit") mode.
//!
//! Model: the window *is* the card. Its width sets the zoom (width / BASE_W) and its height is
//! reported by the page (`fit_height`) whenever the content changes, so there is never an empty
//! area around the card. What you see while editing is what you get afterwards.
//!
//! While editing, the window is temporarily larger by a margin on every side. The margin holds the
//! handles, the hint and the Save/Cancel/Reset buttons, so nothing is ever drawn over the card.
//!
//! The window only exists while enabled: disabling destroys the webview (freeing its memory)
//! instead of merely hiding it. Dragging and resizing are done by the OS itself.

use crate::geometry::{self, Rect};
use crate::settings::{OverlaySettings, Position};
use crate::state::AppState;
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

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
    /// 0-based position in the OS list (the UI shows it 1-based, in the user's language).
    pub index: usize,
    pub width: u32,
    pub height: u32,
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
            MonitorInfo { index: i, width: m.size().width, height: m.size().height, primary: is_primary, name }
        })
        .collect()
}

// ── Helpers ──────────────────────────────────────────────────────────────────

pub fn is_editing(app: &AppHandle) -> bool {
    app.state::<AppState>().overlay_editing.load(Ordering::SeqCst)
}

/// Editing margins in physical pixels for a monitor's scale factor.
fn margins(scale: f64) -> (i32, i32) {
    ((geometry::MARGIN_X * scale).round() as i32, (geometry::MARGIN_V * scale).round() as i32)
}

fn window_rect(win: &WebviewWindow) -> Option<Rect> {
    let p = win.outer_position().ok()?;
    let s = win.outer_size().ok()?;
    Some(Rect { x: p.x, y: p.y, w: s.width as i32, h: s.height as i32 })
}

/// The monitor the window is mostly on (falls back to the primary one).
fn window_monitor(app: &AppHandle, win: &WebviewWindow) -> Option<Monitor> {
    win.current_monitor().ok().flatten().or_else(|| app.primary_monitor().ok().flatten())
}

/// The card's rectangle: the window itself, minus the editing margins while editing.
fn card_rect(app: &AppHandle, win: &WebviewWindow, monitor: &Monitor) -> Option<Rect> {
    let r = window_rect(win)?;
    if is_editing(app) {
        let (mx, mv) = margins(monitor.scale_factor());
        Some(geometry::deflate(r, mx, mv))
    } else {
        Some(r)
    }
}

fn set_window_rect(win: &WebviewWindow, r: Rect) {
    let _ = win.set_size(PhysicalSize::new(r.w.max(1) as u32, r.h.max(1) as u32));
    let _ = win.set_position(PhysicalPosition::new(r.x, r.y));
}

// ── Lifecycle ────────────────────────────────────────────────────────────────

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
    win.on_window_event(move |event| match event {
        WindowEvent::Moved(_) => {
            schedule_snap(&handle);
            emit_anchor(&handle, false);
        }
        WindowEvent::Resized(_) => emit_anchor(&handle, false),
        _ => {}
    });
    Ok(win)
}

/// Applies the saved card rectangle (custom bounds, or the corner preset) to the window.
fn place(app: &AppHandle, win: &WebviewWindow, o: &OverlaySettings) {
    let Some(monitor) = find_monitor(app, o.monitor.as_deref()) else { return };
    let area = area_of(&monitor);
    let scale = monitor.scale_factor();
    let card = match o.bounds {
        Some(b) => geometry::from_bounds(b, area, scale),
        None => geometry::preset(o.position, area, scale),
    };
    let rect = if is_editing(app) {
        let (mx, mv) = margins(scale);
        geometry::inflate(card, mx, mv)
    } else {
        card
    };
    set_window_rect(win, rect);
}

/// Called by the page whenever its content height changes (people joining/leaving, zoom).
/// `height` is the card's height in logical pixels. The edge facing the screen edge stays put, so
/// content grows towards the middle of the screen.
pub fn fit_height(app: &AppHandle, height: f64) {
    let Some(win) = app.get_webview_window(LABEL) else { return };
    let Some(monitor) = window_monitor(app, &win) else { return };
    let Some(cur) = window_rect(&win) else { return };
    let scale = monitor.scale_factor();
    let editing = is_editing(app);

    let extra = if editing { 2 * margins(scale).1 } else { 0 };
    let new_h = ((height.clamp(10.0, 4000.0) * scale).ceil() as i32) + extra;
    if new_h == cur.h {
        return;
    }

    let saved = app.state::<AppState>().settings.read().unwrap().overlay.position;
    let anchor = if editing { geometry::anchor(cur, area_of(&monitor)) } else { saved };
    let mut next = geometry::refit_height(cur, new_h, geometry::is_bottom(anchor));
    if !editing {
        next = geometry::clamp_into(next, area_of(&monitor), 1, 1);
    }
    set_window_rect(&win, next);
}

// ── Edit mode ────────────────────────────────────────────────────────────────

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
    let _ = win.set_min_size(Some(LogicalSize::new(
        geometry::MIN_W + 2.0 * geometry::MARGIN_X,
        geometry::MIN_H + 2.0 * geometry::MARGIN_V,
    )));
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
    if !st.overlay_editing.load(Ordering::SeqCst) {
        return;
    }
    let Some(win) = app.get_webview_window(LABEL) else {
        st.overlay_editing.store(false, Ordering::SeqCst);
        let _ = app.emit("overlay-edit", false);
        return;
    };

    if save {
        // Still in edit mode here, so `card_rect` strips the margins.
        if let Some(monitor) = window_monitor(app, &win) {
            if let Some(card) = card_rect(app, &win, &monitor) {
                let area = area_of(&monitor);
                let scale = monitor.scale_factor();
                let snapped = geometry::clamp_into(
                    geometry::snap(card, area, snap_px(scale), pad_px(scale)),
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
    }

    st.overlay_editing.store(false, Ordering::SeqCst);
    *st.last_anchor.lock().unwrap() = None;

    let overlay = st.settings.read().unwrap().overlay.clone();
    let _ = win.set_min_size(None::<LogicalSize<f64>>);
    let _ = win.set_resizable(false);
    let _ = win.set_focusable(false);
    let _ = win.set_ignore_cursor_events(true);
    if overlay.enabled {
        place(app, &win, &overlay);
    } else {
        let _ = win.destroy();
    }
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
    if let Some(r) = window_rect(&win) {
        let _ = win.set_position(PhysicalPosition::new(r.x + dx, r.y + dy));
    }
}

pub fn start_drag(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        if let Err(e) = win.start_dragging() {
            tracing::warn!("start_dragging failed: {e}");
        }
    }
}

/// Resizes the window horizontally to `width` logical pixels (the page drives this from pointer
/// events; the OS-level resize drag isn't available on macOS). Width is the zoom, so this scales the
/// card; the height then follows through `fit_height`. `from_left`: the left edge is being dragged,
/// so the right edge stays put.
pub fn resize_to(app: &AppHandle, width: f64, from_left: bool) {
    if !is_editing(app) {
        return;
    }
    let Some(win) = app.get_webview_window(LABEL) else { return };
    let Some(monitor) = window_monitor(app, &win) else { return };
    let Some(cur) = window_rect(&win) else { return };
    let scale = monitor.scale_factor();
    let min_w = ((geometry::MIN_W + 2.0 * geometry::MARGIN_X) * scale).round() as i32;
    let max_w = area_of(&monitor).w;
    let next = geometry::resize_width(cur, (width * scale).round() as i32, from_left, min_w, max_w);
    if next != cur {
        set_window_rect(&win, next);
    }
}

fn snap_px(scale: f64) -> i32 {
    (geometry::SNAP_DISTANCE * scale) as i32
}
fn pad_px(scale: f64) -> i32 {
    (geometry::PAD * scale) as i32
}

/// While dragging, "moved" fires continuously. Once the window has been still for a moment,
/// pull the *card* onto the screen margin if it's close. The snap itself fires another "moved",
/// but `snap` is idempotent, so the chain ends after one extra round.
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
        let Some(monitor) = window_monitor(&app, &win) else { return };
        let (Some(win_r), Some(card)) = (window_rect(&win), card_rect(&app, &win, &monitor)) else { return };
        let scale = monitor.scale_factor();
        let snapped = geometry::snap(card, area_of(&monitor), snap_px(scale), pad_px(scale));
        if snapped != card {
            let (mx, mv) = margins(scale);
            let target = geometry::inflate(snapped, mx, mv);
            if (target.x, target.y) != (win_r.x, win_r.y) {
                let _ = win.set_position(PhysicalPosition::new(target.x, target.y));
            }
        }
    });
}

/// Tells the page on which side of the card there is room for the toolbar (the side facing the
/// middle of the screen), and which way the card will grow later.
fn emit_anchor(app: &AppHandle, force: bool) {
    if !is_editing(app) {
        return;
    }
    let Some(win) = app.get_webview_window(LABEL) else { return };
    let Some(monitor) = window_monitor(app, &win) else { return };
    let Some(card) = card_rect(app, &win, &monitor) else { return };
    let pos = geometry::anchor(card, area_of(&monitor));

    let st = app.state::<AppState>();
    let mut last = st.last_anchor.lock().unwrap();
    if force || *last != Some(pos) {
        *last = Some(pos);
        let _ = app.emit("overlay-anchor", pos);
    }
}
