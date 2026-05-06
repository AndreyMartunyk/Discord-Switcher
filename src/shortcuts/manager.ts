import { globalShortcut } from 'electron';
import { store } from '../store';
import { discordClient } from '../discord/client';

const ACTIONS = ['next', 'prev'] as const;
type Action = (typeof ACTIONS)[number];

async function switchChannel(direction: Action) {
  if (!discordClient.isConnected) return;

  const channelIds = store.get('channelIds');
  if (channelIds.length === 0) return;

  let currentId: string | null = null;
  try {
    currentId = await discordClient.getCurrentChannelId();
  } catch {
    // not in a channel — jump to first/last
  }

  const currentIndex = currentId ? channelIds.indexOf(currentId) : -1;
  let nextIndex: number;

  if (direction === 'next') {
    nextIndex = currentIndex < channelIds.length - 1 ? currentIndex + 1 : 0;
  } else {
    nextIndex = currentIndex > 0 ? currentIndex - 1 : channelIds.length - 1;
  }

  const targetId = channelIds[nextIndex];
  if (targetId) {
    await discordClient.selectVoiceChannel(targetId);
  }

}

export function registerShortcuts() {
  unregisterShortcuts();

  const next = store.get('hotkeyNext');
  const prev = store.get('hotkeyPrev');

  if (next) {
    const ok = globalShortcut.register(next, () => switchChannel('next').catch(console.error));
    if (!ok) console.warn(`[shortcuts] Failed to register hotkey: ${next}`);
  }

  if (prev) {
    const ok = globalShortcut.register(prev, () => switchChannel('prev').catch(console.error));
    if (!ok) console.warn(`[shortcuts] Failed to register hotkey: ${prev}`);
  }
}

export function unregisterShortcuts() {
  const next = store.get('hotkeyNext');
  const prev = store.get('hotkeyPrev');
  if (next) globalShortcut.unregister(next);
  if (prev) globalShortcut.unregister(prev);
}

export function reregisterShortcuts() {
  registerShortcuts();
}
