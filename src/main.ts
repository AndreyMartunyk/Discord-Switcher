import { app, BrowserWindow, Tray, Menu, nativeImage, ipcMain, nativeTheme } from 'electron';
import path from 'node:path';
import started from 'electron-squirrel-startup';
import { store } from './store';
import { discordClient } from './discord/client';
import { registerShortcuts, unregisterShortcuts, reregisterShortcuts } from './shortcuts/manager';
import type { AppSettings } from './shared/types';

if (started) app.quit();

// Credentials baked in at build time via vite.main.config.ts define
const CLIENT_ID: string = __DISCORD_CLIENT_ID__;
const CLIENT_SECRET: string = __DISCORD_CLIENT_SECRET__;

let mainWindow: BrowserWindow | null = null;
let tray: Tray | null = null;

// ─── Window ──────────────────────────────────────────────────────────────────

function createWindow() {
  mainWindow = new BrowserWindow({
    width: 520,
    height: 620,
    resizable: false,
    titleBarStyle: 'hiddenInset',
    backgroundColor: '#1e1f22',
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  if (MAIN_WINDOW_VITE_DEV_SERVER_URL) {
    mainWindow.loadURL(MAIN_WINDOW_VITE_DEV_SERVER_URL);
  } else {
    mainWindow.loadFile(
      path.join(__dirname, `../renderer/${MAIN_WINDOW_VITE_NAME}/index.html`),
    );
  }

  mainWindow.on('closed', () => {
    mainWindow = null;
  });
}

function showWindow() {
  if (!mainWindow) {
    createWindow();
  } else {
    mainWindow.show();
    mainWindow.focus();
  }
}

// ─── Tray ─────────────────────────────────────────────────────────────────────

function buildTrayMenu() {
  const status = discordClient.getStatus();
  const connected = status.connection === 'connected';
  const channelIds = store.get('channelIds');

  return Menu.buildFromTemplate([
    {
      label: connected ? '● Connected to Discord' : '○ Disconnected',
      enabled: false,
    },
    { type: 'separator' },
    ...channelIds.map((id, i) => ({
      label: `Channel ${i + 1}: ${id}`,
      enabled: false,
    })),
    ...(channelIds.length ? [{ type: 'separator' as const }] : []),
    { label: 'Settings…', click: showWindow },
    { type: 'separator' as const },
    { label: 'Quit', click: () => app.quit() },
  ]);
}

function refreshTray() {
  if (tray) tray.setContextMenu(buildTrayMenu());
}

function createTray() {
  const icon = getTrayIcon();
  tray = new Tray(icon);
  tray.setToolTip('GP Discord Switcher');
  tray.setContextMenu(buildTrayMenu());
  tray.on('double-click', showWindow);
}

/** Minimal template icon for the macOS menu bar */
function getTrayIcon(): Electron.NativeImage {
  const png16 = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAYAAAAf8/9hAAAABmJLR0QA/wD/AP+gvaeTAAAA' +
    'AAAASUVORK5CYII=',
    'base64',
  );
  const img = nativeImage.createFromBuffer(png16, { width: 16, height: 16 });
  img.setTemplateImage(true);
  return img;
}

// ─── IPC Handlers ─────────────────────────────────────────────────────────────

function setupIpc() {
  ipcMain.handle('settings:get', () => store.store);

  ipcMain.handle('settings:save', (_e: Electron.IpcMainInvokeEvent, partial: Partial<AppSettings>) => {
    const needsShortcutReset = 'hotkeyNext' in partial || 'hotkeyPrev' in partial;

    for (const [key, value] of Object.entries(partial) as [keyof AppSettings, AppSettings[keyof AppSettings]][]) {
      store.set(key, value as AppSettings[typeof key]);
    }

    if (needsShortcutReset) reregisterShortcuts();
    refreshTray();
  });

  // Connect uses build-time credentials — no arguments needed from renderer
  ipcMain.handle('discord:connect', async () => {
    if (!CLIENT_ID) throw new Error('CLIENT_ID is not set. Rebuild the app with a valid .env file.');
    await discordClient.connect(CLIENT_ID, CLIENT_SECRET);
    refreshTray();
  });

  ipcMain.handle('discord:disconnect', async () => {
    await discordClient.disconnect();
    refreshTray();
  });

  ipcMain.handle('discord:getGuilds', () => discordClient.getGuilds());

  ipcMain.handle('discord:getVoiceChannels', (_e: Electron.IpcMainInvokeEvent, guildId: string) =>
    discordClient.getVoiceChannels(guildId),
  );

  ipcMain.handle('discord:getStatus', () => discordClient.getStatus());
}

function setupStatusPush() {
  discordClient.onStatus((status) => {
    mainWindow?.webContents.send('discord:statusChange', status);
    refreshTray();
  });
}

// ─── App lifecycle ────────────────────────────────────────────────────────────

app.whenReady().then(() => {
  nativeTheme.themeSource = 'dark';

  createTray();
  createWindow();
  setupIpc();
  setupStatusPush();
  registerShortcuts();

  // Auto-connect on every launch
  if (CLIENT_ID) {
    discordClient.connect(CLIENT_ID, CLIENT_SECRET).catch(console.error);
  }
});

app.on('window-all-closed', () => {
  // Keep alive in the system tray
});

app.on('will-quit', () => {
  unregisterShortcuts();
});

app.on('activate', () => {
  showWindow();
});
