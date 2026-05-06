import Store from 'electron-store';
import type { AppSettings } from './shared/types';

const defaults: AppSettings = {
  guildId: '',
  hotkeyNext: 'Alt+Right',
  hotkeyPrev: 'Alt+Left',
  channelIds: [],
  channelColors: {},
  language: 'en',
  overlayEnabled: true,
  overlayPosition: 'bottom-right',
  overlayOpacity: 0.9,
};

export const store = new Store<AppSettings>({
  name: 'settings',
  defaults,
});
