import { COLS } from './strings.js';

export const esc = (s) => s.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[c]));
export const pad = (s) => (s.length > COLS ? s.slice(0, COLS) : s.padEnd(COLS));
