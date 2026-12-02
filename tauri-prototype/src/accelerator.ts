// Turns a KeyboardEvent into the accelerator string the Rust side parses ("Ctrl+Alt+Right").
//
// Uses `event.code` (physical key), NOT `event.key`: with Shift held `key` becomes a symbol
// ("!" instead of "1"), and with other keyboard layouts it becomes a different letter.

const NAMED: Record<string, string> = {
  ArrowLeft: 'Left', ArrowRight: 'Right', ArrowUp: 'Up', ArrowDown: 'Down',
  Space: 'Space', Enter: 'Enter', Tab: 'Tab', Backspace: 'Backspace', Delete: 'Delete',
  Insert: 'Insert', Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown',
};

function keyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^Numpad[0-9]$/.test(code)) return code;
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  return NAMED[code] ?? null;
}

export type Recorded =
  | { kind: 'pending' } // only modifiers so far
  | { kind: 'invalid'; reason: 'key'; code: string } // key can't be part of a global shortcut
  | { kind: 'invalid'; reason: 'modifier' } // needs at least one modifier
  | { kind: 'ok'; accelerator: string };

export function recordAccelerator(e: KeyboardEvent): Recorded {
  if (['ControlLeft', 'ControlRight', 'ShiftLeft', 'ShiftRight', 'AltLeft', 'AltRight', 'MetaLeft', 'MetaRight'].includes(e.code)) {
    return { kind: 'pending' };
  }
  const key = keyName(e.code);
  if (!key) return { kind: 'invalid', reason: 'key', code: e.code };

  const mods: string[] = [];
  if (e.ctrlKey) mods.push('Ctrl');
  if (e.altKey) mods.push('Alt');
  if (e.shiftKey) mods.push('Shift');
  if (e.metaKey) mods.push('Super');

  const isFunctionKey = /^F\d+$/.test(key);
  if (mods.length === 0 && !isFunctionKey) {
    return { kind: 'invalid', reason: 'modifier' };
  }
  return { kind: 'ok', accelerator: [...mods, key].join('+') };
}
