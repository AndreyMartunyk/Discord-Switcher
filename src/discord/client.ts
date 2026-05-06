import RPC from 'discord-rpc';
import type { Guild, VoiceChannel, StatusUpdate, ConnectionStatus } from '../shared/types';

type StatusListener = (status: StatusUpdate) => void;

class DiscordRpcClient {
  private client: RPC.Client | null = null;
  private status: StatusUpdate = { connection: 'disconnected' };
  private listeners: StatusListener[] = [];

  private emit(update: Partial<StatusUpdate>) {
    this.status = { ...this.status, ...update };
    this.listeners.forEach((fn) => fn(this.status));
  }

  onStatus(fn: StatusListener) {
    this.listeners.push(fn);
    return () => {
      this.listeners = this.listeners.filter((l) => l !== fn);
    };
  }

  getStatus(): StatusUpdate {
    return this.status;
  }

  get isConnected(): boolean {
    return this.status.connection === 'connected';
  }

  async connect(clientId: string, clientSecret: string): Promise<void> {
    if (this.client) {
      await this.disconnect();
    }

    this.emit({ connection: 'connecting', error: undefined });

    RPC.register(clientId);
    const client = new RPC.Client({ transport: 'ipc' });
    this.client = client;

    client.on('ready', () => {
      this.emit({ connection: 'connected', error: undefined });
    });

    client.on('disconnected' as Parameters<typeof client.on>[0], () => {
      this.emit({ connection: 'disconnected' });
      this.client = null;
    });

    try {
      await client.login({
        clientId,
        clientSecret,
        scopes: ['rpc'],
        redirectUri: 'http://localhost',
      });
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      this.emit({ connection: 'error', error: message });
      this.client = null;
      throw err;
    }
  }

  async disconnect(): Promise<void> {
    if (this.client) {
      try {
        await (this.client as RPC.Client & { destroy?: () => Promise<void> }).destroy?.();
      } catch {
        // ignore
      }
      this.client = null;
    }
    this.emit({ connection: 'disconnected', error: undefined });
  }

  async getGuilds(): Promise<Guild[]> {
    this.assertConnected();
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const result = await this.client!.getGuilds() as any;
    // The RPC response wraps the array: { guilds: [...] }
    const list: { id: string; name: string; icon_url?: string }[] =
      Array.isArray(result) ? result : (result?.guilds ?? []);
    return list.map((g) => ({
      id: g.id,
      name: g.name,
      icon: g.icon_url ?? null,
    }));
  }

  async getVoiceChannels(guildId: string): Promise<VoiceChannel[]> {
    this.assertConnected();
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const result = await this.client!.getChannels(guildId) as any;
    // The RPC response wraps the array: { channels: [...] }
    const list: { type: number; id: string; name: string; position?: number }[] =
      Array.isArray(result) ? result : (result?.channels ?? []);
    return list
      .filter((c) => c.type === 2)
      .map((c) => ({
        id: c.id,
        name: c.name,
        position: c.position ?? 0,
      }))
      .sort((a: VoiceChannel, b: VoiceChannel) => a.position - b.position);
  }

  async selectVoiceChannel(channelId: string): Promise<void> {
    this.assertConnected();
    await this.client!.selectVoiceChannel(channelId, { force: true });
    this.emit({ currentChannelId: channelId });
  }

  async getCurrentChannelId(): Promise<string | null> {
    this.assertConnected();
    // getSelectedVoiceChannel is present at runtime but missing in older type defs
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const channel = await (this.client as any).request('GET_SELECTED_VOICE_CHANNEL', {});
    return (channel as { id?: string } | null)?.id ?? null;
  }

  private assertConnected() {
    if (!this.client || !this.isConnected) {
      throw new Error('Discord RPC not connected');
    }
  }
}

export const discordClient = new DiscordRpcClient();
