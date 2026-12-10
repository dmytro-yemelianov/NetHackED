// The getpos cursor: a map position the player moves with keys (C getpos).
import { state, loadScreen } from './state.js';

const STEP = { h: [-1, 0], j: [0, 1], k: [0, -1], l: [1, 0], y: [-1, -1], u: [1, -1], b: [-1, 1], n: [1, 1] };
const COLNO = 80;
const ROWNO = 21;

// Start on the hero, as C getpos does.
export function cursorStart() {
  loadScreen();
  state.cursor = { x: 1, y: 1 };
  state.screen.forEach((row, y) =>
    row.forEach((cell, x) => {
      if (cell[1] === 'Hero') state.cursor = { x, y };
    }),
  );
}

// One key: move (8 for a capital) and return null, or return the picked
// position on . , ; :
export function cursorKey(key) {
  const c = state.cursor;
  const d = STEP[key.toLowerCase()];
  if (key.length === 1 && d) {
    const n = key === key.toLowerCase() ? 1 : 8;
    c.x = Math.min(COLNO - 1, Math.max(0, c.x + d[0] * n));
    c.y = Math.min(ROWNO - 1, Math.max(0, c.y + d[1] * n));
  } else if (['.', ',', ';', ':'].includes(key)) {
    return { x: c.x, y: c.y };
  }
  return null;
}
