import { app, BrowserWindow, Tray, Menu, nativeImage, ipcMain, nativeTheme, screen } from 'electron';
import path from 'node:path';
import started from 'electron-squirrel-startup';
import { store } from './store';
import { discordClient } from './discord/client';
import { registerShortcuts, unregisterShortcuts, reregisterShortcuts } from './shortcuts/manager';
import type { AppSettings, OverlayPosition } from './shared/types';

if (started) app.quit();

const CLIENT_ID: string = __DISCORD_CLIENT_ID__;
const CLIENT_SECRET: string = __DISCORD_CLIENT_SECRET__;

let mainWindow: BrowserWindow | null = null;
let overlayWindow: BrowserWindow | null = null;
let tray: Tray | null = null;

// ─── Channel name resolvers (wired to store) ──────────────────────────────────

/** Map channel IDs stored in settings to names via a runtime cache */
const channelNameCache = new Map<string, string>();

discordClient.resolveChannelName = (id) => channelNameCache.get(id);

discordClient.getAdjacentChannelNames = (currentId) => {
  const ids = store.get('channelIds');
  const i = ids.indexOf(currentId);
  if (i === -1) return { prev: null, next: null };
  const prevId = i > 0 ? ids[i - 1] : ids[ids.length - 1];
  const nextId = i < ids.length - 1 ? ids[i + 1] : ids[0];
  return {
    prev: prevId ? (channelNameCache.get(prevId) ?? null) : null,
    next: nextId ? (channelNameCache.get(nextId) ?? null) : null,
  };
};

// ─── Settings window ──────────────────────────────────────────────────────────

function createWindow() {
  mainWindow = new BrowserWindow({
    width: 520,
    height: 680,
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

  mainWindow.on('closed', () => { mainWindow = null; });
}

function showWindow() {
  if (!mainWindow) createWindow();
  else { mainWindow.show(); mainWindow.focus(); }
}

// ─── Overlay window ───────────────────────────────────────────────────────────

function getOverlayBounds(position: OverlayPosition, width = 280, height = 52): Electron.Rectangle {
  const { workArea } = screen.getPrimaryDisplay();
  const pad = 16;
  const positions: Record<OverlayPosition, { x: number; y: number }> = {
    'top-left':     { x: workArea.x + pad,                      y: workArea.y + pad },
    'top-right':    { x: workArea.x + workArea.width - width - pad, y: workArea.y + pad },
    'bottom-left':  { x: workArea.x + pad,                      y: workArea.y + workArea.height - height - pad },
    'bottom-right': { x: workArea.x + workArea.width - width - pad, y: workArea.y + workArea.height - height - pad },
  };
  return { ...positions[position], width, height };
}

function createOverlay() {
  const position = store.get('overlayPosition');
  const bounds = getOverlayBounds(position);

  overlayWindow = new BrowserWindow({
    ...bounds,
    transparent: true,
    backgroundColor: '#00000000',
    frame: false,
    resizable: false,
    skipTaskbar: true,
    hasShadow: false,
    focusable: false,
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
    },
  });

  overlayWindow.setAlwaysOnTop(true, 'screen-saver');
  overlayWindow.setVisibleOnAllWorkspaces(true, { visibleOnFullScreen: true });
  overlayWindow.setIgnoreMouseEvents(true);

  const overlayUrl = MAIN_WINDOW_VITE_DEV_SERVER_URL
    ? `${MAIN_WINDOW_VITE_DEV_SERVER_URL}?view=overlay`
    : `file://${path.join(__dirname, `../renderer/${MAIN_WINDOW_VITE_NAME}/index.html`)}?view=overlay`;

  overlayWindow.loadURL(overlayUrl);

  // Start hidden — shown by setupStatusPush when Discord connects
  overlayWindow.hide();

  overlayWindow.on('closed', () => { overlayWindow = null; });
}

function updateOverlayPosition() {
  if (!overlayWindow) return;
  const position = store.get('overlayPosition');
  const bounds = getOverlayBounds(position);
  overlayWindow.setBounds(bounds);
}

function setOverlayVisible(visible: boolean) {
  if (!overlayWindow) return;
  if (visible) overlayWindow.showInactive();
  else overlayWindow.hide();
}

// ─── Tray ─────────────────────────────────────────────────────────────────────

function buildTrayMenu() {
  const connected = discordClient.getStatus().connection === 'connected';
  const currentName = discordClient.getStatus().currentChannelName;

  return Menu.buildFromTemplate([
    { label: connected ? '● Connected to Discord' : '○ Disconnected', enabled: false },
    ...(currentName ? [{ label: `🔊 ${currentName}`, enabled: false }] : []),
    { type: 'separator' },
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

function getTrayIcon(): Electron.NativeImage {
  // In production, extraResource files land in process.resourcesPath
  // In dev, they live in the project root assets folder
  const iconPath = app.isPackaged
    ? path.join(process.resourcesPath, 'tray-icon-32.png')
    : path.join(__dirname, '../../assets/tray-icon-32.png');

  const img = nativeImage.createFromPath(iconPath);
  if (!img.isEmpty()) {
    // On macOS, template mode renders in menu-bar style (auto dark/light)
    if (process.platform === 'darwin') img.setTemplateImage(true);
    return img;
  }

  // Fallback: tiny transparent placeholder so app doesn't crash
  const fallback = nativeImage.createFromBuffer(
    Buffer.from('iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAYAAAAf8/9hAAAABmJLR0QA/wD/AP+gvaeTAAAADUlEQVQ4y2NgYGBgAAAABQABXvMqGgAAAABJRU5ErkJggg==', 'base64'),
    { width: 16, height: 16 },
  );
  return fallback;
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
    if ('launchAtStartup' in partial) applyStartupSetting(!!partial.launchAtStartup);
    if ('overlayEnabled' in partial) setOverlayVisible(!!partial.overlayEnabled);
    if ('overlayPosition' in partial) updateOverlayPosition();

    // Rebuild channel name cache when channelIds change
    if ('channelIds' in partial) channelNameCache.clear();

    // Push updated settings to both windows so they can react immediately
    const updatedSettings = store.store;
    mainWindow?.webContents.send('settings:updated', updatedSettings);
    overlayWindow?.webContents.send('settings:updated', updatedSettings);

    refreshTray();
  });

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

  ipcMain.handle('discord:getVoiceChannels', async (_e: Electron.IpcMainInvokeEvent, guildId: string) => {
    const channels = await discordClient.getVoiceChannels(guildId);
    // Populate name cache
    for (const ch of channels) channelNameCache.set(ch.id, ch.name);
    return channels;
  });

  ipcMain.handle('discord:getStatus', () => discordClient.getStatus());
}

function setupStatusPush() {
  discordClient.onStatus((status) => {
    mainWindow?.webContents.send('discord:statusChange', status);
    overlayWindow?.webContents.send('discord:statusChange', status);

    // Show overlay whenever Discord is connected (and overlay is enabled)
    if (store.get('overlayEnabled')) {
      setOverlayVisible(status.connection === 'connected');
    }

    refreshTray();
  });
}

// ─── App lifecycle ────────────────────────────────────────────────────────────

function applyStartupSetting(enabled: boolean) {
  app.setLoginItemSettings({
    openAtLogin: enabled,
    openAsHidden: true, // start silently in tray, no window popup
  });
}

app.whenReady().then(() => {
  nativeTheme.themeSource = 'dark';

  // Sync startup setting in case it was changed while app was closed
  applyStartupSetting(store.get('launchAtStartup'));

  createTray();
  createWindow();
  createOverlay();
  setupIpc();
  setupStatusPush();

  registerShortcuts();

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
