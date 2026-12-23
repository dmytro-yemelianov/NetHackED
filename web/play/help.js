// The keys' window: F1 or the `?` button. The commands come from the engine's own table, in its
// words; the keys that are the page's are here. It is a window like the game's others: in the
// terminal's grid (draw.js), or on the first-person view's sheet (fp.js), of their own pixels.
// `?` in a game keeps C's pages.
import { wasm, LANG } from './env.js';
import { STR } from './strings.js';
import { keyLabel } from './prompt.js';
import { keyRows, helpPage, scrolled } from './help-text.js';

let open = false, top = 0, all = null, page = 1;

function rows() {
  const h = STR.help;
  const commands = JSON.parse(wasm.help_json(LANG)).map(([k, t]) => [keyLabel(k), t]);
  return keyRows([[h.windows, h.windowKeys], [h.fp, h.fpKeys], [h.map, h.mapKeys], [h.ask, h.askKeys], [h.commands, commands]]);
}

export const helpOpen = () => open;

// What the window shows in `room` lines: { lines, heads }, or null when it is closed.
export function helpWindow(room) {
  if (!open) return null;
  all ??= rows();
  const shown = helpPage(all, top, room, `${STR.help.title}   ${STR.help.close}`);
  ({ top, page } = shown);
  return shown;
}

export function helpToggle(redraw) {
  open = !open;
  top = 0;
  redraw();
}

// A key while the window is open: it scrolls or closes, and never reaches the game.
export function helpKey(key, redraw) {
  const to = scrolled(key, top, page, all?.length ?? 0);
  if (to === null) open = false;
  else top = to;
  redraw();
}

export function helpStart(redraw) {
  const b = document.getElementById('help-open');
  b.title = b.ariaLabel = STR.help.title;
  b.addEventListener('click', () => { b.blur(); helpToggle(redraw); });
  window.addEventListener('wheel', (e) => { if (open && e.deltaY) helpKey(e.deltaY > 0 ? 'ArrowDown' : 'ArrowUp', redraw); }, { passive: true });
}
