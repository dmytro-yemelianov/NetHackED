// The first-person view (nethacked-view's module, built into web/view/ by scripts/build-view.sh).
// F6 or the button turns it on and off. On, it takes the window, with the game's own map small
// over it (minimap.js); a menu, a text window, the square picker and the screens around a game
// stay in the terminal. Off, it can stand small in a corner of the terminal. F7 is for the small
// window: near or whole for the map, there or not for the picture.
import { BASE, BUILD, params, canvas, term, pixel } from './env.js';
import { state } from './state.js';
import { STR } from './strings.js';
import { menuLines } from './prompt.js';
import { facingKey, REPEAT_MS } from './fp-keys.js';
import { corner, heroAt, stepKey } from './mini.js';
import { mapDraw, mapWhole } from './minimap.js';
import { cellBox } from './cells.js';

const stage = document.getElementById('fp');
const words = document.getElementById('fp-words');
const button = document.getElementById('fp-toggle');
let on = false, small = false, view = null, loading = null, acted = -Infinity;
let shown = null; // null, 'full' or 'small'
let place = null; // the small window's corner
let hero = null; // where the hero stood

const keep = (name, value) => { try { localStorage.setItem(name, value); } catch { /* storage unavailable */ } };
const kept = (name) => { try { return localStorage.getItem(name); } catch { return null; } };

async function load() {
  const { firstPerson } = await import(`${BASE}view/embed.js?v=${BUILD}`);
  view = await firstPerson(document.getElementById('fp-screen'), stage, (_, unit) => {
    stage.style.setProperty('--u', `${unit}px`);
  });
  view.setMap(false);
}

// Whether the terminal has something to show that the view has not.
const terminal = () => !state.session || !['play', 'prev', 'prompt', 'over'].includes(state.mode)
  || Boolean(state.overlay || state.cursor || menuLines());

// The small window: beside the terminal if there is room, else over a corner of the map.
function placeSmall() {
  const r = (pixel ? canvas : term).getBoundingClientRect(), cell = cellBox(r);
  const beside = window.innerWidth - r.right - 24;
  const w = Math.round(beside >= 240 ? Math.min(beside, r.width * 0.5) : r.width * 0.34), h = Math.round(w / 1.6);
  let x = r.right + 12, y = r.top + cell.y + cell.h;
  if (beside < 240) {
    place = corner(state.screen, Math.ceil(w / cell.w), Math.ceil(h / cell.h), place);
    x = r.left + cell.x + (place.startsWith('right') ? 80 * cell.w - w : 0);
    if (place.endsWith('bottom')) y += 21 * cell.h - h;
  }
  Object.assign(stage.style, { left: `${Math.round(x)}px`, top: `${Math.round(y)}px`, width: `${w}px`, height: `${h}px` });
}

// Shows the view or the terminal, as the state says. draw() calls it last, with the message line
// and `rowHtml(y, from, to)`, a part of a map row for the page without the pixel screen.
export function fpSync(line, rowHtml) {
  shown = null;
  const at = state.session ? heroAt(state.screen) : null, step = stepKey(hero, at);
  hero = at;
  if ((on || small) && view && !terminal()) {
    try {
      view.take(state.session.sceneJson(state.showTime, state.showExp));
      shown = on ? 'full' : 'small';
    } catch (e) {
      console.error('first person:', e); // the map shows instead
    }
  }
  // The terminal's keys go by the compass: the small picture looks where the hero went.
  if (shown === 'small' && step) view.face(step);
  const full = shown === 'full';
  words.textContent = full ? line.trimEnd() : '';
  document.body.classList.toggle('fp', full);
  document.body.classList.toggle('fp-small', shown === 'small');
  if (shown === 'small') placeSmall();
  else for (const k of ['left', 'top', 'width', 'height']) stage.style[k] = '';
  view?.bare(shown === 'small');
  view?.show(Boolean(shown));
  if (full) mapDraw(at, view.facing(), rowHtml);
  button.textContent = on ? STR.fpMap : STR.fp;
}

// Whether the view is there, loading it at the first call.
async function ready() {
  if (view) return true;
  try {
    loading ??= load();
    await loading;
    return true;
  } catch (e) {
    console.error('first person:', e);
    loading = null;
    if (state.session) state.message = STR.fpFail;
    return false;
  }
}

// Turns the view on or off; `redraw` draws the page.
export async function fpToggle(redraw) {
  on = !on;
  keep('nethacked.fp', on ? '1' : '0');
  if (on && !(await ready())) on = false;
  redraw();
}

// F7: the map over the picture near or whole; or the small picture over the map, there or not.
export async function fpSmall(redraw) {
  if (on) mapWhole();
  else {
    small = !small;
    keep('nethacked.small', small ? '1' : '0');
    if (small && !(await ready())) small = false;
  }
  redraw();
}

// The start: as the player left it, or as `?view=fp` asks.
export function fpStart(redraw) {
  button.addEventListener('click', () => { button.blur(); fpToggle(redraw); });
  // A click on a small window makes it the large one, on the map near or whole.
  stage.addEventListener('click', (e) => {
    if (shown === 'small') fpToggle(redraw);
    else if (e.target.closest('.fp-map')) fpSmall(redraw);
  });
  window.addEventListener('resize', redraw);
  if (kept('nethacked.small') === '1') ready().then((ok) => { small = ok; redraw(); });
  if (params.get('view') === 'fp' || kept('nethacked.fp') === '1') fpToggle(redraw);
}

// A key that goes by the facing: the command key it stands for, '' when it is done with (a turn,
// a repeat that came too soon), null when it is not one.
export function fpKey(e) {
  if (shown !== 'full' || state.messages.length) return null;
  const asked = state.mode === 'prompt';
  if (asked ? state.pending.kind !== 'Direction' : state.mode === 'over') return null;
  const act = facingKey(e, asked);
  if (!act) return null;
  const now = performance.now();
  if (e.repeat && now - acted < REPEAT_MS) return '';
  acted = now;
  if (act.turn) {
    view.turn(act.turn);
    mapDraw(hero, view.facing());
    return '';
  }
  return view.step(act.step);
}
