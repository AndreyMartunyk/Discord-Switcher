import React, { useState, useEffect, useRef } from 'react';
import { useT } from '../i18n/LanguageContext';

interface Props {
  value: string;
  onChange: (accelerator: string) => void;
  label: string;
}

/** Convert a KeyboardEvent into an Electron accelerator string */
function toAccelerator(e: KeyboardEvent): string | null {
  const parts: string[] = [];

  if (e.metaKey) parts.push('CommandOrControl');
  else if (e.ctrlKey) parts.push('Ctrl');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');

  const ignore = new Set(['Control', 'Shift', 'Alt', 'Meta', 'Command', 'Unidentified']);

  if (!ignore.has(e.key)) {
    const keyMap: Record<string, string> = {
      ArrowLeft: 'Left',
      ArrowRight: 'Right',
      ArrowUp: 'Up',
      ArrowDown: 'Down',
      ' ': 'Space',
      Escape: 'Escape',
      Enter: 'Return',
      Backspace: 'Backspace',
      Delete: 'Delete',
      Tab: 'Tab',
    };
    const mapped = keyMap[e.key] ?? (e.key.length === 1 ? e.key.toUpperCase() : e.key);
    parts.push(mapped);
  }

  if (parts.length < 2) return null;
  return parts.join('+');
}

export function HotkeyRecorder({ value, onChange, label }: Props) {
  const t = useT();
  const [recording, setRecording] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!recording) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') { setRecording(false); return; }
      const acc = toAccelerator(e);
      if (acc) { onChange(acc); setRecording(false); }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [recording, onChange]);

  useEffect(() => {
    if (!recording) return;
    const onBlur = () => setRecording(false);
    window.addEventListener('blur', onBlur);
    return () => window.removeEventListener('blur', onBlur);
  }, [recording]);

  return (
    <div className="field">
      <label className="field-label">{label}</label>
      <div className="hotkey-recorder">
        <div
          ref={ref}
          className={`hotkey-display${recording ? ' recording' : ''}`}
          tabIndex={0}
        >
          {recording ? t.hotkeyRecording : (value || t.hotkeyNotSet)}
        </div>
        <button
          className={`btn btn-sm ${recording ? 'btn-danger' : 'btn-ghost'}`}
          onClick={() => setRecording((r) => !r)}
        >
          {recording ? t.hotkeyCancel : t.hotkeyChange}
        </button>
      </div>
      <span className="field-hint">{t.hotkeyHint}</span>
    </div>
  );
}
