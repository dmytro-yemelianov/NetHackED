// The first-person view (nethacked-view's module, built into web/view/ by scripts/build-view.sh).
// It shows the map's part of the screen; a menu, a text window, the square picker and the screens
// around a game stay in the terminal. F6 or the button turns it on and off.
import { BASE, BUILD, params } from './env.js';
import { state } from './state.js';
import { STR } from './strings.js';
import { menuLines } from './prompt.js';
import { facingKey, REPEAT_MS } from './fp-keys.js';

const stage = document.getElementById('fp');
const words = document.getElementById('fp-words');
const button = document.getElementById('fp-toggle');
let on = false, view = null, loading = null, shown = false, acted = -Infinity;

async function load() {
  const { firstPerson } = await import(`${BASE}view/embed.js?v=${BUILD}`);
  view = await firstPerson(document.getElementById('fp-screen'), stage, (_, unit) => {
    stage.style.setProperty('--u', `${unit}px`);
  });
}

// Whether the terminal has something to show that the view has not.
const terminal = () => !state.session || !['play', 'prev', 'prompt', 'over'].includes(state.mode)
  || Boolean(state.overlay || state.cursor || menuLines());

// Shows the view or the terminal, as the state says. draw() calls it last.
export function fpSync(line) {
  shown = false;
  if (on && view && !terminal()) {
    try {
      view.take(state.session.sceneJson(state.showTime, state.showExp));
      shown = true;
    } catch (e) {
      console.error('first person:', e); // the map shows instead
    }
  }
  words.textContent = shown ? line.trimEnd() : '';
  document.body.classList.toggle('fp', shown);
  view?.show(shown);
  button.textContent = on ? STR.fpMap : STR.fp;
}

// Turns the view on or off; `redraw` draws the page.
export async function fpToggle(redraw) {
  on = !on;
  try { localStorage.setItem('nethacked.fp', on ? '1' : '0'); } catch { /* storage unavailable */ }
  if (on && !view) {
    try {
      loading ??= load();
      await loading;
    } catch (e) {
      console.error('first person:', e);
      loading = null;
      on = false;
      if (state.session) state.message = STR.fpFail;
    }
  }
  redraw();
}

// The start: as the player left it, or as `?view=fp` asks.
export function fpStart(redraw) {
  let saved = null;
  try { saved = localStorage.getItem('nethacked.fp'); } catch { /* storage unavailable */ }
  button.addEventListener('click', () => { button.blur(); fpToggle(redraw); });
  if (params.get('view') === 'fp' || saved === '1') fpToggle(redraw);
}

// A key that goes by the facing: the command key it stands for, '' when it is done with (a turn,
// a repeat that came too soon), null when it is not one.
export function fpKey(e) {
  if (!shown || state.messages.length) return null;
  const asked = state.mode === 'prompt';
  if (asked ? state.pending.kind !== 'Direction' : state.mode === 'over') return null;
  const act = facingKey(e, asked);
  if (!act) return null;
  const now = performance.now();
  if (e.repeat && now - acted < REPEAT_MS) return '';
  acted = now;
  if (act.turn) {
    view.turn(act.turn);
    return '';
  }
  return view.step(act.step);
}
