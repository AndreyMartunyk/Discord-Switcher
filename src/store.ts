import Store from 'electron-store';
import type { AppSettings } from './shared/types';

const defaults: AppSettings = {
  guildId: '',
  hotkeyNext: 'Ctrl+Right',
  hotkeyPrev: 'Ctrl+Left',
  hotkeyOverlay: 'Ctrl+Down',
  channelIds: [],
  channelColors: {},
  language: 'en',
  launchAtStartup: false,
  overlayEnabled: true,
  overlayPosition: 'bottom-right',
  overlayOpacity: 0.9,
};

export const store = new Store<AppSettings>({
  name: 'settings',
  defaults,
});

/** Separate store for sensitive auth data (encrypted on macOS via Keychain) */
export const authStore = new Store<{ accessToken: string }>({
  name: 'auth',
  encryptionKey: 'gp-discord-auth',
});
