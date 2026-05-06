export type Language = 'en' | 'uk';

export interface AppSettings {
  guildId: string;
  hotkeyNext: string;
  hotkeyPrev: string;
  /** Ordered list of voice channel IDs to cycle through */
  channelIds: string[];
  language: Language;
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
}
