import './settings.css';
import { api, events, installErrorLogging, jsLog } from './api';
import { recordAccelerator } from './accelerator';
import type {
  Action, AppStateDto, GuildInfo, HotkeyReport, MonitorInfo, Position, Settings, Snapshot, Visibility, VoiceChannelInfo,
} from './types';

installErrorLogging('settings');
const app = document.getElementById('app') as HTMLElement;

let info: Pick<AppStateDto, 'version' | 'log_dir' | 'client_id_configured'>;
let snapshot: Snapshot;
let draft: Settings;
let reports: HotkeyReport[] = [];
let guilds: GuildInfo[] = [];
let channels: VoiceChannelInfo[] = [];
let monitors: MonitorInfo[] = [];
let overlayEditing = false;
let dirty = false;
let recording: number | null = null;
let recordHint = '';
let logText = '';
let toast = '';
let loadedFor = ''; // guild id whose channels are loaded

const esc = (s: string) => s.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]!);
const isReady = () => snapshot.link.kind === 'ready';

function chName(id: string): string {
  return channels.find((c) => c.id === id)?.name ?? draft.channel_names[id] ?? id;
}

function linkPill(): string {
  const l = snapshot.link;
  switch (l.kind) {
    case 'ready': return `<span class="pill ready">Connected${snapshot.user ? ` · ${esc(snapshot.user.username)}` : ''}</span>`;
    case 'waiting_for_discord': return '<span class="pill wait">Waiting for Discord…</span>';
    case 'connecting': return '<span class="pill wait">Connecting…</span>';
    case 'awaiting_approval': return '<span class="pill wait">Approve the request in Discord</span>';
    case 'error': return '<span class="pill error">Problem</span>';
  }
}

function opt(value: string, label: string, selected: boolean): string {
  return `<option value="${esc(value)}"${selected ? ' selected' : ''}>${esc(label)}</option>`;
}

// ── Sections ────────────────────────────────────────────────────────────────

function sectionStatus(): string {
  const l = snapshot.link;
  return `<section><h2>Discord</h2>
    <div class="row"><span>${linkPill()}</span>
      ${snapshot.channel ? `<span class="hint">in 🔊 ${esc(snapshot.channel.name ?? snapshot.channel.id)} · ${snapshot.participants.length} member(s)</span>` : ''}</div>
    ${l.kind === 'error' ? `<div class="err">${esc(l.message)}</div><div class="hint">Retrying automatically.</div>` : ''}
    ${l.kind === 'waiting_for_discord' ? '<div class="hint">Start Discord — the app connects by itself, nothing to click.</div>' : ''}
    ${!info.client_id_configured ? '<div class="err">This build has no Discord application ID (DISCORD_CLIENT_ID missing at build time).</div>' : ''}
  </section>`;
}

function sectionChannels(): string {
  if (!isReady()) {
    return `<section><h2>Channels</h2><div class="hint">Connect to Discord to pick channels${draft.channel_ids.length ? ' (your saved list is kept)' : ''}.</div>
      ${channelList()}</section>`;
  }
  const available = channels.filter((c) => !draft.channel_ids.includes(c.id));
  return `<section><h2>Channels</h2>
    <div class="row"><label>Server</label>
      <select data-change="guild">${opt('', '— choose a server —', !draft.guild_id)}${guilds.map((g) => opt(g.id, g.name, g.id === draft.guild_id)).join('')}</select></div>
    ${draft.guild_id ? `<div class="row"><label>Add to cycle</label>
      <select data-change="add-channel">${opt('', '— add a voice channel —', true)}${available.map((c) => opt(c.id, `🔊 ${c.name}`, false)).join('')}</select></div>` : ''}
    ${channelList()}
  </section>`;
}

function channelList(): string {
  if (draft.channel_ids.length === 0) return '<div class="hint">No channels yet. Next/Previous need at least one.</div>';
  return `<div class="list">${draft.channel_ids.map((id, i) => {
    const color = draft.channel_colors[id];
    return `<div class="item" style="${color ? `border-left-color:${color}` : ''}">
      <span class="num">${i + 1}</span><span class="grow">🔊 ${esc(chName(id))}</span>
      <input type="color" value="${color ?? '#5865f2'}" data-color="${esc(id)}" title="Overlay colour" />
      ${color ? `<button data-act="reset-color" data-id="${esc(id)}" title="Reset colour">↺</button>` : ''}
      <button data-act="go" data-id="${esc(id)}" ${isReady() ? '' : 'disabled'} title="Switch now">▶</button>
      <button data-act="up" data-i="${i}" ${i === 0 ? 'disabled' : ''}>↑</button>
      <button data-act="down" data-i="${i}" ${i === draft.channel_ids.length - 1 ? 'disabled' : ''}>↓</button>
      <button data-act="remove-channel" data-id="${esc(id)}">×</button></div>`;
  }).join('')}</div>`;
}

function actionKey(a: Action): string {
  return a.type === 'channel' ? `channel:${a.channel_id}` : a.type;
}

function sectionHotkeys(): string {
  const known = new Map<string, string>();
  for (const id of draft.channel_ids) known.set(id, chName(id));
  for (const c of channels) known.set(c.id, c.name);
  for (const b of draft.bindings) if (b.action.type === 'channel') known.set(b.action.channel_id, chName(b.action.channel_id));

  const rows = draft.bindings.map((b, i) => {
    const rep = reports.find((r) => r.accelerator === b.accelerator);
    const bad = rep && !rep.ok;
    const label = recording === i ? 'Press keys… (Esc cancels)' : b.accelerator || 'not set';
    const sel = actionKey(b.action);
    return `<div class="item"><span class="accel${recording === i ? ' rec' : ''}${bad ? ' bad' : ''}" data-act="record" data-i="${i}" style="cursor:pointer">${esc(label)}</span>
      <select data-change="action" data-i="${i}" class="grow">
        ${opt('next', 'Next channel', sel === 'next')}${opt('prev', 'Previous channel', sel === 'prev')}
        ${opt('leave', 'Leave voice', sel === 'leave')}
        ${opt('toggle_overlay_edit', 'Move/resize overlay (toggle)', sel === 'toggle_overlay_edit')}
        <optgroup label="Go to channel">${[...known].map(([id, name]) => opt(`channel:${id}`, `🔊 ${name}`, sel === `channel:${id}`)).join('')}</optgroup>
      </select>
      <button data-act="remove-binding" data-i="${i}">×</button></div>
      ${bad ? `<div class="err hint">${esc(rep!.error ?? 'failed')}</div>` : ''}`;
  }).join('');

  const add = `<div class="row"><button data-act="add-binding">+ Add shortcut</button>
    ${isReady() && channels.length ? `<select data-change="add-binding-channel"><option value="">+ shortcut for a channel…</option>${channels.map((c) => opt(c.id, `🔊 ${c.name}`, false)).join('')}</select>` : ''}</div>`;

  return `<section><h2>Shortcuts</h2>${recordHint ? `<div class="warn hint">${esc(recordHint)}</div>` : ''}
    <div class="list">${rows || '<div class="hint">No shortcuts.</div>'}</div>${add}
    <div class="hint">Click a shortcut to record a new one. Global: works while a game is focused.</div></section>`;
}

function sectionOverlay(): string {
  const o = draft.overlay;
  const positions: [Position, string][] = [['top-left', 'Top left'], ['top-right', 'Top right'], ['bottom-left', 'Bottom left'], ['bottom-right', 'Bottom right']];
  const vis: [Visibility, string][] = [['always', 'Always'], ['in-voice', 'Only while in a voice channel'], ['on-activity', 'Only when something happens']];
  const check = (key: string, label: string, val: boolean) =>
    `<div class="row"><label for="${key}">${label}</label><input type="checkbox" id="${key}" data-check="${key}" ${val ? 'checked' : ''}/></div>`;
  return `<section><h2>Overlay</h2>
    ${check('overlay.enabled', 'Show overlay', o.enabled)}
    ${o.enabled ? `
    <div class="row"><label>Placement ${o.bounds ? '<span class="hint">(custom)</span>' : ''}</label>
      <button class="primary" data-act="edit-overlay" ${overlayEditing ? 'disabled' : ''}>${overlayEditing ? 'Editing on screen…' : 'Move & resize…'}</button>
      <button data-act="reset-overlay" ${o.bounds || o.monitor ? '' : 'disabled'} title="Back to the default size and corner">Reset</button></div>
    <div class="row"><label>Snap to corner</label><select data-change="position">${positions.map(([v, l]) => opt(v, l, !o.bounds && o.position === v)).join('')}${o.bounds ? opt('', '— custom —', true) : ''}</select></div>
    ${monitors.length > 1 ? `<div class="row"><label>Monitor</label><select data-change="monitor">${opt('', 'Primary', !o.monitor)}${monitors.map((m) => opt(m.name, m.label, o.monitor === m.name)).join('')}</select></div>` : ''}
    <div class="row"><label>Visible</label><select data-change="visibility">${vis.map(([v, l]) => opt(v, l, o.visibility === v)).join('')}</select></div>
    ${o.visibility === 'on-activity' ? `<div class="row"><label>Hide after (seconds)</label><input type="number" min="1" max="60" value="${o.hide_after_secs}" data-num="overlay.hide_after_secs" style="width:70px"/></div>` : ''}
    <div class="row"><label>Opacity <span id="opacity-label">${Math.round(o.opacity * 100)}%</span></label>
      <input type="range" min="0.2" max="1" step="0.05" value="${o.opacity}" data-range="overlay.opacity"/></div>
    ${check('overlay.show_channel', 'Show channel name', o.show_channel)}
    ${check('overlay.show_participants', 'Show who is in the channel', o.show_participants)}
    ${o.show_participants ? `${check('overlay.show_avatars', 'Show avatars', o.show_avatars)}
      <div class="row"><label>Max members shown</label><input type="number" min="1" max="25" value="${o.max_participants}" data-num="overlay.max_participants" style="width:70px"/></div>` : ''}
    ` : ''}</section>`;
}

function sectionGeneral(): string {
  return `<section><h2>General</h2>
    <div class="row"><label for="launch">Start with Windows (minimised to tray)</label>
      <input type="checkbox" id="launch" data-check="launch_at_startup" ${draft.launch_at_startup ? 'checked' : ''}/></div></section>`;
}

function sectionDiagnostics(): string {
  return `<section><h2>Diagnostics</h2>
    <div class="hint">Version ${esc(info.version)} · logs: <code>${esc(info.log_dir)}</code></div>
    <div class="row"><button data-act="load-log">Show recent log</button>${logText ? '<button data-act="hide-log">Hide</button>' : ''}</div>
    ${logText ? `<pre>${esc(logText)}</pre>` : ''}</section>`;
}

function render(): void {
  const active = document.activeElement?.id;
  app.innerHTML = `<h1>GP Discord Switcher <small>v${esc(info.version)}</small></h1>
    ${sectionStatus()}${sectionChannels()}${sectionHotkeys()}${sectionOverlay()}${sectionGeneral()}${sectionDiagnostics()}
    <div class="savebar"><button class="primary" data-act="save" ${dirty ? '' : 'disabled'}>Save</button>
      <span class="hint">${dirty ? 'Unsaved changes' : 'All changes saved'}</span></div>
    ${toast ? `<div class="toast">${esc(toast)}</div>` : ''}`;
  if (active) document.getElementById(active)?.focus();
}

// ── State changes ───────────────────────────────────────────────────────────

function touch(): void {
  dirty = true;
  render();
}

function setPath(path: string, value: unknown): void {
  const [group, key] = path.split('.') as ['overlay' | string, string?];
  if (key) (draft as unknown as Record<string, Record<string, unknown>>)[group][key] = value;
  else (draft as unknown as Record<string, unknown>)[group] = value;
}

async function loadLists(): Promise<void> {
  if (!isReady()) return;
  try {
    if (guilds.length === 0) guilds = await api.listGuilds();
    if (draft.guild_id && loadedFor !== draft.guild_id) {
      channels = await api.listVoiceChannels(draft.guild_id);
      loadedFor = draft.guild_id;
    }
  } catch (e) {
    console.warn('could not load servers/channels', e);
  }
  render();
}

function parseAction(v: string): Action {
  if (v.startsWith('channel:')) return { type: 'channel', channel_id: v.slice(8) };
  return { type: v as 'next' | 'prev' | 'leave' | 'toggle_overlay_edit' };
}

async function stopRecording(): Promise<void> {
  if (recording === null) return;
  recording = null;
  window.removeEventListener('keydown', onRecordKey, true);
  await api.setHotkeysPaused(false);
}

function onRecordKey(e: KeyboardEvent): void {
  e.preventDefault();
  e.stopPropagation();
  if (e.code === 'Escape') { recordHint = ''; void stopRecording().then(render); return; }
  const r = recordAccelerator(e);
  if (r.kind === 'pending') return;
  if (r.kind === 'invalid') { recordHint = r.reason; render(); return; }
  if (recording !== null) draft.bindings[recording].accelerator = r.accelerator;
  recordHint = '';
  dirty = true;
  // Resume hotkeys *then* render, so the UI never shows a stale state.
  void stopRecording().then(render);
}

app.addEventListener('click', async (ev) => {
  const el = (ev.target as HTMLElement).closest<HTMLElement>('[data-act]');
  if (!el) return;
  const i = Number(el.dataset.i);
  const id = el.dataset.id ?? '';
  switch (el.dataset.act) {
    case 'save':
      try {
        reports = await api.saveSettings(draft);
        dirty = false;
        toast = '';
      } catch (e) { toast = String(e); setTimeout(() => { toast = ''; render(); }, 4000); }
      render();
      break;
    case 'record':
      if (recording === i) { await stopRecording(); render(); break; }
      await stopRecording();
      recording = i;
      recordHint = '';
      await api.setHotkeysPaused(true);
      window.addEventListener('keydown', onRecordKey, true);
      render();
      break;
    case 'add-binding': draft.bindings.push({ accelerator: '', action: { type: 'next' } }); touch(); break;
    case 'remove-binding': draft.bindings.splice(i, 1); touch(); break;
    case 'remove-channel': draft.channel_ids = draft.channel_ids.filter((c) => c !== id); touch(); break;
    case 'up': [draft.channel_ids[i - 1], draft.channel_ids[i]] = [draft.channel_ids[i], draft.channel_ids[i - 1]]; touch(); break;
    case 'down': [draft.channel_ids[i + 1], draft.channel_ids[i]] = [draft.channel_ids[i], draft.channel_ids[i + 1]]; touch(); break;
    case 'reset-color': delete draft.channel_colors[id]; touch(); break;
    case 'go': await api.switchChannel(id); break;
    case 'edit-overlay':
      jsLog('info', `[settings] 'Move & resize' clicked (dirty=${dirty}, editing=${overlayEditing})`);
      // The on-screen editor works on the saved settings, so persist pending changes first.
      try {
        if (dirty) { reports = await api.saveSettings(draft); dirty = false; }
        await api.overlayEditStart();
      } catch (e) { toast = String(e); jsLog('error', `[settings] could not start edit mode: ${e}`); }
      render();
      break;
    case 'reset-overlay':
      // Applied right away (no extra Save): the backend resets the saved placement and tells us.
      await api.overlayEditReset();
      break;
    case 'load-log': logText = await api.readLogTail(120); render(); break;
    case 'hide-log': logText = ''; render(); break;
  }
});

app.addEventListener('change', (ev) => {
  const el = ev.target as HTMLInputElement & HTMLSelectElement;
  const i = Number(el.dataset.i);
  if (el.dataset.change) {
    switch (el.dataset.change) {
      case 'guild':
        if (el.value !== draft.guild_id) { draft.guild_id = el.value; draft.channel_ids = []; loadedFor = ''; channels = []; void loadLists(); }
        touch(); break;
      case 'add-channel':
        if (el.value) { draft.channel_ids.push(el.value); const c = channels.find((x) => x.id === el.value); if (c) draft.channel_names[c.id] = c.name; touch(); }
        break;
      case 'action': draft.bindings[i].action = parseAction(el.value); touch(); break;
      case 'add-binding-channel':
        if (el.value) { draft.bindings.push({ accelerator: '', action: { type: 'channel', channel_id: el.value } }); touch(); }
        break;
      case 'position':
        if (el.value) { draft.overlay.position = el.value as Position; draft.overlay.bounds = null; touch(); }
        break;
      case 'monitor': draft.overlay.monitor = el.value || null; touch(); break;
      case 'visibility': draft.overlay.visibility = el.value as Visibility; touch(); break;
    }
  } else if (el.dataset.check) {
    setPath(el.dataset.check, el.checked); touch();
  } else if (el.dataset.num) {
    setPath(el.dataset.num, Number(el.value)); touch();
  } else if (el.dataset.color) {
    draft.channel_colors[el.dataset.color] = el.value; touch();
  }
});

app.addEventListener('input', (ev) => {
  const el = ev.target as HTMLInputElement;
  if (el.dataset.range) {
    setPath(el.dataset.range, Number(el.value));
    const label = document.getElementById('opacity-label');
    if (label) label.textContent = `${Math.round(Number(el.value) * 100)}%`;
    dirty = true;
  }
});

async function main(): Promise<void> {
  const s = await api.getState();
  info = { version: s.version, log_dir: s.log_dir, client_id_configured: s.client_id_configured };
  snapshot = s.snapshot;
  draft = structuredClone(s.settings);
  reports = s.hotkeys;
  overlayEditing = s.overlay_editing;
  monitors = await api.listMonitors().catch(() => []);
  render();
  void loadLists();

  await events.onSnapshot((next) => {
    const becameReady = next.link.kind === 'ready' && !isReady();
    snapshot = next;
    if (becameReady) { guilds = []; loadedFor = ''; void loadLists(); }
    if (next.link.kind !== 'ready') { loadedFor = ''; }
    if (recording === null) render();
  });
  // Placement is also changed from the on-screen editor. Take just those fields, so unsaved edits
  // elsewhere in the form are kept and a later Save can't overwrite the new position with a stale one.
  await events.onSettings((saved) => {
    draft.overlay.position = saved.overlay.position;
    draft.overlay.bounds = saved.overlay.bounds;
    draft.overlay.monitor = saved.overlay.monitor;
    Object.assign(draft.channel_names, saved.channel_names);
    if (recording === null) render();
  });
  await events.onOverlayEdit(async (active) => {
    jsLog('info', `[settings] overlay-edit event: ${active}`);
    overlayEditing = active;
    if (active) monitors = await api.listMonitors().catch(() => monitors);
    if (recording === null) render();
  });
  // Self-healing: if an event was ever missed, the "Editing on screen…" state would stick. Whenever
  // this window gets focus again, ask the backend for the truth.
  window.addEventListener('focus', () => {
    api.getState().then((st) => {
      if (st.overlay_editing !== overlayEditing) {
        jsLog('warn', `[settings] edit state out of sync (ui=${overlayEditing}, backend=${st.overlay_editing}); fixed`);
        overlayEditing = st.overlay_editing;
        if (recording === null) render();
      }
    }).catch(() => undefined);
  });
  await events.onHotkeys((r) => { reports = r; if (recording === null) render(); });
  await events.onNotice((n) => {
    toast = n.message;
    render();
    setTimeout(() => { toast = ''; render(); }, 4000);
  });
}

main().catch((e) => { app.textContent = `Failed to start the settings UI: ${e}`; });
