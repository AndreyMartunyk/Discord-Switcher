# GP Discord Switcher

Tray app (Windows) that switches your Discord voice channel with a global hotkey and shows an overlay with
the current channel and who is in it. Built with Rust + [Tauri 2](https://tauri.app); English, Ukrainian and Russian UI.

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

## Stream indicator (red dot)

Discord's local RPC does not say who is sharing their screen, so the overlay gets that from a bot that sits in
your server (its Gateway connection includes `self_stream`). One-time setup:

1. Developer Portal → your application → **Bot** → *Reset Token* and copy it. No privileged intents are needed.
2. **Installation / OAuth2 → URL Generator**: scope `bot`, permission *View Channels* only. Open the URL and add the
   bot to the server. It also needs to be able to see the voice channels (check channel permissions if a channel is private).
3. Put the token into `.env` as `DISCORD_BOT_TOKEN` and, for releases, into the repository secret `DISCORD_BOT_TOKEN`.

Without the token the app works as before, just without the dot. The token is compiled into the installer like the client
secret and has no permissions beyond seeing channels; reset it in the portal if it ever leaks.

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

## Updates

The app updates itself: it checks the latest GitHub release for `latest.json` (shortly after start and every 12 h,
switchable in the settings, or on demand from the settings page / tray menu), and installs only when you click
"Install and restart". Updates are signed; the app refuses anything not signed with our key.

One-time setup (the private key never goes into the repository):

1. The keypair was made with `npx tauri signer generate -w ~/.tauri/gp-discord-updater.key` (no password). The public
   half is in `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`).
2. Add the **private** key as a repository secret named `TAURI_SIGNING_PRIVATE_KEY`
   (GitHub → Settings → Secrets and variables → Actions → New repository secret; paste the contents of the key file,
   e.g. `pbcopy < ~/.tauri/gp-discord-updater.key`). A password secret is not needed because the key has none.
3. **Back the key file up.** If it is lost, installed apps can never update again (they would need a manual
   reinstall of a build with a new public key).

Release builds fail with a clear message while the secret is missing. The first version that contains the updater has
to be installed by hand once; from then on updates come from inside the app. For testing, `GP_UPDATE_ENDPOINT=<url of a
latest.json>` points a dev build at another server (plain `http` is accepted in debug builds only).

## Known limitations

- The stream indicator only works on servers where the bot was added, and only for users the bot can see.
- `DISCORD_CLIENT_SECRET` is compiled into the binary; Discord's RPC login needs it. Treat it as non-secret.
- The login token is stored as plain JSON in the app data directory (scope is only `rpc`).
- Technical messages that come straight from the backend (Discord errors, hotkey registration failures) are English only.
