import React, { useState, useEffect } from 'react';
import type { StatusUpdate, AppSettings } from '../shared/types';

/** Convert #rrggbb hex to rgba(r,g,b,alpha) string */
function hexToRgba(hex: string, alpha: number): string {
  const r = parseInt(hex.slice(1, 3), 16);
  const g = parseInt(hex.slice(3, 5), 16);
  const b = parseInt(hex.slice(5, 7), 16);
  return `rgba(${r},${g},${b},${alpha})`;
}

declare global {
  interface Window {
    api: import('../shared/types').IpcApi;
  }
}

export default function Overlay() {
  const [status, setStatus] = useState<StatusUpdate>({ connection: 'disconnected' });
  const [settings, setSettings] = useState<Pick<AppSettings, 'overlayOpacity' | 'channelColors'>>({
    overlayOpacity: 0.9,
    channelColors: {},
  });

  useEffect(() => {
    window.api.getStatus().then(setStatus);
    window.api.getSettings().then((s) => setSettings({ overlayOpacity: s.overlayOpacity, channelColors: s.channelColors ?? {} }));

    const unsubStatus = window.api.onStatusChange(setStatus);
    const unsubSettings = window.api.onSettingsChange((s) => setSettings({ overlayOpacity: s.overlayOpacity, channelColors: s.channelColors ?? {} }));

    return () => { unsubStatus(); unsubSettings(); };
  }, []);

  const { overlayOpacity, channelColors } = settings;
  const inChannel = !!status.currentChannelId;
  const channelLabel = status.currentChannelName ?? status.currentChannelId ?? '';

  const channelColor = status.currentChannelId ? (channelColors[status.currentChannelId] ?? '') : '';
  const pillStyle = channelColor
    ? { background: hexToRgba(channelColor, 0.85), borderColor: hexToRgba(channelColor, 0.4) }
    : undefined;

  return (
    <div className="overlay-root" style={{ opacity: overlayOpacity }}>
      <div
        className={`overlay-pill ${inChannel ? 'overlay-pill--active' : 'overlay-pill--idle'}`}
        style={pillStyle}
      >
        {inChannel ? (
          <>
            {status.prevChannelName && (
              <span className="overlay-adjacent" title={status.prevChannelName}>‹</span>
            )}

            <span className="overlay-current">
              <svg className="overlay-icon" viewBox="0 0 24 24" fill="currentColor">
                <path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02z"/>
              </svg>
              {channelLabel}
            </span>

            {status.nextChannelName && (
              <span className="overlay-adjacent" title={status.nextChannelName}>›</span>
            )}
          </>
        ) : (
          <span className="overlay-idle">
            <svg className="overlay-icon overlay-icon--dim" viewBox="0 0 24 24" fill="currentColor">
              <path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02zM19 12c0-2.48-1.34-4.63-3.32-5.78L14.2 7.68C15.63 8.45 16.6 9.99 16.6 12c0 2.02-.97 3.55-2.4 4.32l1.48 1.46C17.66 16.63 19 14.48 19 12z"/>
            </svg>
            Not in voice
          </span>
        )}
      </div>
    </div>
  );
}
