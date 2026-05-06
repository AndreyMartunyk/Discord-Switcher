import React, { useState, useEffect } from 'react';
import type { StatusUpdate } from '../shared/types';

declare global {
  interface Window {
    api: import('../shared/types').IpcApi;
  }
}

export default function Overlay() {
  const [status, setStatus] = useState<StatusUpdate>({ connection: 'disconnected' });
  const [opacity, setOpacity] = useState(0.9);

  useEffect(() => {
    window.api.getStatus().then(setStatus);
    window.api.getSettings().then((s) => setOpacity(s.overlayOpacity ?? 0.9));

    const unsubStatus = window.api.onStatusChange(setStatus);
    const unsubSettings = window.api.onSettingsChange((s) => setOpacity(s.overlayOpacity ?? 0.9));

    return () => { unsubStatus(); unsubSettings(); };
  }, []);

  const inChannel = !!status.currentChannelId;
  const channelLabel = status.currentChannelName ?? status.currentChannelId ?? '';

  return (
    <div className="overlay-root" style={{ opacity }}>
      <div className={`overlay-pill ${inChannel ? 'overlay-pill--active' : 'overlay-pill--idle'}`}>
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
