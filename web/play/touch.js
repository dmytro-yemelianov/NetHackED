// Touch controls for a menu window, for a phone with no keyboard: a tap picks
// the row it lands on, buttons turn the page, tick a page, end or cancel, and
// a number pad types the count before a row. Every control sends the key that
// the window already knows; no rule is kept here.
import { state } from './state.js';
import { menuTapKey } from './prompt.js';
import { canvas, term, pixel } from './env.js';
import { ROWS, STR } from './strings.js';

const BUTTONS = [
  ['^', '⇤'],
  ['<', '‹'],
  ['>', '›'],
  ['|', '⇥'],
  [',', STR.page],
  ['Enter', 'OK'],
  ['Escape', 'Esc'],
];
// (Esc while a count is typed only drops the count, as in C)
const PAD = [...'1234567890'];

const press = (key) => window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));

function button(key, label) {
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = label ?? key;
  b.dataset.key = key;
  // a button must not take the focus: the page reads the keyboard itself
  b.addEventListener('pointerdown', (e) => e.preventDefault());
  b.addEventListener('click', () => press(key));
  return b;
}

const bar = document.createElement('div');
bar.id = 'touch';
bar.hidden = true;
const keys = document.createElement('div');
keys.className = 'touch-keys';
BUTTONS.forEach(([k, l]) => keys.append(button(k, l)));
const pad = document.createElement('div');
pad.className = 'touch-pad';
PAD.forEach((k) => pad.append(button(k)));
bar.append(keys, pad);
document.body.append(bar);

// The window line under a tap: the screen is 24 lines over the shown element.
function lineAt(e) {
  const el = pixel ? canvas : term;
  const r = el.getBoundingClientRect();
  const y = (e.clientY - r.top) / r.height;
  const x = (e.clientX - r.left) / r.width;
  return y < 0 || y >= 1 || x < 0 || x >= 1 ? null : Math.floor(y * ROWS);
}

function tap(e) {
  const p = state.mode === 'prompt' && state.pending;
  if (!p || p.kind !== 'Menu' || p.search !== null) return;
  const line = lineAt(e);
  const key = line === null ? null : menuTapKey(line - 1); // line 0 is the message
  if (key === null) return;
  e.preventDefault();
  press(key);
}
canvas.addEventListener('pointerup', tap);
term.addEventListener('pointerup', tap);

// Shown while a menu is asked; the page-turning buttons only when it has pages.
// The "select page" button only where the menu takes any number of rows.
export function touchSync() {
  const p = state.mode === 'prompt' && state.pending;
  const menu = p && p.kind === 'Menu' && p.view;
  bar.hidden = !menu;
  document.body.classList.toggle('touch', Boolean(menu)); // the screen makes room for the bar
  if (!menu) return;
  const paged = Boolean(p.view.label);
  const any = p.prompt.kind.Menu.mode === 'Any';
  const none = p.prompt.kind.Menu.mode === 'None';
  for (const b of keys.children) {
    const k = b.dataset.key;
    b.hidden = (['^', '<', '>', '|'].includes(k) && !paged) || (k === ',' && !any) || (k === 'Enter' && none);
  }
  pad.hidden = none;
}
