// Saved games: one per hero name in localStorage, as base64 of the engine's
// save bytes. The engine owns the format and every message about it.
const PREFIX = 'nethacked.save.';

export function saves() {
  try {
    return Object.keys(localStorage).filter((k) => k.startsWith(PREFIX)).map((k) => k.slice(PREFIX.length)).sort();
  } catch {
    return []; // storage unavailable
  }
}

// Returns null when stored, else the browser's reason.
export function writeSave(name, bytes) {
  let bin = '';
  for (const b of bytes) bin += String.fromCharCode(b);
  try {
    localStorage.setItem(PREFIX + name, btoa(bin));
    return null;
  } catch (e) {
    return String(e.message || e);
  }
}

export function readSave(name) {
  try {
    const bin = atob(localStorage.getItem(PREFIX + name) || '');
    return Uint8Array.from(bin, (c) => c.charCodeAt(0));
  } catch {
    return new Uint8Array(0); // not base64: the engine refuses it with its own message
  }
}

export function forgetSave(name) {
  try {
    localStorage.removeItem(PREFIX + name);
  } catch { /* storage unavailable */ }
}
