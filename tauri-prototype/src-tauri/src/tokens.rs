use crate::settings::write_atomic;
use discord_ipc::auth::{TokenStore, Tokens};
use std::path::PathBuf;

/// Stores the Discord OAuth tokens as JSON in the app's data directory.
/// (Scope is only `rpc` on the user's own machine. If wanted later this can move to Windows
/// Credential Manager/DPAPI without touching the rest of the app.)
pub struct FileTokenStore {
    pub path: PathBuf,
}

impl TokenStore for FileTokenStore {
    fn load(&self) -> Option<Tokens> {
        let text = std::fs::read_to_string(&self.path).ok()?;
        match serde_json::from_str(&text) {
            Ok(t) => Some(t),
            Err(e) => {
                tracing::warn!("ignoring unreadable token file: {e}");
                None
            }
        }
    }

    fn save(&self, tokens: &Tokens) {
        let bytes = serde_json::to_vec(tokens).expect("tokens serialize");
        if let Err(e) = write_atomic(&self.path, &bytes) {
            tracing::error!("could not persist tokens: {e}");
        }
    }

    fn clear(&self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
