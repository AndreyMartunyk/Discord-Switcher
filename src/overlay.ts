import './overlay.css';
import { api, events, installErrorLogging, jsLog } from './api';
import { setLang, t } from './i18n';
import type { Participant, Position, Settings, Snapshot } from './types';

installErrorLogging('overlay');

const SPEAKER_ICON =
  '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02z"/></svg>';

const MIC_OFF =
  '<svg class="flag" viewBox="0 0 24 24" fill="currentColor"><path d="M19 11h-1.7c0 .74-.16 1.43-.43 2.05l1.23 1.23c.56-.98.9-2.09.9-3.28zm-4.02.17c0-.06.02-.11.02-.17V5c0-1.66-1.34-3-3-3S9 3.34 9 5v.18l5.98 5.99zM4.27 3L3 4.27l6.01 6.01V11c0 1.66 1.33 3 2.99 3 .22 0 .44-.03.65-.08l1.66 1.66c-.71.33-1.5.52-2.31.52-2.76 0-5.3-2.1-5.3-5.1H5c0 3.41 2.72 6.23 6 6.72V21h2v-3.28c.91-.13 1.77-.45 2.54-.9L19.73 21 21 19.73 4.27 3z"/></svg>';
const DEAF =
  '<svg class="flag" viewBox="0 0 24 24" fill="currentColor"><path d="M4.27 3L3 4.27 7.73 9H3v6h4l5 5v-6.73l4.25 4.25c-.67.52-1.42.93-2.25 1.18v2.06c1.38-.31 2.63-.95 3.69-1.81L19.73 21 21 19.73l-9-9L4.27 3zM12 4L9.91 6.09 12 8.18V4z"/></svg>';
/** Red "live" dot shown next to someone who is sharing their screen. */
const LIVE_DOT = '<span class="live"></span>';

let snapshot: Snapshot | null = null;
let editing = false;
/** While editing: the corner the content will be anchored to if saved right now (from the backend). */
let editAnchor: Position | null = null;
/** Zoom of the whole card. Saved in the settings; changed by dragging the handles in edit mode. */
let zoom = 1;
/** Unscaled layout size of the card, measured after each render (the window is this × zoom). */
let naturalW = 1;
/** While dragging a handle: which edge must stay put (left handle → the right edge). Otherwise automatic. */
let fitKeepRight: boolean | null = null;
let settings: Settings | null = null;
let hideTimer: number | undefined;
/** Until when (ms epoch) the "on-activity" mode keeps the card visible. */
let visibleUntil = 0;

const root = document.getElementById('root') as HTMLElement;

const MIN_ZOOM = 0.5;
const MAX_ZOOM = 3;
/** Room around the card while editing (must match geometry.rs). */
const MARGIN_X = 14;
const MARGIN_V = 48;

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
  streaming: ['1'],
};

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
  if (prev.streaming.join() !== next.streaming.join()) return true;
  return next.participants.some((p) => {
    const b = before.get(p.id);
    return !b || b.muted !== p.muted || b.deafened !== p.deafened;
  });
}

/** Frame, handles and toolbar for edit mode, positioned around the card (never over its text). */
function editLayerHtml(w: number, cardH: number): string {
  // The toolbar goes on the side that has room: the one facing the middle of the screen.
  const bottom = !editAnchor || editAnchor.startsWith('top');
  return `<div class="edit-frame" data-drag style="left:${MARGIN_X}px;top:${MARGIN_V}px;width:${w}px;height:${cardH}px">
      <div class="handle h-w" data-resize="West"></div><div class="handle h-e" data-resize="East"></div>
      <div class="handle corner c-nw" data-resize="West"></div><div class="handle corner c-ne" data-resize="East"></div>
      <div class="handle corner c-sw" data-resize="West"></div><div class="handle corner c-se" data-resize="East"></div>
    </div>
    <div class="toolbar ${bottom ? 'at-bottom' : 'at-top'}">
      <div class="hint">${esc(t('editHint'))}</div>
      <div class="buttons">
        <button class="primary" data-edit="save">${esc(t('save'))}</button>
        <button data-edit="cancel">${esc(t('cancel'))}</button>
        <button class="danger" data-edit="reset">${esc(t('resetBtn'))}</button>
      </div>
    </div>`;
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
  root.className = editing ? 'editing' : '';
  root.style.setProperty('--mx', `${MARGIN_X}px`);
  root.style.setProperty('--mv', `${MARGIN_V}px`);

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
      const streaming = new Set(view.streaming);
      html += '<ul class="members">';
      for (const p of shown) {
        const flags = p.deafened ? DEAF : p.muted ? MIC_OFF : '';
        html += `<li class="member${speaking.has(p.id) ? ' speaking' : ''}">${avatarHtml(p, o.show_avatars)}<span class="name">${esc(p.name)}</span>${streaming.has(p.id) ? LIVE_DOT : ''}${flags}</li>`;
      }
      const extra = view.participants.length - shown.length;
      if (extra > 0) html += `<li class="more">${esc(t('moreCount', { n: extra }))}</li>`;
      html += '</ul>';
    }
  } else {
    html += `<div class="channel idle">${SPEAKER_ICON}<span>${esc(t('notInVoice'))}</span></div>`;
  }

  // The window is exactly the card (plus the editing margin). The card is as wide/high as its
  // content; `zoom` scales it. `offsetWidth/Height` are the unscaled layout sizes.
  root.innerHTML = `<div class="card${visible ? '' : ' hidden'}" style="opacity:${o.opacity};transform:scale(${zoom});${color ? `--stripe:${color}` : ''}">${html}</div>`;
  const card = root.querySelector<HTMLElement>('.card')!;
  naturalW = Math.max(1, card.offsetWidth);
  const w = Math.ceil(card.offsetWidth * zoom);
  const h = Math.ceil(card.offsetHeight * zoom);
  if (editing) root.insertAdjacentHTML('beforeend', editLayerHtml(w, h));
  reportFit(w, h);
}

let lastFit = '';
/** Tells the backend how big the card is, so the window hugs it (no empty area around it). */
function reportFit(w: number, h: number): void {
  const key = `${w}x${h}@${zoom.toFixed(3)}/${fitKeepRight}`;
  if (key === lastFit) return;
  lastFit = key;
  void api.overlayFit(w, h, fitKeepRight, zoom);
}

let renderQueued = false;
function renderSoon(): void {
  if (renderQueued) return;
  renderQueued = true;
  requestAnimationFrame(() => {
    renderQueued = false;
    render();
  });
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
  lastFit = ''; // the window size changes with the margins: always re-report
  fitKeepRight = null;
  if (!active) {
    editAnchor = null;
    zoom = settings?.overlay.scale ?? 1; // Cancel throws away an unsaved zoom
  }
  jsLog('info', `[overlay] edit mode ${active ? 'on' : 'off'}`);
  render();
  scheduleHide();
}

// Moving: the OS does the dragging (works on macOS and Windows).
root.addEventListener('mousedown', (e) => {
  if (!editing || e.button !== 0) return;
  const target = e.target as HTMLElement;
  if (target.closest('[data-edit]') || target.closest('[data-resize]')) return;
  if (target.closest('[data-drag]')) void api.overlayDrag();
});

// Resizing = zooming. Done here with pointer events, because the OS-level resize drag does not exist
// on macOS. Dragging a side scales the whole card by the ratio of the new to the old width; the window
// then follows (the backend keeps the opposite edge fixed). `screenX` is used instead of `clientX`:
// the window itself moves/grows while dragging, but screen coordinates don't.
interface ResizeDrag { fromLeft: boolean; startScreenX: number; startZoom: number; startBoxW: number; pointerId: number }
let resizing: ResizeDrag | null = null;

root.addEventListener('pointerdown', (e) => {
  if (!editing || e.button !== 0) return;
  const handle = (e.target as HTMLElement).closest<HTMLElement>('[data-resize]');
  if (!handle) return;
  e.preventDefault();
  resizing = {
    fromLeft: handle.dataset.resize === 'West',
    startScreenX: e.screenX,
    startZoom: zoom,
    startBoxW: Math.max(1, naturalW * zoom),
    pointerId: e.pointerId,
  };
  fitKeepRight = resizing.fromLeft;
  try {
    // Keep receiving moves even when the cursor leaves the window. The handle elements are re-created on
    // every render, so capture on the persistent root instead.
    root.setPointerCapture(e.pointerId);
  } catch {
    /* not fatal: events still arrive while the cursor is over the window */
  }
});

root.addEventListener('pointermove', (e) => {
  if (!resizing || e.pointerId !== resizing.pointerId) return;
  const dx = e.screenX - resizing.startScreenX;
  const boxW = Math.max(20, resizing.startBoxW + (resizing.fromLeft ? -dx : dx));
  const next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, resizing.startZoom * (boxW / resizing.startBoxW)));
  if (next !== zoom) {
    zoom = next;
    renderSoon(); // at most one render (and one backend call) per frame
  }
});

function endResize(e: PointerEvent): void {
  if (!resizing || e.pointerId !== resizing.pointerId) return;
  try { root.releasePointerCapture(e.pointerId); } catch { /* already released */ }
  resizing = null;
  // Settle with the drag's edge rule still applied: a quick release can arrive before the last queued
  // frame, and that frame must not move the edge that was supposed to stay put. Only afterwards go back
  // to automatic anchoring (the next size change will use it).
  render();
  fitKeepRight = null;
}
root.addEventListener('pointerup', endResize);
root.addEventListener('pointercancel', endResize);

root.addEventListener('click', (e) => {
  const btn = (e.target as HTMLElement).closest<HTMLElement>('[data-edit]');
  if (!btn) return;
  switch (btn.dataset.edit) {
    case 'save': void api.overlayEditFinish(true); break;
    case 'cancel': void api.overlayEditFinish(false); break;
    case 'reset':
      void api.overlayEditReset();
      zoom = 1; // Reset puts the zoom back too
      render();
      break;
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

async function main(): Promise<void> {
  const state = await api.getState();
  settings = state.settings;
  zoom = settings.overlay.scale;
  setLang(settings.language);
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
    setLang(s.language);
    if (!editing) zoom = s.overlay.scale; // while editing, the unsaved zoom is the truth
    render();
    scheduleHide();
  });
}

main().catch((e) => console.error('overlay failed to start', e));
