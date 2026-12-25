// The first-person view (nethacked-view's module, built into web/view/ by scripts/build-view.sh).
// F6 or the button turns it on and off. On, it takes the window, with the game's own map small
// over it (minimap.js), and a game begins in the hall of heroes (hall.js); a game's end stays in
// the terminal. Off, it can stand small in a corner of the terminal. F7 is for the small
// window: near or whole for the map, there or not for the picture.
import { choiceBegun } from './choice.js';
import { BASE, BUILD, params, canvas, term, pixel } from './env.js';
import { state } from './state.js';
import { STR } from './strings.js';
import { itemList, menuHeadings, menuLines, menuTapKey, tapMap } from './prompt.js';
import { helpKey, helpOpen, helpWindow } from './help.js';
import { facingKey, REPEAT_MS } from './fp-keys.js';
import { corner, heroAt, stepKey } from './mini.js';
import { mapDraw, mapEye, mapSquare, mapWhole } from './minimap.js';
import { Gaze } from './gaze.js';
import { cellBox } from './cells.js';
import { soundChoice, soundStart } from './sound.js';
import { hallKey, hallReady, hallShow, hallTap } from './hall.js';

const stage = document.getElementById('fp');
const button = document.getElementById('fp-toggle');
let ink = null; // the engine's letters
let on = false, small = false, view = null, loading = null, acted = -Infinity;
let shown = null; // null, 'full' or 'small'
let place = null; // the small window's corner
let hero = null; // where the hero stood
const gaze = new Gaze();
let soon = null; // a command that waits while the hero looks at the thing
const asksSquare = () => state.mode === 'prompt' && state.pending.kind === 'Position';

const keep = (name, value) => { try { localStorage.setItem(name, value); } catch { /* storage unavailable */ } };
const kept = (name) => { try { return localStorage.getItem(name); } catch { return null; } };

async function load() {
  const { firstPerson, letters } = await import(`${BASE}view/embed.js?v=${BUILD}`);
  view = await firstPerson(document.getElementById('fp-screen'), stage, (_, unit) => {
    document.documentElement.style.setProperty('--u', `${unit}px`);
  });
  ink = letters;
  await hallReady();
  view.setMap(false);
  view.setSound(soundChoice());
  view.onFrame(mapEye);
}

// Whether the terminal has something to show that the view has not. The large view has a sheet
// for a menu, a text and the keys; the small picture has none.
const terminal = () => !state.session || !['play', 'prev', 'prompt', 'over', 'overlay'].includes(state.mode)
  || Boolean(!on && (state.cursor || state.overlay || menuLines() || helpOpen()));

// The sheet's lines, or null. A window waits for the --More-- of the lines before it; the top
// line (a menu's count) stays in sight as the first.
let above = 0; // the lines over a window's own
function sheet(line) {
  const help = helpWindow(view.sheetRows(78));
  above = 0;
  if (help) return help;
  const win = state.messages.length ? null : state.overlay || menuLines();
  if (!win) return null;
  const asked = !state.overlay && itemList();
  if (asked) return itemSheet(line, asked);
  const top = line.trimEnd() ? [line.trimEnd(), ''] : [];
  above = top.length;
  return { lines: [...top, ...win], heads: menuHeadings().map((i) => i + above) };
}

// An item question: its words without C's letters in brackets, which the list says better, then
// every row with its picture. The engine scrolls it.
function itemSheet(line, { rows, at }) {
  const said = line.trimEnd().replace(/\s*\[[^[\]]*\]$/, '').split(/ {2,}/).filter(Boolean);
  above = said.length;
  return {
    lines: [...said, ...rows.map((r) => r.text)],
    heads: said.map((_, i) => i),
    list: { pick: above + at, things: [...said.map(() => ''), ...rows.map((r) => r.thing)] },
  };
}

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

// The hall is shown: the large view, before a game.
const inHall = () => on && view && state.mode === 'pick' && !choiceBegun();

// What the large view is to show: 'hall', 'game', or null for the terminal.
export const fpShows = () => (inHall() ? 'hall' : on && view && !terminal() ? 'game' : null);

// `text` in the engine's letters as a canvas; null before the view is there or without a glyph.
export const fpLetters = (text, color) => ink?.(text, color) ?? null;

// Shows the view or the terminal, as the state says. draw() calls it last, with the message line
// and `rowHtml(y, from, to)`, a part of a map row for the page without the pixel screen.
export function fpSync(line, rowHtml) {
  shown = null;
  const at = state.session ? heroAt(state.screen) : null, step = stepKey(hero, at);
  hero = at;
  if (inHall()) {
    try {
      hallShow(view);
      shown = 'full';
    } catch (e) {
      console.error('the hall:', e); // the list shows instead
    }
  } else if ((on || small) && view && !terminal()) {
    try {
      view.take(state.session.sceneJson(state.showTime, state.showExp));
      shown = on ? 'full' : 'small';
    } catch (e) {
      console.error('first person:', e); // the map shows instead
    }
  }
  // The terminal's keys go by the compass: the small picture looks where the hero went.
  if (shown === 'small' && step) view.face(step);
  const full = shown === 'full', hall = full && inHall();
  if (!hall) view?.hall(null);
  const over = full ? sheet(line) : null;
  if (full) view.words(hall ? '' : line.trimEnd(), over?.lines, over?.heads, over?.list);
  document.body.classList.toggle('fp-sheet', Boolean(over));
  document.body.classList.toggle('fp-hall', hall);
  document.body.classList.toggle('fp', full);
  document.body.classList.toggle('fp-small', shown === 'small');
  if (shown === 'small') placeSmall();
  else for (const k of ['left', 'top', 'width', 'height']) stage.style[k] = '';
  view?.bare(shown === 'small');
  view?.show(Boolean(shown));
  if (full && !hall) {
    mapDraw(at, rowHtml);
    gaze.sync(view, asksSquare() ? state.cursor : null, state.mode === 'play' && !soon && !state.messages.length && !state.overlay);
  }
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

// A tap on a menu's row picks it; elsewhere it turns a text's page or closes the keys.
function tapSheet(e, redraw) {
  if (helpOpen()) return helpKey('Escape', redraw);
  const menu = menuLines(), at = view.sheetLine(e), asked = !state.overlay && itemList();
  if (asked) {
    const key = at >= above && asked.rows[at - above]?.key;
    if (key) window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
    return;
  }
  const key = menu ? at >= above && state.pending.search === null && menuTapKey(at - above) : ' ';
  if (key) window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
}

const squareUnder = (e) => mapSquare(e) ?? view.squareAt(e);

// A click answers the question of a square.
function pickSquare(e, redraw) {
  const at = squareUnder(e);
  if (!at) return;
  gaze.byKeys(false);
  gaze.sync(view, { x: at[0], y: at[1] }, false); // a finger has not been over it before
  gaze.picked(true);
  tapMap(...at);
  redraw();
}

// A command is given: `run` does it. Before a thing is taken the hero looks at it for a moment;
const TAKE_MS = 350;
export function fpCommand(name, run, redraw) {
  gaze.next();
  if (shown !== 'full') return run();
  if (name === 'look') gaze.look('look');
  if (name !== 'pickup' || !state.actions?.includes('pickup')) return run();
  gaze.look('take');
  gaze.sync(view, null, false);
  const act = () => { soon = null; run(); redraw(); };
  soon = { act, timer: setTimeout(act, TAKE_MS) };
  return undefined;
}

// The hero dies in the large view: the words are not there yet, and no key answers them.
export const fpDying = () => shown === 'full' && view.dying();

// Another key: what waits is done first.
export function fpHurry() {
  if (!soon) return;
  clearTimeout(soon.timer);
  soon.act();
}

// The start: as the player left it, or as `?view=fp` asks.
export function fpStart(redraw, begin) {
  button.textContent = STR.fp; // the title shows before the first fpSync
  soundStart(STR.sound, (choice) => view?.setSound(choice));
  button.addEventListener('click', () => { button.blur(); fpToggle(redraw); });
  // A click on a small window makes it the large one, on the map near or whole.
  stage.addEventListener('click', (e) => {
    if (shown === 'small') fpToggle(redraw);
    else if (shown === 'full' && asksSquare()) pickSquare(e, redraw);
    else if (document.body.classList.contains('fp-sheet')) tapSheet(e, redraw);
    else if (inHall()) hallTap(view, e, begin, redraw);
    else if (e.target.closest('.fp-map')) fpSmall(redraw);
  });
  // The frame goes under the mouse; the picture stands still.
  stage.addEventListener('pointermove', (e) => {
    const at = e.pointerType === 'mouse' && shown === 'full' && asksSquare() && squareUnder(e);
    if (!at || (at[0] === state.cursor.x && at[1] === state.cursor.y)) return;
    [state.cursor.x, state.cursor.y] = at;
    gaze.byKeys(false);
    redraw();
  });
  window.addEventListener('resize', redraw);
  if (kept('nethacked.small') === '1') ready().then((ok) => { small = ok; redraw(); });
  if (params.get('view') === 'fp' || kept('nethacked.fp') === '1') fpToggle(redraw);
}

// The hall covers the screen, and with it the question of the choice.
export const fpHallShown = () => Boolean(shown === 'full' && inHall());

// A key before the hall's portraits; false when the hall is not shown or the key is not its own.
export const fpHallKey = (key, begin, redraw) => fpHallShown() && hallKey(view, key, begin, redraw);

// A key that goes by the facing: the command key it stands for, '' when it is done with (a turn,
// a repeat that came too soon), null when it is not one.
export function fpKey(e) {
  if (shown !== 'full' || state.mode === 'pick' || state.messages.length || state.overlay || menuLines()) return null;
  const asked = state.mode === 'prompt';
  if (asked ? !['Direction', 'Position'].includes(state.pending.kind) : state.mode === 'over') return null;
  if (asksSquare()) {
    gaze.byKeys(true);
    if (e.key === 'Enter') e = { key: '.' }; // the key of C's getpos
    gaze.picked(['.', ',', ';', ':'].includes(e.key));
    if (e.key === '.') return '.';
  }
  const act = facingKey(e, asked);
  if (!act) return null;
  const now = performance.now();
  if (e.repeat && now - acted < REPEAT_MS) return '';
  acted = now;
  if (act.turn) {
    gaze.next();
    gaze.sync(view, null, true);
    view.turn(act.turn);
    return '';
  }
  return view.step(act.step);
}
