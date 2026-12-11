// The high-score list and the end of a game. The record file's text lives in
// localStorage (`nethacked.record`); the engine parses, ranks and writes it,
// and a missing or garbled record is a fresh one.
import { wasm } from './env.js';

const KEY = 'nethacked.record';

export function readRecord() {
  try {
    return localStorage.getItem(KEY) || '';
  } catch {
    return ''; // storage unavailable
  }
}

// C `topten`: add this game's line and write the list back.
export function addRecord(line) {
  try {
    localStorage.setItem(KEY, wasm.recordUpdate(readRecord(), line));
  } catch { /* storage unavailable */ }
}

// The year and the date (yyyymmdd) come from the browser; so does the record
// the engine ranks the hero against. The time of day comes from the same
// `Date`, so the two agree (hh*10000 + mm*100 + ss, as C `hhmmss`).
export function setEndContext(session) {
  const d = new Date();
  session.setEndTime(d.getHours() * 10000 + d.getMinutes() * 100 + d.getSeconds());
  session.setEndContext(d.getFullYear(), d.getFullYear() * 10000 + (d.getMonth() + 1) * 100 + d.getDate(), readRecord());
}

// C `dumplog`: offered as a file.
export function downloadDumplog(text, name) {
  const url = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
  const a = Object.assign(document.createElement('a'), { href: url, download: `${name || 'nethacked'}.dumplog.txt` });
  a.click();
  URL.revokeObjectURL(url);
}
