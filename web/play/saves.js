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

export function writeSave(name, bytes) {
  let bin = '';
  for (const b of bytes) bin += String.fromCharCode(b);
  try {
    localStorage.setItem(PREFIX + name, btoa(bin));
    return true;
  } catch {
    return false;
  }
}

export function readSave(name) {
  const bin = atob(localStorage.getItem(PREFIX + name) || '');
  return Uint8Array.from(bin, (c) => c.charCodeAt(0));
}

export function forgetSave(name) {
  try {
    localStorage.removeItem(PREFIX + name);
  } catch { /* storage unavailable */ }
}
