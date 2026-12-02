import './settings.css';
import { api, events, installErrorLogging, jsLog } from './api';
import { recordAccelerator } from './accelerator';
import { LANGUAGES, membersText, normalizeLang, setLang, t, type Key } from './i18n';
import type {
  Action, AppStateDto, GuildInfo, HotkeyReport, MonitorInfo, Position, Settings, Snapshot, UpdateStatus, Visibility, VoiceChannelInfo,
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
let updateStatus: UpdateStatus = { kind: 'idle' };

/** Settings are grouped by how often they are needed; the first tab is what you use every day. */
type Tab = 'channels' | 'hotkeys' | 'overlay' | 'app';
let tab: Tab = 'channels';
let dirty = false;
let recording: number | null = null;
let recordHint = '';
let logText = '';
let toast = '';
let loadedFor = ''; // guild id whose channels are loaded

const esc = (s: string) => s.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]!);
/** Translated text, escaped for use inside HTML. */
const T = (key: Key, params?: Record<string, string | number>) => esc(t(key, params));
const isReady = () => snapshot.link.kind === 'ready';

function chName(id: string): string {
  return channels.find((c) => c.id === id)?.name ?? draft.channel_names[id] ?? id;
}

function linkPill(): string {
  const l = snapshot.link;
  switch (l.kind) {
    case 'ready': return `<span class="pill ready">${T('statusConnected')}${snapshot.user ? ` · ${esc(snapshot.user.username)}` : ''}</span>`;
    case 'waiting_for_discord': return `<span class="pill wait">${T('statusWaiting')}</span>`;
    case 'connecting': return `<span class="pill wait">${T('statusConnecting')}</span>`;
    case 'awaiting_approval': return `<span class="pill wait">${T('statusApprove')}</span>`;
    case 'error': return `<span class="pill error">${T('statusProblem')}</span>`;
  }
}

function opt(value: string, label: string, selected: boolean): string {
  return `<option value="${esc(value)}"${selected ? ' selected' : ''}>${esc(label)}</option>`;
}

function monitorLabel(m: MonitorInfo): string {
  return t('monitorLabel', { n: m.index + 1, w: m.width, h: m.height }) + (m.primary ? t('primarySuffix') : '');
}

// ── Sections ────────────────────────────────────────────────────────────────

function sectionLanguage(): string {
  return `<section><h2>${T('sectionLanguage')}</h2>
    <div class="row"><label for="lang">${T('languageLabel')}</label>
      <select id="lang" data-change="language">${LANGUAGES.map((l) => opt(l.code, l.label, normalizeLang(draft.language) === l.code)).join('')}</select></div></section>`;
}

function sectionStatus(): string {
  const l = snapshot.link;
  return `<section class="status">
    <div class="row"><span>${linkPill()}</span>
      ${snapshot.channel ? `<span class="hint">${T('inChannel', { name: snapshot.channel.name ?? snapshot.channel.id, count: membersText(snapshot.participants.length) })}</span>` : ''}</div>
    ${l.kind === 'error' ? `<div class="err">${esc(l.message)}</div><div class="hint">${T('errorRetrying')}</div>` : ''}
    ${l.kind === 'waiting_for_discord' ? `<div class="hint">${T('waitHint')}</div>` : ''}
    ${!info.client_id_configured ? `<div class="err">${T('noClientId')}</div>` : ''}
  </section>`;
}

function sectionChannels(): string {
  if (!isReady()) {
    return `<section><div class="hint">${T(draft.channel_ids.length ? 'connectToPickKept' : 'connectToPick')}</div>
      ${channelList()}</section>`;
  }
  const available = channels.filter((c) => !draft.channel_ids.includes(c.id));
  return `<section>
    <div class="row"><label>${T('server')}</label>
      <select data-change="guild">${opt('', t('chooseServer'), !draft.guild_id)}${guilds.map((g) => opt(g.id, g.name, g.id === draft.guild_id)).join('')}</select></div>
    ${draft.guild_id ? `<div class="row"><label>${T('addToCycle')}</label>
      <select data-change="add-channel">${opt('', t('addVoiceChannel'), true)}${available.map((c) => opt(c.id, `🔊 ${c.name}`, false)).join('')}</select></div>` : ''}
    ${channelList()}
  </section>`;
}

function channelList(): string {
  if (draft.channel_ids.length === 0) return `<div class="hint">${T('noChannels')}</div>`;
  return `<div class="list">${draft.channel_ids.map((id, i) => {
    const color = draft.channel_colors[id];
    return `<div class="item" style="${color ? `border-left-color:${color}` : ''}">
      <span class="num">${i + 1}</span><span class="grow">🔊 ${esc(chName(id))}</span>
      <input type="color" value="${color ?? '#5865f2'}" data-color="${esc(id)}" title="${T('overlayColour')}" />
      ${color ? `<button data-act="reset-color" data-id="${esc(id)}" title="${T('resetColour')}">↺</button>` : ''}
      <button data-act="go" data-id="${esc(id)}" ${isReady() ? '' : 'disabled'} title="${T('switchNow')}">▶</button>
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
    const label = recording === i ? t('pressKeys') : b.accelerator || t('notSet');
    const sel = actionKey(b.action);
    return `<div class="item"><span class="accel${recording === i ? ' rec' : ''}${bad ? ' bad' : ''}" data-act="record" data-i="${i}" style="cursor:pointer">${esc(label)}</span>
      <select data-change="action" data-i="${i}" class="grow">
        ${opt('next', t('actNext'), sel === 'next')}${opt('prev', t('actPrev'), sel === 'prev')}
        ${opt('leave', t('actLeave'), sel === 'leave')}
        ${opt('toggle_overlay_edit', t('actToggleEdit'), sel === 'toggle_overlay_edit')}
        <optgroup label="${T('goToChannel')}">${[...known].map(([id, name]) => opt(`channel:${id}`, `🔊 ${name}`, sel === `channel:${id}`)).join('')}</optgroup>
      </select>
      <button data-act="remove-binding" data-i="${i}">×</button></div>
      ${bad ? `<div class="err hint">${esc(rep!.error ?? t('failedGeneric'))}</div>` : ''}`;
  }).join('');

  const add = `<div class="row"><button data-act="add-binding">${T('addShortcut')}</button>
    ${isReady() && channels.length ? `<select data-change="add-binding-channel"><option value="">${T('shortcutForChannel')}</option>${channels.map((c) => opt(c.id, `🔊 ${c.name}`, false)).join('')}</select>` : ''}</div>`;

  return `<section>${recordHint ? `<div class="warn hint">${esc(recordHint)}</div>` : ''}
    <div class="list">${rows || `<div class="hint">${T('noShortcuts')}</div>`}</div>${add}
    <div class="hint">${T('shortcutsHint')}</div></section>`;
}

function sectionOverlay(): string {
  const o = draft.overlay;
  const positions: [Position, Key][] = [['top-left', 'cornerTL'], ['top-right', 'cornerTR'], ['bottom-left', 'cornerBL'], ['bottom-right', 'cornerBR']];
  const vis: [Visibility, Key][] = [['always', 'visAlways'], ['in-voice', 'visInVoice'], ['on-activity', 'visOnActivity']];
  const check = (key: string, label: Key, val: boolean) =>
    `<div class="row"><label for="${key}">${T(label)}</label><input type="checkbox" id="${key}" data-check="${key}" ${val ? 'checked' : ''}/></div>`;
  return `<section>
    ${check('overlay.enabled', 'showOverlay', o.enabled)}
    ${o.enabled ? `
    <div class="row"><label>${T('placement')} ${o.bounds ? `<span class="hint">${T('customTag')}</span>` : ''}</label>
      <button class="primary" data-act="edit-overlay" ${overlayEditing ? 'disabled' : ''}>${overlayEditing ? T('editingOnScreen') : T('moveResize')}</button>
      <button data-act="reset-overlay" ${o.bounds || o.monitor ? '' : 'disabled'} title="${T('resetTitle')}">${T('resetBtn')}</button></div>
    <div class="row"><label>${T('snapToCorner')}</label><select data-change="position">${positions.map(([v, k]) => opt(v, t(k), !o.bounds && o.position === v)).join('')}${o.bounds ? opt('', t('customOption'), true) : ''}</select></div>
    ${monitors.length > 1 ? `<div class="row"><label>${T('monitor')}</label><select data-change="monitor">${opt('', t('monitorPrimarySel'), !o.monitor)}${monitors.map((m) => opt(m.name, monitorLabel(m), o.monitor === m.name)).join('')}</select></div>` : ''}
    <div class="row"><label>${T('visible')}</label><select data-change="visibility">${vis.map(([v, k]) => opt(v, t(k), o.visibility === v)).join('')}</select></div>
    ${o.visibility === 'on-activity' ? `<div class="row"><label>${T('hideAfter')}</label><input type="number" min="1" max="60" value="${o.hide_after_secs}" data-num="overlay.hide_after_secs" style="width:70px"/></div>` : ''}
    <div class="row"><label>${T('opacity')} <span id="opacity-label">${Math.round(o.opacity * 100)}%</span></label>
      <input type="range" min="0.2" max="1" step="0.05" value="${o.opacity}" data-range="overlay.opacity"/></div>
    ${check('overlay.show_channel', 'showChannel', o.show_channel)}
    ${check('overlay.show_participants', 'showParticipants', o.show_participants)}
    ${o.show_participants ? `${check('overlay.show_avatars', 'showAvatars', o.show_avatars)}
      <div class="row"><label>${T('maxMembers')}</label><input type="number" min="1" max="25" value="${o.max_participants}" data-num="overlay.max_participants" style="width:70px"/></div>` : ''}
    ` : ''}</section>`;
}

function sectionGeneral(): string {
  return `<section><h2>${T('sectionGeneral')}</h2>
    <div class="row"><label for="launch">${T('startWithWindows')}</label>
      <input type="checkbox" id="launch" data-check="launch_at_startup" ${draft.launch_at_startup ? 'checked' : ''}/></div></section>`;
}

function sectionUpdates(): string {
  const u = updateStatus;
  const busy = u.kind === 'checking' || u.kind === 'downloading' || u.kind === 'installing';
  const line =
    u.kind === 'checking' ? T('updChecking')
    : u.kind === 'up_to_date' ? T('updUpToDate')
    : u.kind === 'available' ? T('updAvailable', { version: `v${u.version}` })
    : u.kind === 'downloading' ? T('updDownloading', { percent: u.percent })
    : u.kind === 'installing' ? T('updInstalling')
    : u.kind === 'error' ? `<span class="err">${T('updError', { message: u.message })}</span>`
    : '';
  const button = u.kind === 'available'
    ? `<button class="primary" data-act="install-update">${T('updInstall')}</button>`
    : `<button data-act="check-update" ${busy ? 'disabled' : ''}>${T('updCheck')}</button>`;
  return `<section><h2>${T('sectionUpdates')}</h2>
    <div class="hint">${T('updCurrent', { version: esc(info.version) })}</div>
    <div class="row"><span class="grow">${line}</span>${button}</div>
    ${u.kind === 'downloading' ? `<progress max="100" value="${u.percent}" style="width:100%"></progress>` : ''}
    <div class="row"><label for="autoupd">${T('updAuto')}</label>
      <input type="checkbox" id="autoupd" data-check="auto_update_check" ${draft.auto_update_check ? 'checked' : ''}/></div></section>`;
}

function sectionDiagnostics(): string {
  return `<section><h2>${T('sectionDiagnostics')}</h2>
    <div class="hint">${T('versionLogs', { version: info.version })} <code>${esc(info.log_dir)}</code></div>
    <div class="row"><button data-act="load-log">${T('showLog')}</button>${logText ? `<button data-act="hide-log">${T('hide')}</button>` : ''}</div>
    ${logText ? `<pre>${esc(logText)}</pre>` : ''}</section>`;
}

function tabsHtml(): string {
  const tabs: [Tab, Key][] = [['channels', 'sectionChannels'], ['hotkeys', 'sectionShortcuts'], ['overlay', 'sectionOverlay'], ['app', 'tabApp']];
  const news = updateStatus.kind === 'available';
  return `<nav class="tabs" role="tablist">${tabs.map(([id, key]) =>
    `<button id="tab-${id}" role="tab" aria-selected="${tab === id}" class="tab${tab === id ? ' active' : ''}" data-act="tab" data-tab="${id}">${T(key)}${
      id === 'app' && news ? `<span class="dot" title="${esc(t('updAvailable', { version: `v${(updateStatus as { version: string }).version}` }))}"></span>` : ''}</button>`).join('')}</nav>`;
}

function tabContent(): string {
  switch (tab) {
    case 'channels': return sectionChannels();
    case 'hotkeys': return sectionHotkeys();
    case 'overlay': return sectionOverlay();
    case 'app': return `${sectionGeneral()}${sectionLanguage()}${sectionUpdates()}${sectionDiagnostics()}`;
  }
}

function render(): void {
  const active = document.activeElement?.id;
  app.innerHTML = `<h1>GP Discord Switcher <small>v${esc(info.version)}</small></h1>
    ${sectionStatus()}${tabsHtml()}${tabContent()}
    <div class="savebar"><button class="primary" data-act="save" ${dirty ? '' : 'disabled'}>${T('save')}</button>
      <span class="hint">${T(dirty ? 'unsaved' : 'allSaved')}</span></div>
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
  if (r.kind === 'invalid') {
    recordHint = r.reason === 'key' ? t('recErrKey', { code: r.code }) : t('recErrModifier');
    render();
    return;
  }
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
    case 'tab':
      await stopRecording(); // an unfinished shortcut recording must not survive a tab change
      tab = el.dataset.tab as Tab;
      render();
      break;
    case 'check-update': await api.checkForUpdates(); break;
    case 'install-update': await api.installUpdate(); break;
    case 'load-log': logText = await api.readLogTail(120); render(); break;
    case 'hide-log': logText = ''; render(); break;
  }
});

app.addEventListener('change', (ev) => {
  const el = ev.target as HTMLInputElement & HTMLSelectElement;
  const i = Number(el.dataset.i);
  if (el.dataset.change) {
    switch (el.dataset.change) {
      case 'language':
        // Applies to this window right away; the overlay and the tray follow once saved.
        draft.language = normalizeLang(el.value);
        setLang(draft.language);
        touch(); break;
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
  setLang(draft.language);
  reports = s.hotkeys;
  overlayEditing = s.overlay_editing;
  updateStatus = s.update;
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
  await events.onUpdate((u) => {
    updateStatus = u;
    if (recording === null) render();
  });
  await events.onHotkeys((r) => { reports = r; if (recording === null) render(); });
  await events.onNotice((n) => {
    toast = n.message;
    render();
    setTimeout(() => { toast = ''; render(); }, 4000);
  });
}

main().catch((e) => { app.textContent = t('startFailed', { error: String(e) }); });
