//! Persistent user settings. Loading never fails: a missing or corrupt file yields defaults
//! (the corrupt one is kept as `.bak`), because an app that crashes at startup because of a
//! bad config file is exactly the kind of "it just doesn't start" report we want to avoid.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Next channel in the cycle list.
    Next,
    /// Previous channel in the cycle list.
    Prev,
    /// Jump straight to one specific channel.
    Channel { channel_id: String },
    /// Disconnect from voice.
    Leave,
    /// Enter/leave the overlay's move-and-resize mode (so it can be adjusted from inside a game).
    ToggleOverlayEdit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    /// Electron-style accelerator, e.g. `Ctrl+Alt+Right`.
    pub accelerator: String,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Visibility {
    /// Always visible while the overlay is enabled.
    Always,
    /// Only while you're in a voice channel.
    InVoice,
    /// Appears when something happens (you switch, someone joins/leaves/speaks) and fades away.
    OnActivity,
}

/// Overlay rectangle as fractions (0..1) of the monitor's work area, so it survives resolution and
/// Windows scaling changes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlaySettings {
    pub enabled: bool,
    /// Which corner the content is anchored to (and the preset used when `bounds` is `None`).
    pub position: Position,
    /// Monitor name as reported by the OS; `None` = primary (also the fallback if it's unplugged).
    pub monitor: Option<String>,
    /// Custom rectangle from move/resize mode; `None` = default size in the `position` corner.
    pub bounds: Option<Bounds>,
    /// Zoom of the whole card (1.0 = natural size). Width and height always follow the content × zoom.
    pub scale: f64,
    pub opacity: f32,
    pub visibility: Visibility,
    /// Seconds before the overlay fades out in `OnActivity` mode.
    pub hide_after_secs: u32,
    pub show_channel: bool,
    pub show_participants: bool,
    pub max_participants: u8,
    pub show_avatars: bool,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            position: Position::BottomRight,
            monitor: None,
            bounds: None,
            scale: 1.0,
            opacity: 0.9,
            visibility: Visibility::InVoice,
            hide_after_secs: 4,
            show_channel: true,
            show_participants: true,
            max_participants: 8,
            show_avatars: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub guild_id: String,
    /// Ordered list of channels used by the Next/Prev actions.
    pub channel_ids: Vec<String>,
    /// Last known names, so the UI can show them while Discord isn't connected.
    pub channel_names: HashMap<String, String>,
    /// `#rrggbb` per channel.
    pub channel_colors: HashMap<String, String>,
    pub bindings: Vec<Binding>,
    pub overlay: OverlaySettings,
    pub launch_at_startup: bool,
    /// Look for a newer release in the background (never installs without asking).
    pub auto_update_check: bool,
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            guild_id: String::new(),
            channel_ids: vec![],
            channel_names: HashMap::new(),
            channel_colors: HashMap::new(),
            bindings: vec![
                Binding { accelerator: "Ctrl+Alt+Right".into(), action: Action::Next },
                Binding { accelerator: "Ctrl+Alt+Left".into(), action: Action::Prev },
            ],
            overlay: OverlaySettings::default(),
            launch_at_startup: false,
            auto_update_check: true,
            language: "en".into(),
        }
    }
}

impl Settings {
    /// Normalises values coming from the UI so the rest of the app can trust them.
    pub fn sanitize(&mut self) {
        self.overlay.opacity = if self.overlay.opacity.is_finite() {
            self.overlay.opacity.clamp(0.2, 1.0)
        } else {
            0.9
        };
        self.overlay.bounds = self.overlay.bounds.and_then(|b| {
            let ok = [b.x, b.y, b.w, b.h].iter().all(|v| v.is_finite());
            ok.then(|| Bounds {
                x: b.x.clamp(0.0, 1.0),
                y: b.y.clamp(0.0, 1.0),
                w: b.w.clamp(0.02, 1.0),
                h: b.h.clamp(0.02, 1.0),
            })
        });
        if !matches!(self.language.as_str(), "en" | "uk" | "ru") {
            self.language = "en".into();
        }
        self.overlay.scale = if self.overlay.scale.is_finite() { self.overlay.scale.clamp(0.5, 3.0) } else { 1.0 };
        self.overlay.hide_after_secs = self.overlay.hide_after_secs.clamp(1, 60);
        self.overlay.max_participants = self.overlay.max_participants.clamp(1, 25);

        let mut seen = std::collections::HashSet::new();
        self.channel_ids.retain(|id| !id.is_empty() && seen.insert(id.clone()));

        self.channel_colors.retain(|_, c| is_hex_color(c));
        self.bindings.retain(|b| !b.accelerator.trim().is_empty());
        for b in &mut self.bindings {
            b.accelerator = b.accelerator.trim().to_string();
        }
    }

    pub fn load(path: &Path) -> (Settings, bool) {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(_) => return (Settings::default(), true),
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(mut s) => {
                s.sanitize();
                (s, false)
            }
            Err(e) => {
                tracing::error!("settings file is corrupt ({e}); using defaults, keeping a backup");
                let _ = std::fs::rename(path, path.with_extension("json.bak"));
                (Settings::default(), true)
            }
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_atomic(path, serde_json::to_string_pretty(self)?.as_bytes())
    }
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Write to a temp file and rename, so a crash mid-write can't leave a half-written file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("gpd-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("settings.json")
    }

    #[test]
    fn missing_file_gives_defaults_and_marks_first_run() {
        let (s, first) = Settings::load(&tmp("missing"));
        assert!(first);
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn corrupt_file_gives_defaults_and_is_backed_up() {
        let p = tmp("corrupt");
        std::fs::write(&p, "{ not json").unwrap();
        let (s, _) = Settings::load(&p);
        assert_eq!(s, Settings::default());
        assert!(p.with_extension("json.bak").exists());
    }

    #[test]
    fn partial_file_is_filled_with_defaults() {
        let p = tmp("partial");
        std::fs::write(&p, r#"{ "language": "uk", "overlay": { "opacity": 0.5 } }"#).unwrap();
        let (s, first) = Settings::load(&p);
        assert!(!first);
        assert_eq!(s.language, "uk");
        assert_eq!(s.overlay.opacity, 0.5);
        assert!(s.overlay.show_participants, "unspecified fields keep defaults");
        assert_eq!(s.bindings.len(), 2);
    }

    #[test]
    fn save_then_load_roundtrip() {
        let p = tmp("roundtrip");
        let mut s = Settings::default();
        s.bindings.push(Binding { accelerator: "Ctrl+1".into(), action: Action::Channel { channel_id: "42".into() } });
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p).0, s);
    }

    #[test]
    fn sanitize_clamps_and_cleans() {
        let mut s = Settings::default();
        s.overlay.opacity = 7.0;
        s.overlay.hide_after_secs = 0;
        s.channel_ids = vec!["a".into(), "a".into(), "".into(), "b".into()];
        s.channel_colors.insert("a".into(), "#12abEF".into());
        s.channel_colors.insert("b".into(), "red".into());
        s.bindings.push(Binding { accelerator: "  ".into(), action: Action::Leave });
        s.sanitize();
        assert_eq!(s.overlay.opacity, 1.0);
        assert_eq!(s.overlay.hide_after_secs, 1);
        assert_eq!(s.channel_ids, ["a", "b"]);
        assert_eq!(s.channel_colors.len(), 1);
        assert_eq!(s.bindings.len(), 2);
    }

    #[test]
    fn action_json_shape_is_stable() {
        let json = serde_json::to_value(Action::Channel { channel_id: "9".into() }).unwrap();
        assert_eq!(json, serde_json::json!({ "type": "channel", "channel_id": "9" }));
        assert_eq!(serde_json::to_value(Action::Next).unwrap(), serde_json::json!({ "type": "next" }));
        assert_eq!(
            serde_json::to_value(Action::ToggleOverlayEdit).unwrap(),
            serde_json::json!({ "type": "toggle_overlay_edit" })
        );
    }

    #[test]
    fn old_settings_without_placement_fields_still_load() {
        let p = tmp("old");
        std::fs::write(&p, r#"{ "overlay": { "enabled": true, "position": "top-left" } }"#).unwrap();
        let (s, _) = Settings::load(&p);
        assert_eq!(s.overlay.bounds, None);
        assert_eq!(s.overlay.monitor, None);
    }

    #[test]
    fn unknown_language_falls_back_to_english_and_known_ones_survive() {
        let mut s = Settings::default();
        s.language = "xx".into();
        s.sanitize();
        assert_eq!(s.language, "en");
        for known in ["en", "uk", "ru"] {
            s.language = known.into();
            s.sanitize();
            assert_eq!(s.language, known);
        }
        s.language = "RU".into(); // codes are exact: anything else is not a language we have
        s.sanitize();
        assert_eq!(s.language, "en");
    }

    #[test]
    fn scale_defaults_clamps_and_survives_old_files() {
        let p = tmp("scale");
        std::fs::write(&p, r#"{ "overlay": { "enabled": true } }"#).unwrap();
        assert_eq!(Settings::load(&p).0.overlay.scale, 1.0, "old files have no scale");
        let mut s = Settings::default();
        s.overlay.scale = 9.0;
        s.sanitize();
        assert_eq!(s.overlay.scale, 3.0);
        s.overlay.scale = 0.01;
        s.sanitize();
        assert_eq!(s.overlay.scale, 0.5);
        s.overlay.scale = f64::NAN;
        s.sanitize();
        assert_eq!(s.overlay.scale, 1.0);
    }

    #[test]
    fn sanitize_fixes_bad_bounds() {
        let mut s = Settings::default();
        s.overlay.bounds = Some(Bounds { x: -3.0, y: 9.0, w: 0.0, h: 1.0 });
        s.sanitize();
        let b = s.overlay.bounds.unwrap();
        assert_eq!((b.x, b.y, b.h), (0.0, 1.0, 1.0));
        assert!(b.w >= 0.02);
        s.overlay.bounds = Some(Bounds { x: f64::NAN, y: 0.0, w: 0.5, h: 0.5 });
        s.sanitize();
        assert_eq!(s.overlay.bounds, None);
    }
}
