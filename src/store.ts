import Store from 'electron-store';
import type { AppSettings } from './shared/types';

const defaults: AppSettings = {
  guildId: '',
  hotkeyNext: 'Alt+Right',
  hotkeyPrev: 'Alt+Left',
  channelIds: [],
  language: 'en',
};

export const store = new Store<AppSettings>({
  name: 'settings',
  defaults,
});
