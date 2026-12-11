// The getpos cursor: a map position the player moves with keys (C getpos).
import { state, loadScreen } from './state.js';
import { dirOf } from './dirs.js';

const COLNO = 80;
const ROWNO = 21;

// Start on the hero, as C getpos does.
export function cursorStart() {
  loadScreen();
  // A hidden hero has no Hero cell: C getpos still starts at u.ux, u.uy.
  const at = JSON.parse(state.session.get_observation_json()).player_coord;
  state.cursor = { x: at.x, y: at.y };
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
  const d = key.length === 1 ? dirOf(key.toLowerCase()) : null;
  if (d && (d[1] || d[2])) {
    const n = key === key.toLowerCase() ? 1 : 8;
    c.x = Math.min(COLNO - 1, Math.max(0, c.x + d[1] * n));
    c.y = Math.min(ROWNO - 1, Math.max(0, c.y + d[2] * n));
  } else if (['.', ',', ';', ':'].includes(key)) {
    return { x: c.x, y: c.y };
  }
  return null;
}
