export type Language = 'en' | 'uk';

export type OverlayPosition = 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';

export interface AppSettings {
  guildId: string;
  hotkeyNext: string;
  hotkeyPrev: string;
  hotkeyOverlay: string;
  /** Ordered list of voice channel IDs to cycle through */
  channelIds: string[];
  /** Map of channelId → hex color (e.g. "#5865f2"). Empty string = default */
  channelColors: Record<string, string>;
  language: Language;
  launchAtStartup: boolean;
  overlayEnabled: boolean;
  overlayPosition: OverlayPosition;
  overlayOpacity: number; // 0.1 – 1.0
}

export interface Guild {
  id: string;
  name: string;
  icon: string | null;
}

export interface VoiceChannel {
  id: string;
  name: string;
  position: number;
}

export type ConnectionStatus =
  | 'disconnected'
  | 'connecting'
  | 'connected'
  | 'error';

export interface StatusUpdate {
  connection: ConnectionStatus;
  error?: string;
  currentChannelId?: string | null;
  currentChannelName?: string | null;
  prevChannelName?: string | null;
  nextChannelName?: string | null;
}

export interface IpcApi {
  getSettings: () => Promise<AppSettings>;
  saveSettings: (settings: Partial<AppSettings>) => Promise<void>;
  connectDiscord: () => Promise<void>;
  disconnectDiscord: () => Promise<void>;
  getGuilds: () => Promise<Guild[]>;
  getVoiceChannels: (guildId: string) => Promise<VoiceChannel[]>;
  getStatus: () => Promise<StatusUpdate>;
  onStatusChange: (cb: (status: StatusUpdate) => void) => () => void;
  onSettingsChange: (cb: (settings: AppSettings) => void) => () => void;
}
