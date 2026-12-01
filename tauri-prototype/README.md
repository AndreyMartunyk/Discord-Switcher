# GP Discord Switcher — Tauri prototype

Rewrite of the Electron app (repo root) in Rust + Tauri 2. Windows is the only target; it also runs on macOS for development.

```
crates/discord-ipc/   Discord IPC client (no Tauri): codec → connection → session supervisor. 33 tests.
src-tauri/            Shell: tray, global shortcuts, overlay window, settings, logging.
src/                  Frontend (plain TypeScript, no framework): settings page + overlay.
```

## Run

Needs Rust (rustup) and Node 22. Credentials are read at build time from the environment or the git-ignored
`.env` in this folder or the repository root (`DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET`).

```
npm install
npx tauri dev            # dev, hot reload
cargo test --workspace   # all tests
npx tauri build          # NSIS installer (on Windows)
```

Useful env vars: `GP_LOG_STDERR=1` (also log to terminal), `DISCORD_IPC_PATH=<bogus>` (never touch a real Discord —
handy for UI work), `RUST_LOG=trace`. Logs live in the OS log dir (`%LOCALAPPDATA%\com.gp.discord-switcher\logs` on Windows);
the Diagnostics section of the settings page shows the tail.

## Known gaps (prototype)

- UI is English only (translations from the Electron app are not ported yet).
- Windows-specific behaviour (WebView2 transparency over games, autostart registry entry, installer) is unverified —
  CI (`.github/workflows/tauri-prototype.yml`) builds and tests on Windows and prints idle memory.
- Tokens are stored as plain JSON in the app data dir (scope is only `rpc`).
- `DISCORD_CLIENT_SECRET` is still compiled into the binary (inherent to the RPC auth flow).
