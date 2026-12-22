// The panel for a mouse: the commands that fit now, each with its key, at the left of the picture
// or of the map. A question of yes or no, of a direction or of a square has its answers there. A
// phone has the touch bar (touch.js) instead. F10 or its own key hides it.
import { canvas, term, pixel } from './env.js';
import { button, keyOfCommand } from './buttons.js';
import { cellBox } from './cells.js';

const root = document.createElement('div');
root.id = 'panel';
root.hidden = true;
document.body.append(root);

const KINDS = ['play', 'yesno', 'direction', 'position'];
const ROOM = 150; // beside the map, in CSS pixels
let off = false, drawn = '';
try { off = localStorage.getItem('nethacked.panel') === '0'; } catch { /* storage unavailable */ }

export function panelToggle(redraw) {
  off = !off;
  try { localStorage.setItem('nethacked.panel', off ? '0' : '1'); } catch { /* storage unavailable */ }
  redraw();
}

// `spec` is the touch bar's; `fp` whether the first-person view is shown, `busy` whether a window
// is over the picture.
export function panelSync(spec, fp, busy) {
  const r = (pixel ? canvas : term).getBoundingClientRect(), left = r.left + cellBox(r).x;
  root.hidden = off || busy || !spec || !KINDS.includes(spec.kind) || (!fp && left < ROOM);
  if (root.hidden) return;
  const unit = fp ? parseFloat(document.documentElement.style.getPropertyValue('--u')) || 2 : 0;
  const size = Math.max(1, Math.round(unit / 2));
  // The arrows are on every keyboard.
  const specs = [...spec.pad, ...spec.keys.filter((s) => !s.key?.startsWith('Arrow'))];
  const next = JSON.stringify([specs, fp, size]);
  root.className = `${spec.kind}${fp ? ' fp' : ''}`;
  if (next === drawn) return;
  drawn = next;
  root.replaceChildren(...specs.map((s) => button(s, fp ? size : 0, s.cmd ? keyOfCommand(s.cmd) : '')));
}
