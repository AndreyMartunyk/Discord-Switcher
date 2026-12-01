//! Locating and opening Discord's IPC endpoint.
//!
//! Windows: named pipe `\\.\pipe\discord-ipc-N`. Unix: socket `discord-ipc-N` in the runtime dir.
//! Discord uses the first free `N` in 0..10, so with several clients running (stable + PTB, or
//! another app holding slot 0) we probe each of them.

use crate::connection::BoxIo;
use std::io;

/// Environment variable that forces a specific endpoint path (tests, unusual setups).
pub const PATH_OVERRIDE_ENV: &str = "DISCORD_IPC_PATH";

pub async fn connect() -> io::Result<BoxIo> {
    if let Ok(path) = std::env::var(PATH_OVERRIDE_ENV) {
        return open(&path).await;
    }

    let mut last_err = io::Error::new(io::ErrorKind::NotFound, "Discord IPC endpoint not found");
    for slot in 0..10 {
        for path in candidate_paths(slot) {
            match open(&path).await {
                Ok(io) => return Ok(io),
                Err(e) => last_err = e,
            }
        }
    }
    Err(last_err)
}

#[cfg(windows)]
fn candidate_paths(slot: u32) -> Vec<String> {
    vec![format!(r"\\.\pipe\discord-ipc-{slot}")]
}

#[cfg(unix)]
fn candidate_paths(slot: u32) -> Vec<String> {
    let mut dirs: Vec<String> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .map(|d| d.trim_end_matches('/').to_string())
        .collect();
    dirs.push("/tmp".to_string());
    dirs.dedup();

    let mut out = vec![];
    for d in dirs {
        out.push(format!("{d}/discord-ipc-{slot}"));
        // Flatpak / Snap installs
        out.push(format!("{d}/app/com.discordapp.Discord/discord-ipc-{slot}"));
        out.push(format!("{d}/snap.discord/discord-ipc-{slot}"));
    }
    out
}

#[cfg(windows)]
async fn open(path: &str) -> io::Result<BoxIo> {
    use tokio::net::windows::named_pipe::ClientOptions;
    const ERROR_PIPE_BUSY: i32 = 231;

    for _ in 0..5 {
        match ClientOptions::new().open(path) {
            Ok(client) => return Ok(Box::new(client)),
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::WouldBlock, "Discord pipe is busy"))
}

#[cfg(unix)]
async fn open(path: &str) -> io::Result<BoxIo> {
    Ok(Box::new(tokio::net::UnixStream::connect(path).await?))
}
