// Mirrors the serde shapes in src-tauri/src/settings.rs and crates/discord-ipc/src/model.rs.

export type Link =
  | { kind: 'waiting_for_discord' }
  | { kind: 'connecting' }
  | { kind: 'awaiting_approval' }
  | { kind: 'ready' }
  | { kind: 'error'; message: string };

export interface Participant {
  id: string;
  name: string;
  username: string;
  avatar: string | null;
  muted: boolean;
  deafened: boolean;
  bot: boolean;
}

export interface Snapshot {
  link: Link;
  user: { id: string; username: string } | null;
  channel: { id: string; guild_id: string | null; name: string | null } | null;
  participants: Participant[];
  speaking: string[];
  /** Users sharing their screen (needs the bot, see README). */
  streaming: string[];
}

export type Action =
  | { type: 'next' }
  | { type: 'prev' }
  | { type: 'channel'; channel_id: string }
  | { type: 'leave' }
  | { type: 'toggle_overlay_edit' };

export interface Binding {
  accelerator: string;
  action: Action;
}

export type Position = 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';
export type Visibility = 'always' | 'in-voice' | 'on-activity';

export interface Bounds {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface MonitorInfo {
  name: string;
  index: number;
  width: number;
  height: number;
  primary: boolean;
}

export interface OverlaySettings {
  enabled: boolean;
  position: Position;
  monitor: string | null;
  bounds: Bounds | null;
  /** Zoom of the whole card; width and height follow the content × zoom. */
  scale: number;
  opacity: number;
  visibility: Visibility;
  hide_after_secs: number;
  show_channel: boolean;
  show_participants: boolean;
  max_participants: number;
  show_avatars: boolean;
}

export interface Settings {
  guild_id: string;
  channel_ids: string[];
  channel_names: Record<string, string>;
  channel_colors: Record<string, string>;
  bindings: Binding[];
  overlay: OverlaySettings;
  launch_at_startup: boolean;
  auto_update_check: boolean;
  language: string;
}

export type UpdateStatus =
  | { kind: 'idle' }
  | { kind: 'checking' }
  | { kind: 'up_to_date' }
  | { kind: 'available'; version: string; notes: string | null }
  | { kind: 'downloading'; percent: number }
  | { kind: 'installing' }
  | { kind: 'error'; message: string };

export interface HotkeyReport {
  accelerator: string;
  ok: boolean;
  error: string | null;
}

export interface AppStateDto {
  snapshot: Snapshot;
  settings: Settings;
  hotkeys: HotkeyReport[];
  version: string;
  log_dir: string;
  client_id_configured: boolean;
  overlay_editing: boolean;
  update: UpdateStatus;
}

export interface GuildInfo {
  id: string;
  name: string;
  icon_url: string | null;
}

export interface VoiceChannelInfo {
  id: string;
  name: string;
  position: number;
}
