use std::{env, fs, path::Path};

/// Minimal `.env` reader: `KEY=value`, `#` comments, optional quotes.
fn read_env_file(path: &Path) -> Vec<(String, String)> {
    let Ok(text) = fs::read_to_string(path) else { return vec![] };
    println!("cargo:rerun-if-changed={}", path.display());
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_string(), v.trim().trim_matches(['"', '\'']).to_string()))
        })
        .collect()
}

fn main() {
    // Credentials come from the process environment (CI) or a local, git-ignored `.env`
    // (this directory's parent, or the repository root where the Electron app keeps it).
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let manifest = Path::new(&manifest);
    let mut vars: Vec<(String, String)> = vec![];
    for p in [manifest.join("../.env"), manifest.join("../../.env")] {
        vars.extend(read_env_file(&p));
    }

    for key in ["DISCORD_CLIENT_ID", "DISCORD_CLIENT_SECRET"] {
        println!("cargo:rerun-if-env-changed={key}");
        let value = env::var(key)
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| vars.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()));
        if let Some(v) = value {
            println!("cargo:rustc-env={key}={v}");
        }
    }

    tauri_build::build()
}
