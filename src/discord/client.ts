import RPC from 'discord-rpc';
import type { Guild, VoiceChannel, StatusUpdate, ConnectionStatus } from '../shared/types';
import { authStore } from '../store';

type StatusListener = (status: StatusUpdate) => void;
type ChannelNameResolver = (channelId: string) => string | undefined;

class DiscordRpcClient {
  private client: RPC.Client | null = null;
  private status: StatusUpdate = { connection: 'disconnected' };
  private listeners: StatusListener[] = [];
  /** Local name cache — avoids repeated GET_CHANNEL requests for the same ID */
  private nameCache = new Map<string, string>();
  /** Tracks the latest switch request to discard stale async responses */
  private switchSeq = 0;

  /** Injected by main.ts so the client can resolve IDs → names */
  resolveChannelName: ChannelNameResolver = () => undefined;
  getAdjacentChannelNames: (currentId: string) => { prev: string | null; next: string | null } =
    () => ({ prev: null, next: null });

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
    if (this.client) await this.disconnect();

    this.emit({ connection: 'connecting', error: undefined });

    RPC.register(clientId);
    const client = new RPC.Client({ transport: 'ipc' });
    this.client = client;

    client.on('ready', () => {
      this.emit({ connection: 'connected', error: undefined });
      this.subscribeToVoiceEvents().catch(console.error);
    });

    client.on('disconnected' as Parameters<typeof client.on>[0], () => {
      this.emit({ connection: 'disconnected', currentChannelId: null, currentChannelName: null });
      this.client = null;
    });

    try {
      await this.loginWithTokenFallback(client, clientId, clientSecret);
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      this.emit({ connection: 'error', error: message });
      this.client = null;
      throw err;
    }
  }

  /** Fetch channel name — checks local cache first, then Discord RPC */
  private async fetchChannelName(channelId: string): Promise<string | null> {
    // 1. Local cache (fastest)
    if (this.nameCache.has(channelId)) return this.nameCache.get(channelId)!;

    // 2. External resolver (store-provided map)
    const stored = this.resolveChannelName(channelId);
    if (stored) { this.nameCache.set(channelId, stored); return stored; }

    // 3. Ask Discord RPC
    try {
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      const ch = await (this.client as any).request('GET_CHANNEL', { channel_id: channelId });
      const name = (ch as { name?: string } | null)?.name ?? null;
      if (name) this.nameCache.set(channelId, name);
      return name;
    } catch {
      return null;
    }
  }

  private buildChannelUpdate(channelId: string | null, channelName: string | null): Partial<StatusUpdate> {
    const adjacent = channelId
      ? this.getAdjacentChannelNames(channelId)
      : { prev: null, next: null };
    return {
      currentChannelId: channelId,
      currentChannelName: channelName,
      prevChannelName: adjacent.prev,
      nextChannelName: adjacent.next,
    };
  }

  /** Subscribe to VOICE_CHANNEL_SELECT and seed current channel state */
  private async subscribeToVoiceEvents() {
    if (!this.client) return;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const rpc = this.client as any;

    // Step 1: subscribe — discord-rpc emits events via client.on() after subscribe()
    try {
      await rpc.subscribe('VOICE_CHANNEL_SELECT', {});
      rpc.on('VOICE_CHANNEL_SELECT', (data: { channel_id: string | null }) => {
        const id = data?.channel_id ?? null;
        const seq = ++this.switchSeq;

        if (id) {
          this.fetchChannelName(id).then((name) => {
            // Discard if a newer switch already happened
            if (seq !== this.switchSeq) return;
            this.emit(this.buildChannelUpdate(id, name));
          }).catch(() => {
            if (seq !== this.switchSeq) return;
            this.emit(this.buildChannelUpdate(id, this.resolveChannelName(id) ?? null));
          });
        } else {
          this.switchSeq++;
          this.emit(this.buildChannelUpdate(null, null));
        }
      });
    } catch (err) {
      console.warn('[discord] VOICE_CHANNEL_SELECT subscription failed:', err);
    }

    // Step 2: seed — check which channel the user is already in right now
    try {
      const currentId = await this.getCurrentChannelId();
      if (currentId) {
        const name = await this.fetchChannelName(currentId);
        this.emit(this.buildChannelUpdate(currentId, name));
      }
    } catch (err) {
      console.warn('[discord] Could not get current channel on connect:', err);
    }
  }

  /** Try saved token first; fall back to full OAuth if expired/missing */
  private async loginWithTokenFallback(
    client: RPC.Client,
    clientId: string,
    clientSecret: string,
  ): Promise<void> {
    const savedToken = authStore.get('accessToken', '');

    if (savedToken) {
      try {
        await client.login({
          clientId,
          accessToken: savedToken,
          scopes: ['rpc'],       // required so discord-rpc calls AUTHENTICATE
          redirectUri: 'http://localhost',
        });
        // Token still valid — done, no dialog shown to the user
        return;
      } catch {
        // Token expired or invalid — clear it and do full auth below
        authStore.delete('accessToken');
      }
    }

    // Full OAuth flow (shows Discord authorization dialog once)
    await client.login({
      clientId,
      clientSecret,
      scopes: ['rpc'],
      redirectUri: 'http://localhost',
    });

    // Save the fresh token for next launch
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const token: string | undefined = (client as any).accessToken;
    if (token) authStore.set('accessToken', token);
  }

  async disconnect(): Promise<void> {
    if (this.client) {
      try {
        await (this.client as RPC.Client & { destroy?: () => Promise<void> }).destroy?.();
      } catch { /* ignore */ }
      this.client = null;
    }
    this.nameCache.clear();
    this.switchSeq++;
    this.emit({ connection: 'disconnected', error: undefined, currentChannelId: null, currentChannelName: null });
  }

  async getGuilds(): Promise<Guild[]> {
    this.assertConnected();
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const result = await this.client!.getGuilds() as any;
    const list: { id: string; name: string; icon_url?: string }[] =
      Array.isArray(result) ? result : (result?.guilds ?? []);
    return list.map((g) => ({ id: g.id, name: g.name, icon: g.icon_url ?? null }));
  }

  async getVoiceChannels(guildId: string): Promise<VoiceChannel[]> {
    this.assertConnected();
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const result = await this.client!.getChannels(guildId) as any;
    const list: { type: number; id: string; name: string; position?: number }[] =
      Array.isArray(result) ? result : (result?.channels ?? []);
    return list
      .filter((c) => c.type === 2)
      .map((c) => ({ id: c.id, name: c.name, position: c.position ?? 0 }))
      .sort((a, b) => a.position - b.position);
  }

  async selectVoiceChannel(channelId: string): Promise<void> {
    this.assertConnected();
    await this.client!.selectVoiceChannel(channelId, { force: true });
    // VOICE_CHANNEL_SELECT event will fire and update status with correct name
    // Optimistically set the ID immediately so the overlay responds fast
    const seq = ++this.switchSeq;
    this.fetchChannelName(channelId).then((name) => {
      if (seq !== this.switchSeq) return;
      this.emit(this.buildChannelUpdate(channelId, name));
    }).catch(() => {
      if (seq !== this.switchSeq) return;
      this.emit(this.buildChannelUpdate(channelId, this.resolveChannelName(channelId) ?? null));
    });
  }

  async getCurrentChannelId(): Promise<string | null> {
    this.assertConnected();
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
