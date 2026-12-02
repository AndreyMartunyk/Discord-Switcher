//! Global shortcuts → actions.

use crate::cycle::{self, Direction};
use crate::overlay;
use crate::settings::{Action, Binding};
use crate::state::{AppState, HotkeyReport};
use std::collections::HashSet;
use std::str::FromStr;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Re-registers every binding from scratch. Returns one report per binding so the UI can show
/// which ones failed (already taken by another app, malformed, duplicated…) instead of
/// failing silently.
pub fn apply(app: &AppHandle, bindings: &[Binding]) -> Vec<HotkeyReport> {
    let gs = app.global_shortcut();
    // Always start clean, so removed/changed bindings can never linger.
    if let Err(e) = gs.unregister_all() {
        tracing::warn!("unregister_all failed: {e}");
    }

    let mut used = HashSet::new();
    let mut reports = vec![];
    for b in bindings {
        let report = |ok: bool, error: Option<String>| HotkeyReport { accelerator: b.accelerator.clone(), ok, error };

        let shortcut = match Shortcut::from_str(&b.accelerator) {
            Ok(s) => s,
            Err(e) => {
                reports.push(report(false, Some(format!("invalid shortcut: {e}"))));
                continue;
            }
        };
        if !used.insert(shortcut.id()) {
            reports.push(report(false, Some("this shortcut is already used by another binding".into())));
            continue;
        }

        let action = b.action.clone();
        let res = gs.on_shortcut(shortcut, move |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let (app, action) = (app.clone(), action.clone());
                tauri::async_runtime::spawn(async move { run(&app, action).await });
            }
        });
        match res {
            Ok(()) => reports.push(report(true, None)),
            Err(e) => {
                tracing::warn!("could not register {}: {e}", b.accelerator);
                reports.push(report(false, Some(format!("could not register (in use by another app?): {e}"))));
            }
        }
    }
    reports
}

const INTENT_TTL: Duration = Duration::from_millis(2500);

pub async fn run(app: &AppHandle, action: Action) {
    let st = app.state::<AppState>();

    let result: Result<String, String> = match &action {
        Action::Leave => st.session.leave_voice_channel().await.map(|_| "left voice".into()).map_err(|e| e.to_string()),
        Action::Channel { channel_id } => switch(app, channel_id).await,
        Action::ToggleOverlayEdit => overlay::toggle_edit(app).map(|_| "toggled overlay edit mode".into()),
        Action::Next | Action::Prev => {
            let dir = if matches!(action, Action::Next) { Direction::Next } else { Direction::Prev };
            let ids = st.settings.read().unwrap().channel_ids.clone();
            let snapshot = st.session.snapshot();
            let current = {
                let intended = st.intended.lock().unwrap();
                match intended.as_ref() {
                    Some((id, at)) if at.elapsed() < INTENT_TTL => Some(id.clone()),
                    _ => snapshot.channel.as_ref().map(|c| c.id.clone()),
                }
            };
            match cycle::target(&ids, current.as_deref(), dir) {
                Some(id) => switch(app, &id.to_string()).await,
                None => Err("no channels configured for cycling".into()),
            }
        }
    };

    match result {
        Ok(msg) => tracing::info!("action {action:?}: {msg}"),
        Err(e) => {
            tracing::warn!("action {action:?} failed: {e}");
            let _ = app.emit("notice", serde_json::json!({ "level": "error", "message": e }));
        }
    }
}

async fn switch(app: &AppHandle, channel_id: &str) -> Result<String, String> {
    let st = app.state::<AppState>();
    *st.intended.lock().unwrap() = Some((channel_id.to_string(), Instant::now()));
    match st.session.select_voice_channel(channel_id).await {
        Ok(()) => Ok(format!("switched to {channel_id}")),
        Err(e) => {
            *st.intended.lock().unwrap() = None;
            Err(e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;
    use tauri_plugin_global_shortcut::Shortcut;

    #[test]
    fn accelerators_the_ui_can_produce_parse() {
        for acc in ["Ctrl+Alt+Right", "Ctrl+Alt+Left", "Ctrl+Shift+1", "Alt+F5", "Ctrl+Space", "CommandOrControl+K", "Ctrl+Alt+Up"] {
            assert!(Shortcut::from_str(acc).is_ok(), "{acc} should parse");
        }
        assert!(Shortcut::from_str("Ctrl+Nonsense").is_err());
    }

    /// Everything `src/accelerator.ts` can emit must be accepted by the Rust parser; otherwise the
    /// recorder would happily produce shortcuts that can never be registered.
    #[test]
    fn every_key_the_recorder_can_emit_parses() {
        let mut keys: Vec<String> = ('A'..='Z').map(String::from).collect();
        keys.extend((0..=9).map(|d| d.to_string()));
        keys.extend((0..=9).map(|d| format!("Numpad{d}")));
        keys.extend((1..=24).map(|n| format!("F{n}")));
        keys.extend(["Left", "Right", "Up", "Down", "Space", "Enter", "Tab", "Backspace", "Delete", "Insert", "Home", "End", "PageUp", "PageDown"].map(String::from));
        let mut bad = vec![];
        for k in &keys {
            for mods in ["Ctrl", "Ctrl+Alt+Shift", "Super", "Alt+Super"] {
                let acc = format!("{mods}+{k}");
                if Shortcut::from_str(&acc).is_err() {
                    bad.push(acc);
                }
            }
            if k.starts_with('F') && k[1..].parse::<u8>().is_ok() && Shortcut::from_str(k).is_err() {
                bad.push(k.clone());
            }
        }
        assert!(bad.is_empty(), "recorder can emit shortcuts the parser rejects: {bad:?}");
    }
}
