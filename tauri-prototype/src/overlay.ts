import './overlay.css';
import { api, events, installErrorLogging, jsLog } from './api';
import type { Participant, Position, Settings, Snapshot } from './types';

installErrorLogging('overlay');

const SPEAKER_ICON =
  '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02z"/></svg>';

const MIC_OFF =
  '<svg class="flag" viewBox="0 0 24 24" fill="currentColor"><path d="M19 11h-1.7c0 .74-.16 1.43-.43 2.05l1.23 1.23c.56-.98.9-2.09.9-3.28zm-4.02.17c0-.06.02-.11.02-.17V5c0-1.66-1.34-3-3-3S9 3.34 9 5v.18l5.98 5.99zM4.27 3L3 4.27l6.01 6.01V11c0 1.66 1.33 3 2.99 3 .22 0 .44-.03.65-.08l1.66 1.66c-.71.33-1.5.52-2.31.52-2.76 0-5.3-2.1-5.3-5.1H5c0 3.41 2.72 6.23 6 6.72V21h2v-3.28c.91-.13 1.77-.45 2.54-.9L19.73 21 21 19.73 4.27 3z"/></svg>';
const DEAF =
  '<svg class="flag" viewBox="0 0 24 24" fill="currentColor"><path d="M4.27 3L3 4.27 7.73 9H3v6h4l5 5v-6.73l4.25 4.25c-.67.52-1.42.93-2.25 1.18v2.06c1.38-.31 2.63-.95 3.69-1.81L19.73 21 21 19.73l-9-9L4.27 3zM12 4L9.91 6.09 12 8.18V4z"/></svg>';

let snapshot: Snapshot | null = null;
let editing = false;
/** While editing: the corner the content will be anchored to if saved right now (from the backend). */
let editAnchor: Position | null = null;
let settings: Settings | null = null;
let hideTimer: number | undefined;
/** Until when (ms epoch) the "on-activity" mode keeps the card visible. */
let visibleUntil = 0;

const root = document.getElementById('root') as HTMLElement;

/** Natural width of the overlay card's layout box; the window width relative to it is the zoom. */
const BASE_W = 340;

/** What the overlay shows while it is being positioned, so it can be placed even outside voice. */
const DEMO: Snapshot = {
  link: { kind: 'ready' },
  user: null,
  channel: { id: 'demo', guild_id: null, name: 'General' },
  participants: [
    { id: '1', name: 'Alice', username: 'alice', avatar: null, muted: false, deafened: false, bot: false },
    { id: '2', name: 'Bob', username: 'bob', avatar: null, muted: true, deafened: false, bot: false },
    { id: '3', name: 'Charlie', username: 'charlie', avatar: null, muted: false, deafened: true, bot: false },
  ],
  speaking: ['1'],
};

const ORIGIN: Record<string, string> = {
  'top-left': 'top left', 'top-right': 'top right', 'bottom-left': 'bottom left', 'bottom-right': 'bottom right',
};

const HANDLES: [string, string][] = [
  ['n', 'North'], ['s', 'South'], ['e', 'East'], ['w', 'West'],
  ['ne', 'NorthEast'], ['nw', 'NorthWest'], ['se', 'SouthEast'], ['sw', 'SouthWest'],
];

function editLayerHtml(): string {
  return `<div class="edit-layer" data-drag>
    ${HANDLES.map(([c, d]) => `<div class="handle h-${c}" data-resize="${d}"></div>`).join('')}
    <div class="edit-hint">Drag to move · edges/corners to resize · arrows nudge (Shift = ×10)</div>
    <div class="edit-bar">
      <button class="primary" data-edit="save">Save</button>
      <button data-edit="cancel">Cancel</button>
      <button class="danger" data-edit="reset">Reset</button>
    </div></div>`;
}

function esc(s: string): string {
  return s.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]!);
}

function avatarHtml(p: Participant, show: boolean): string {
  if (!show) return '';
  if (p.avatar) {
    const url = `https://cdn.discordapp.com/avatars/${encodeURIComponent(p.id)}/${encodeURIComponent(p.avatar)}.png?size=64`;
    return `<img class="avatar" src="${url}" alt="" />`;
  }
  return `<div class="avatar">${esc(p.name.slice(0, 1).toUpperCase())}</div>`;
}

/** Detects things worth the user's attention (switch, someone joined/left, mute changes). */
function isActivity(prev: Snapshot | null, next: Snapshot): boolean {
  if (!prev) return true;
  if (prev.channel?.id !== next.channel?.id) return true;
  if (prev.participants.length !== next.participants.length) return true;
  const before = new Map(prev.participants.map((p) => [p.id, p]));
  return next.participants.some((p) => {
    const b = before.get(p.id);
    return !b || b.muted !== p.muted || b.deafened !== p.deafened;
  });
}

function shouldShow(): boolean {
  if (!settings || !snapshot) return false;
  if (editing) return true;
  const inVoice = !!snapshot.channel;
  switch (settings.overlay.visibility) {
    case 'always': return true;
    case 'in-voice': return inVoice;
    case 'on-activity': return inVoice && Date.now() < visibleUntil;
  }
}

function render(): void {
  if (!settings || !snapshot) return;
  const o = settings.overlay;
  const position: Position = editing && editAnchor ? editAnchor : o.position;
  root.className = `pos-${position}`;

  const view = editing ? DEMO : snapshot;
  const ch = view.channel;
  const color = ch && !editing ? settings.channel_colors[ch.id] : undefined;
  const visible = shouldShow();

  let html = '';
  if (ch) {
    if (o.show_channel) html += `<div class="channel">${SPEAKER_ICON}<span>${esc(ch.name ?? ch.id)}</span></div>`;
    if (o.show_participants) {
      const shown = view.participants.slice(0, o.max_participants);
      const speaking = new Set(view.speaking);
      html += '<ul class="members">';
      for (const p of shown) {
        const flags = p.deafened ? DEAF : p.muted ? MIC_OFF : '';
        html += `<li class="member${speaking.has(p.id) ? ' speaking' : ''}">${avatarHtml(p, o.show_avatars)}<span class="name">${esc(p.name)}</span>${flags}</li>`;
      }
      const extra = view.participants.length - shown.length;
      if (extra > 0) html += `<li class="more">+${extra} more</li>`;
      html += '</ul>';
    }
  } else {
    html += `<div class="channel idle">${SPEAKER_ICON}<span>Not in voice</span></div>`;
  }

  const zoom = Math.max(0.3, window.innerWidth / BASE_W);
  root.innerHTML =
    `<div class="card${visible ? '' : ' hidden'}" style="opacity:${o.opacity};transform:scale(${zoom});transform-origin:${ORIGIN[position]};${color ? `--accent:${color}` : ''}">${html}</div>` +
    (editing ? editLayerHtml() : '');
}

function scheduleHide(): void {
  if (hideTimer) window.clearTimeout(hideTimer);
  if (settings?.overlay.visibility !== 'on-activity') return;
  const ms = Math.max(0, visibleUntil - Date.now());
  // One timer, only while the card is showing; nothing runs otherwise.
  hideTimer = window.setTimeout(render, ms + 20);
}

function onSnapshot(next: Snapshot): void {
  if (settings && isActivity(snapshot, next)) {
    visibleUntil = Date.now() + settings.overlay.hide_after_secs * 1000;
  }
  snapshot = next;
  render();
  scheduleHide();
}

function setEditing(active: boolean): void {
  editing = active;
  if (!active) editAnchor = null;
  jsLog('info', `[overlay] edit mode ${active ? 'on' : 'off'}`);
  render();
  scheduleHide();
}

// Pointer handling for move/resize mode: the OS does the actual dragging.
root.addEventListener('mousedown', (e) => {
  if (!editing || e.button !== 0) return;
  const target = e.target as HTMLElement;
  if (target.closest('[data-edit]')) return;
  const handle = target.closest<HTMLElement>('[data-resize]');
  if (handle) void api.overlayResize(handle.dataset.resize!);
  else if (target.closest('[data-drag]')) void api.overlayDrag();
});

root.addEventListener('click', (e) => {
  const btn = (e.target as HTMLElement).closest<HTMLElement>('[data-edit]');
  if (!btn) return;
  switch (btn.dataset.edit) {
    case 'save': void api.overlayEditFinish(true); break;
    case 'cancel': void api.overlayEditFinish(false); break;
    case 'reset': void api.overlayEditReset(); break;
  }
});

window.addEventListener('keydown', (e) => {
  if (!editing) return;
  const step = e.shiftKey ? 10 : 1;
  const moves: Record<string, [number, number]> = {
    ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step],
  };
  if (moves[e.key]) { e.preventDefault(); void api.overlayNudge(...moves[e.key]); }
  else if (e.key === 'Enter') void api.overlayEditFinish(true);
  else if (e.key === 'Escape') void api.overlayEditFinish(false);
});

// The zoom follows the window width, so resizing the window scales the content.
window.addEventListener('resize', () => render());

async function main(): Promise<void> {
  const state = await api.getState();
  settings = state.settings;
  snapshot = state.snapshot;
  editing = state.overlay_editing;
  visibleUntil = Date.now() + settings.overlay.hide_after_secs * 1000;
  render();
  scheduleHide();

  await events.onSnapshot(onSnapshot);
  await events.onOverlayEdit(setEditing);
  await events.onOverlayAnchor((p) => {
    editAnchor = p;
    render();
  });
  await events.onSettings((s) => {
    settings = s;
    render();
    scheduleHide();
  });
}

main().catch((e) => console.error('overlay failed to start', e));
