# GP Discord Switcher

Tray app (Windows) that switches your Discord voice channel with a global hotkey and shows an overlay with
the current channel and who is in it. Built with Rust + [Tauri 2](https://tauri.app); English and Ukrainian UI.

- Hotkeys: next / previous channel in your list, **a dedicated key for a specific channel**, leave voice,
  toggle the overlay's move/resize mode.
- Overlay: always-on-top and click-through, shows the channel and its members (avatars, mute/deafen, who is
  speaking). Move and resize it on screen, choose the monitor, and when it is visible (always / in voice / on activity).
- Reliable by design: it waits for Discord to start, reconnects on its own, refreshes its login token without
  asking again, and never hangs on a silent Discord (every request has a timeout).

Download the installer from [Releases](../../releases/latest) (`GP-Discord-Switcher-Setup.exe`). It installs per
user, no admin rights needed. The installer is not code-signed, so Windows SmartScreen will ask for confirmation.

## Layout

```
crates/discord-ipc/   Discord IPC client, no Tauri: frame codec → connection → session supervisor (tests with a fake Discord)
src-tauri/            Shell: tray, global shortcuts, overlay window, settings, logging, autostart
src/                  Frontend (plain TypeScript): settings page, overlay, translations
scripts/              measure-idle.ps1 (idle memory incl. WebView2; run it by hand on Windows)
```

## Discord application setup (once)

Create an application in the [Developer Portal](https://discord.com/developers/applications) and:

1. OAuth2 → add the redirect URI `http://localhost`.
2. Copy the client ID and secret into a git-ignored `.env` in the repository root (see `.env.example`).
3. The `rpc` scope is restricted by Discord. Add each user under **App Testers**; they must accept the invite.

For releases, put the same two values into the repository secrets `DISCORD_CLIENT_ID` and `DISCORD_CLIENT_SECRET`.

## Develop

Needs Rust (rustup) and Node 22.

```
npm install              # also enables the pre-push hook (git config core.hooksPath .githooks)
npx tauri dev            # run with hot reload
npm run check            # type-check + all Rust tests (what the hook runs)
npx tauri build          # NSIS installer (Windows only)
```

**Tests run locally, not on GitHub.** `.githooks/pre-push` type-checks the frontend and runs `cargo test --workspace`
before every `git push` and blocks the push if anything fails (`git push --no-verify` skips it once). This keeps
CI to the build only, which saves minutes on the free GitHub plan.

Useful environment variables: `GP_LOG_STDERR=1` also logs to the terminal, `DISCORD_IPC_PATH=<bogus path>` keeps the
app away from a real Discord (handy for UI work), `RUST_LOG=trace` for verbose logs. Logs are written to the OS log
directory (`%LOCALAPPDATA%\com.gp.discord-switcher\logs` on Windows); the settings page can show the tail.

## Releases

Every push to `main` that changes code bumps the patch version (the single source of truth is
`src-tauri/Cargo.toml`), builds the installer on Windows and publishes it as a GitHub Release
(`.github/workflows/release.yml`). CI does not run tests, see above. Every such push costs a Windows build, so
batch commits before pushing, or put `[skip ci]` in a commit message to skip the build.

## Known limitations

- `DISCORD_CLIENT_SECRET` is compiled into the binary; Discord's RPC login needs it. Treat it as non-secret.
- The login token is stored as plain JSON in the app data directory (scope is only `rpc`).
- Technical messages that come straight from the backend (Discord errors, hotkey registration failures) are English only.
