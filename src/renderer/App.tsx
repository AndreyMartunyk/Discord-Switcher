import React, { useState, useEffect, useCallback } from 'react';
import type { AppSettings, Guild, VoiceChannel, StatusUpdate, Language } from '../shared/types';
import { StatusBadge } from './components/StatusBadge';
import { HotkeyRecorder } from './components/HotkeyRecorder';
import { LanguageProvider, useT, useLanguage } from './i18n/LanguageContext';

declare global {
  interface Window {
    api: import('../shared/types').IpcApi;
  }
}

const DEFAULT_SETTINGS: AppSettings = {
  guildId: '',
  hotkeyNext: 'Alt+Right',
  hotkeyPrev: 'Alt+Left',
  channelIds: [],
  language: 'en',
};

const LANGUAGE_OPTIONS: { value: Language; label: string }[] = [
  { value: 'en', label: '🇬🇧 English' },
  { value: 'uk', label: '🇺🇦 Українська' },
];

// Inner component so it can use useT() inside LanguageProvider
function Settings() {
  const t = useT();
  const { language, setLanguage } = useLanguage();

  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [status, setStatus] = useState<StatusUpdate>({ connection: 'disconnected' });
  const [guilds, setGuilds] = useState<Guild[]>([]);
  const [channels, setChannels] = useState<VoiceChannel[]>([]);
  const [connectError, setConnectError] = useState('');
  const [connecting, setConnecting] = useState(false);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    window.api.getSettings().then((s) => {
      setSettings(s);
      if (s.language && s.language !== language) setLanguage(s.language);
    });
    window.api.getStatus().then((s) => {
      setStatus(s);
      if (s.connection === 'connected') loadGuilds();
    });

    const unsub = window.api.onStatusChange((s) => {
      setStatus(s);
      if (s.connection === 'connected') loadGuilds();
    });
    return unsub;
  }, []);

  useEffect(() => {
    if (status.connection === 'connected' && settings.guildId) {
      loadChannels(settings.guildId);
    }
  }, [status.connection, settings.guildId]);

  const loadGuilds = useCallback(async () => {
    try { setGuilds(await window.api.getGuilds()); } catch { /* ignore */ }
  }, []);

  const loadChannels = useCallback(async (guildId: string) => {
    try { setChannels(await window.api.getVoiceChannels(guildId)); }
    catch { setChannels([]); }
  }, []);

  const handleConnect = async () => {
    setConnecting(true);
    setConnectError('');
    try {
      await window.api.connectDiscord();
      await loadGuilds();
    } catch (err: unknown) {
      setConnectError(err instanceof Error ? err.message : String(err));
    } finally {
      setConnecting(false);
    }
  };

  const handleDisconnect = async () => {
    await window.api.disconnectDiscord();
    setGuilds([]);
    setChannels([]);
  };

  const handleGuildChange = async (guildId: string) => {
    setSettings((s) => ({ ...s, guildId, channelIds: [] }));
    if (guildId) await loadChannels(guildId);
    else setChannels([]);
  };

  const handleLanguageChange = (lang: Language) => {
    setLanguage(lang);
    setSettings((s) => ({ ...s, language: lang }));
  };

  const addChannel = (ch: VoiceChannel) => {
    if (settings.channelIds.includes(ch.id)) return;
    setSettings((s) => ({ ...s, channelIds: [...s.channelIds, ch.id] }));
  };

  const removeChannel = (id: string) => {
    setSettings((s) => ({ ...s, channelIds: s.channelIds.filter((c) => c !== id) }));
  };

  const moveChannel = (index: number, direction: 'up' | 'down') => {
    setSettings((s) => {
      const ids = [...s.channelIds];
      const target = direction === 'up' ? index - 1 : index + 1;
      if (target < 0 || target >= ids.length) return s;
      [ids[index], ids[target]] = [ids[target], ids[index]];
      return { ...s, channelIds: ids };
    });
  };

  const handleSave = async () => {
    await window.api.saveSettings(settings);
    setSaved(true);
    setTimeout(() => setSaved(false), 2000);
  };

  const isConnected = status.connection === 'connected';

  const selectedChannels = settings.channelIds
    .map((id) => channels.find((c) => c.id === id))
    .filter(Boolean) as VoiceChannel[];

  const availableToAdd = channels.filter((c) => !settings.channelIds.includes(c.id));

  return (
    <div className="app">
      <div className="titlebar">
        <span className="titlebar-title">{t.appTitle}</span>
      </div>

      <div className="content">

        {/* ── Language ──────────────────────────────────────────── */}
        <section className="section">
          <div className="section-header">
            <span className="section-title">{t.sectionLanguage}</span>
          </div>
          <div className="field">
            <label className="field-label">{t.labelLanguage}</label>
            <div className="lang-switcher">
              {LANGUAGE_OPTIONS.map((opt) => (
                <button
                  key={opt.value}
                  className={`btn lang-btn ${language === opt.value ? 'lang-btn--active' : 'btn-ghost'}`}
                  onClick={() => handleLanguageChange(opt.value)}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>
        </section>

        {/* ── Connection ────────────────────────────────────────── */}
        <section className="section">
          <div className="section-header">
            <span className="section-title">{t.sectionDiscord}</span>
            <StatusBadge status={status.connection} />
          </div>

          <div className="connect-row">
            {isConnected ? (
              <button className="btn btn-danger" onClick={handleDisconnect}>
                {t.btnDisconnect}
              </button>
            ) : (
              <button
                className="btn btn-primary btn-full"
                onClick={handleConnect}
                disabled={connecting}
              >
                {connecting ? t.btnConnecting : t.btnConnect}
              </button>
            )}
          </div>

          {isConnected && <p className="hint-text">{t.connectedHint}</p>}
          {connectError && <div className="error-msg">{connectError}</div>}
          {status.error && !connectError && <div className="error-msg">{status.error}</div>}
        </section>

        {/* ── Server & Channels ─────────────────────────────────── */}
        <section className="section">
          <div className="section-header">
            <span className="section-title">{t.sectionChannels}</span>
          </div>

          {!isConnected ? (
            <p className="empty">{t.connectFirst}</p>
          ) : (
            <>
              <div className="field">
                <label className="field-label">{t.labelServer}</label>
                <select
                  className="select"
                  value={settings.guildId}
                  onChange={(e) => handleGuildChange(e.target.value)}
                >
                  <option value="">{t.placeholderServer}</option>
                  {guilds.map((g) => (
                    <option key={g.id} value={g.id}>{g.name}</option>
                  ))}
                </select>
              </div>

              {settings.guildId && (
                <>
                  <div className="field">
                    <label className="field-label">{t.labelAddChannel}</label>
                    <select
                      className="select"
                      value=""
                      onChange={(e) => {
                        const ch = channels.find((c) => c.id === e.target.value);
                        if (ch) addChannel(ch);
                      }}
                    >
                      <option value="">{t.placeholderChannel}</option>
                      {availableToAdd.map((c) => (
                        <option key={c.id} value={c.id}>🔊 {c.name}</option>
                      ))}
                    </select>
                    <span className="field-hint">{t.channelOrderHint}</span>
                  </div>

                  <div className="field">
                    <label className="field-label">{t.labelCycleOrder}</label>
                    {selectedChannels.length === 0 ? (
                      <p className="empty">{t.noChannels}</p>
                    ) : (
                      <div className="channel-list">
                        {selectedChannels.map((ch, i) => (
                          <div key={ch.id} className="channel-item">
                            <span className="order-num">{i + 1}</span>
                            <span className="channel-name">🔊 {ch.name}</span>
                            <button
                              className="btn btn-sm btn-ghost"
                              disabled={i === 0}
                              onClick={() => moveChannel(i, 'up')}
                              title={t.moveUp}
                            >↑</button>
                            <button
                              className="btn btn-sm btn-ghost"
                              disabled={i === selectedChannels.length - 1}
                              onClick={() => moveChannel(i, 'down')}
                              title={t.moveDown}
                            >↓</button>
                            <button
                              className="remove-btn"
                              onClick={() => removeChannel(ch.id)}
                            >×</button>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                </>
              )}
            </>
          )}
        </section>

        {/* ── Hotkeys ───────────────────────────────────────────── */}
        <section className="section">
          <div className="section-header">
            <span className="section-title">{t.sectionHotkeys}</span>
          </div>

          <HotkeyRecorder
            label={t.labelHotkeyNext}
            value={settings.hotkeyNext}
            onChange={(acc) => setSettings((s) => ({ ...s, hotkeyNext: acc }))}
          />

          <HotkeyRecorder
            label={t.labelHotkeyPrev}
            value={settings.hotkeyPrev}
            onChange={(acc) => setSettings((s) => ({ ...s, hotkeyPrev: acc }))}
          />

          <span className="field-hint">{t.hotkeysHint}</span>
        </section>

        {/* ── Save ──────────────────────────────────────────────── */}
        <div className="save-bar">
          <button className="btn btn-primary" onClick={handleSave}>
            {saved ? t.btnSaved : t.btnSave}
          </button>
        </div>

      </div>
    </div>
  );
}

// Root wraps Settings in LanguageProvider so all children can use useT()
export default function App() {
  const [language, setLanguage] = useState<Language>('en');

  return (
    <LanguageProvider language={language} setLanguage={setLanguage}>
      <Settings />
    </LanguageProvider>
  );
}
