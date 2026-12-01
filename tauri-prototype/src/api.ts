import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { AppStateDto, GuildInfo, HotkeyReport, MonitorInfo, Settings, Snapshot, VoiceChannelInfo } from './types';

export const api = {
  getState: () => invoke<AppStateDto>('get_app_state'),
  saveSettings: (settings: Settings) => invoke<HotkeyReport[]>('save_settings', { settings }),
  listGuilds: () => invoke<GuildInfo[]>('list_guilds'),
  listVoiceChannels: (guildId: string) => invoke<VoiceChannelInfo[]>('list_voice_channels', { guildId }),
  switchChannel: (channelId: string) => invoke<void>('switch_channel', { channelId }),
  leaveChannel: () => invoke<void>('leave_channel'),
  readLogTail: (lines: number) => invoke<string>('read_log_tail', { lines }),
  listMonitors: () => invoke<MonitorInfo[]>('list_monitors'),
  overlayEditStart: () => invoke<void>('overlay_edit_start'),
  overlayEditFinish: (save: boolean) => invoke<void>('overlay_edit_finish', { save }),
  overlayEditReset: () => invoke<void>('overlay_edit_reset'),
  overlayNudge: (dx: number, dy: number) => invoke<void>('overlay_edit_nudge', { dx, dy }),
  overlayDrag: () => invoke<void>('overlay_edit_drag'),
  overlayResize: (direction: string) => invoke<void>('overlay_edit_resize', { direction }),
  setHotkeysPaused: (paused: boolean) => invoke<void>('set_hotkeys_paused', { paused }),
};

export const events = {
  onSnapshot: (cb: (s: Snapshot) => void): Promise<UnlistenFn> => listen<Snapshot>('snapshot', (e) => cb(e.payload)),
  onSettings: (cb: (s: Settings) => void): Promise<UnlistenFn> => listen<Settings>('settings', (e) => cb(e.payload)),
  onHotkeys: (cb: (r: HotkeyReport[]) => void): Promise<UnlistenFn> => listen<HotkeyReport[]>('hotkeys', (e) => cb(e.payload)),
  onOverlayEdit: (cb: (active: boolean) => void): Promise<UnlistenFn> => listen<boolean>('overlay-edit', (e) => cb(e.payload)),
  onNotice: (cb: (n: { level: string; message: string }) => void): Promise<UnlistenFn> =>
    listen<{ level: string; message: string }>('notice', (e) => cb(e.payload)),
};
