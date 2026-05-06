import { contextBridge, ipcRenderer } from 'electron';
import type { AppSettings, Guild, VoiceChannel, StatusUpdate } from './shared/types';

const api = {
  getSettings: (): Promise<AppSettings> =>
    ipcRenderer.invoke('settings:get'),

  saveSettings: (settings: Partial<AppSettings>): Promise<void> =>
    ipcRenderer.invoke('settings:save', settings),

  connectDiscord: (): Promise<void> =>
    ipcRenderer.invoke('discord:connect'),

  disconnectDiscord: (): Promise<void> =>
    ipcRenderer.invoke('discord:disconnect'),

  getGuilds: (): Promise<Guild[]> =>
    ipcRenderer.invoke('discord:getGuilds'),

  getVoiceChannels: (guildId: string): Promise<VoiceChannel[]> =>
    ipcRenderer.invoke('discord:getVoiceChannels', guildId),

  getStatus: (): Promise<StatusUpdate> =>
    ipcRenderer.invoke('discord:getStatus'),

  onStatusChange: (cb: (status: StatusUpdate) => void): (() => void) => {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const handler = (_: any, status: StatusUpdate) => cb(status);
    ipcRenderer.on('discord:statusChange', handler);
    return () => ipcRenderer.removeListener('discord:statusChange', handler);
  },
};

contextBridge.exposeInMainWorld('api', api);
