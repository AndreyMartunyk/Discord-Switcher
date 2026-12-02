use std::path::Path;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::fmt::writer::{BoxMakeWriter, MakeWriterExt};
use tracing_subscriber::EnvFilter;

/// Rolling daily log files (7 kept) in `dir`. Set `GP_LOG_STDERR=1` to also log to stderr.
pub fn init(dir: &Path) {
    // The appender prunes old files on creation and complains if the directory isn't there yet.
    let _ = std::fs::create_dir_all(dir);
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("gp-discord")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir);

    let Ok(appender) = appender else {
        eprintln!("could not create log directory {dir:?}");
        return;
    };
    let (file, guard) = tracing_appender::non_blocking(appender);
    // Keep the flush guard alive for the whole process lifetime.
    Box::leak(Box::new(guard));

    let writer = if std::env::var_os("GP_LOG_STDERR").is_some() {
        BoxMakeWriter::new(file.and(std::io::stderr))
    } else {
        BoxMakeWriter::new(file)
    };

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,discord_ipc=debug"));
    let _ = tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(filter)
        .try_init();

    std::panic::set_hook(Box::new(|info| tracing::error!("PANIC: {info}")));
}

/// Last `max_lines` lines of the newest log file.
pub fn tail(dir: &Path, max_lines: usize) -> String {
    let newest = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("gp-discord"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
    let Some(entry) = newest else { return String::new() };
    let text = std::fs::read(entry.path()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(max_lines)..].join("\n")
}
