// Touch controls, for a phone with no keyboard: the commands in play, the
// answers of a question (a menu's pages and counts, yes and no, a line, a
// direction, an item's letter) and a tap on the map. Every control sends what
// the page already takes (bar.js says which); no rule is kept here.
import { choiceBarData, choiceTapKey } from './choice.js';
import { state } from './state.js';
import { menuLines, menuTapKey, setLine, tapMap } from './prompt.js';
import { canvas, term, pixel } from './env.js';
import { COLS, ROWS, STR } from './strings.js';
import { cellBox } from './cells.js';
import { barFor } from './bar.js';
import { button } from './buttons.js';
import { windowLeft } from './pick-list.js';
import { panelSync } from './panel.js';
import { fpShows } from './fp.js';
import { hallBarData } from './hall.js';
import { helpOpen } from './help.js';
import { splashOpen } from './splash.js';

const press = (key) => window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
const send = (name, detail) => window.dispatchEvent(new CustomEvent(name, { detail }));

// The line of a text question: what is typed here is the question's line.
const line = document.createElement('input');
line.id = 'touch-line';
line.type = 'text';
line.autocomplete = 'off';
line.setAttribute('autocapitalize', 'off');
line.addEventListener('input', () => { setLine(line.value); send('nh-redraw'); });
line.addEventListener('keydown', (e) => {
  if (e.key !== 'Enter' && e.key !== 'Escape') return;
  e.preventDefault();
  line.blur();
  press(e.key);
});

const root = document.createElement('div');
root.id = 'touch';
root.hidden = true;
const keys = document.createElement('div');
keys.className = 'touch-keys';
const pad = document.createElement('div');
pad.className = 'touch-pad';
root.append(keys, pad);
document.body.append(root);

// The screen cell under a tap: 80 by 24 over the shown element.
function cellAt(e) {
  const r = (pixel ? canvas : term).getBoundingClientRect();
  const c = cellBox(r);
  const col = Math.floor((e.clientX - r.left - c.x) / c.w);
  const row = Math.floor((e.clientY - r.top - c.y) / c.h);
  return col < 0 || col >= COLS || row < 0 || row >= ROWS ? null : { col, row };
}

// A tap on a menu row picks it; on the map it names a square (C's mouse click).
function tap(e) {
  const at = e.button > 0 ? null : cellAt(e);
  if (!at || state.messages.length) return;
  if (state.mode === 'pick') {
    const key = at.col < COLS ? choiceTapKey(at.row) : null;
    if (key !== null) {
      e.preventDefault();
      press(key);
    }
    return;
  }
  const p = state.mode === 'prompt' && state.pending;
  if (p && !state.overlay && (p.kind === 'Menu' || p.kind === 'Item')) {
    const lines = menuLines();
    if (!lines || at.col < windowLeft(lines, COLS)) return; // the map beside the window
    const key = p.kind === 'Item' || p.search === null ? menuTapKey(at.row - 1) : null; // line 0 is the message
    if (key === null) return;
    e.preventDefault();
    press(key);
  } else if (at.row >= 1 && at.row <= 21 && tapMap(at.col, at.row - 1)) {
    e.preventDefault();
    send('nh-redraw');
  }
}
canvas.addEventListener('pointerup', tap);
term.addEventListener('pointerup', tap);

// The buttons are made again only when they change: one must live from the
// finger's touch to its click.
let drawn = '';

let panel = [null, false, false];

// The panel, once the view or the map has its place.
export const panelDraw = () => panelSync(...panel);

export function touchSync() {
  const at = splashOpen() ? null : fpShows(), hall = at === 'hall' ? hallBarData() : null;
  const choice = !splashOpen() && !hall && state.mode === 'pick' ? choiceBarData() : null;
  const spec = splashOpen() || !(state.session || hall || choice) ? null : barFor(state, STR.bar, { hall, choice, fp: at === 'game', help: helpOpen() });
  root.hidden = !spec;
  document.body.classList.toggle('touch', Boolean(spec)); // the screen makes room for the bar
  document.body.classList.toggle('touch-menu', spec?.kind === 'menu');
  panel = [spec, at === 'game', Boolean(state.messages.length)];
  if (!spec) return;
  // Whole pixels of the screen to a letter's pixel.
  const dpr = window.devicePixelRatio || 1, size = at ? Math.max(1, Math.round(1.25 * dpr)) / dpr : 0;
  const next = JSON.stringify([spec, size]);
  if (next !== drawn) {
    drawn = next;
    const text = spec.kind === 'text';
    keys.replaceChildren(...(text ? [line] : []), ...spec.keys.map((s) => button(s, size)));
    pad.replaceChildren(...spec.pad.map((s) => button(s, size)));
    pad.className = `touch-pad ${spec.kind}`;
    pad.scrollLeft = 0;
    pad.hidden = !spec.pad.length;
  }
  const typed = state.pending?.text ?? '';
  if (spec.kind === 'text' && line.value !== typed) line.value = typed;
}
