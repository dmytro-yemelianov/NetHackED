// NetHackED clean terminal: an 80x24 NetHack-style screen driven only by the
// keyboard. Line 0 is the message line, lines 1-21 the map, 22-23 status.
// URL options: ?pack=<bundled pack id>  ?lang=uk  ?seed=<n>

import { wasm, term, pixel, params, LANG } from './env.js';
import { state } from './state.js';
import { COLS, STR, ROLES, PETS } from './strings.js';
import { beginEnd, commandOf, itemList, showPages, openPages, nextPage, arrowKey, keyLabel, runCommand, askPending, promptKey, runNamed, extKey, startExt, prevMessage, helpPages } from './prompt.js';
import { draw } from './draw.js';
import { saves, readSave, forgetSave } from './saves.js';
import { setEndContext, downloadDumplog } from './records.js';
import { latinKey } from './layout.js';
import { forgetSeed, startClock, packBytes } from './start.js';
import { choiceBegun, choiceDrop, choiceKey, choicePet, choiceRole, choiceSession } from './choice.js';
import { fpCommand, fpDying, fpHallKey, fpHallShown, fpHurry, fpKey, fpSmall, fpStart, fpToggle } from './fp.js';
import { soundKey } from './sound.js';
import { splashKey, splashStart } from './splash.js';
import { mapFrame } from './minimap.js';
import { panelToggle } from './panel.js';
import { helpKey, helpOpen, helpStart, helpToggle } from './help.js';

// The hall has taken a hero.
function takeHero(i) {
  choiceRole(ROLES[i][0]);
  draw();
}

let starting = false; // the choice is made and the ruleset is on its way

async function startGame() {
  starting = true;
  try {
    try {
      state.session = choiceSession(await packBytes());
      state.message = '';
    } catch (e) {
      state.session = choiceSession(null);
      state.message = STR.packFail(e.message || e);
      state.packLabel = '';
    }
  } finally {
    starting = false;
  }
  forgetSeed();
  // Dev mode (`?dev=1`) allows the `stage` action: session.step('stage', json).
  if (params.get('dev') === '1') state.session.setDev(true);
  setEndContext(state.session);
  state.over = null;
  state.messages = [];
  state.prev = null;
  state.pickMessage = '';
  const clock = startClock(state.session);
  const lines = state.message ? clock : [...JSON.parse(state.session.welcomeJson()), ...clock];
  if (lines.length) greet(lines);
  state.mode = 'play';
  draw();
}

// F2 / F3 / F4: display system, palette, visual effects (pixel renderer only).
function onDisplayKey(key) {
  if (key === 'F8' || key === 'F9') {
    const flag = key === 'F8' ? 'showTime' : 'showExp';
    state[flag] = !state[flag];
    try { localStorage.setItem(key === 'F8' ? 'nethacked.time' : 'nethacked.exp', state[flag] ? '1' : '0'); } catch { /* storage unavailable */ }
    draw();
    return true;
  }
  if (!pixel) return false;
  const label = key === 'F2' ? pixel.cycleSystem() : key === 'F3' ? pixel.cyclePalette() : key === 'F4' ? pixel.cycleEffects() : null;
  if (label === null) return false;
  try { localStorage.setItem('nethacked.pixel', JSON.stringify(Array.from(pixel.state()))); } catch { /* storage unavailable */ }
  if (state.mode !== 'pick') state.message = label;
  draw();
  return true;
}

// Whether the keys are the letters of a line (a name, a search text), not commands.
function typing() {
  const p = state.mode === 'prompt' && state.pending;
  return Boolean(p) && (p.kind === 'Text' || typeof p.search === 'string');
}

// The key of a keydown, as C sees it: Ctrl+letter is a control character,
// Alt+letter is the letter | 0x80 (e.key is unreliable under Alt).
function keyOf(e) {
  if (e.metaKey) return null;
  if (e.altKey) {
    if (!/^Key[A-Z]$/.test(e.code)) return null;
    const c = e.shiftKey ? e.code[3] : e.code[3].toLowerCase();
    return String.fromCharCode(c.charCodeAt(0) | 0x80);
  }
  if (e.ctrlKey) {
    const c = latinKey(e);
    if (c === '_') return '\x1f'; // C('_'): retravel
    return /^[a-z]$/i.test(c) ? String.fromCharCode(c.toUpperCase().charCodeAt(0) & 0x1f) : null;
  }
  return arrowKey(typing() ? e.key : latinKey(e));
}

// Continue a saved game: the save is deleted once restored (C `dorecover`
// removes the file); a refused restore shows the engine's message.
function continueGame(name) {
  try {
    const bytes = readSave(name);
    const r = wasm.restoreSave(bytes);
    forgetSave(name);
    choiceDrop();
    state.session = r.take();
    if (params.get('dev') === '1') state.session.setDev(true);
    setEndContext(state.session);
    state.over = null;
    state.messages = [];
    state.prev = null;
    greet([...JSON.parse(r.greetingJson()), ...startClock(state.session)]);
    state.pickMessage = '';
    state.mode = 'play';
    askPending();
  } catch (e) {
    state.pickMessage = String(e.message || e);
  }
}

// A key of the start screen: a saved game, the pet, else the choice of a character. `p` changes
// the pet before the questions, as the hall's line says. A question the hall hides takes no key.
function pickKey(key) {
  if (starting) return;
  if (key === '=' || (key === 'p' && !choiceBegun())) {
    state.pet = (state.pet + 1) % PETS.length;
    choicePet();
    return;
  }
  const at = key.charCodeAt(0) - 49;
  if (key.length === 1 && at >= 0 && at < saves().length) return continueGame(saves()[at]);
  if (fpHallShown()) return;
  if (choiceKey(key)) startGame();
}

function openHelp(pages) {
  openPages(pages);
  state.mode = 'overlay';
}

// Engine lines as top-line pages, --More-- between them (C `update_topl`).
function greet(lines) {
  showPages(JSON.parse(state.session.packJson(JSON.stringify(lines), COLS)), false);
}

function playKey(key) {
  state.message = '';
  const cmd = commandOf(key);
  if (!cmd && key === '?') openHelp(helpPages());
  else if (!cmd && key === '#') startExt();
  else if (cmd) fpCommand(cmd, () => runCommand(cmd), draw);
  else if (key !== 'Escape') state.message = STR.unknown(keyLabel(key));
}

function modalKey(key) {
  if (state.messages.length) {
    // --More--: any key advances.
    state.messages.shift();
    if (!state.messages.length && state.mode === 'over') beginEnd();
  } else if (state.mode === 'saved') {
    endGame();
    state.pickMessage = state.bye;
  } else if (state.mode === 'over') beginEnd();
  else if (state.mode === 'ended') {
    if (key === 'd') downloadDumplog(state.over.dumplog, state.over.name);
    else endGame();
  } else if (state.mode === 'overlay') {
    if (!nextPage(key)) state.mode = 'play';
  } else if (state.mode === 'prompt' && state.overlay && state.pending.kind !== 'Page') nextPage(key);
  else if (state.mode === 'prompt') (state.pending.ext ? extKey : promptKey)(key);
  else return false;
  return true;
}

function endGame() {
  state.mode = 'pick';
  state.session = null;
}

function onKey(e) {
  // the touch bar's line types for itself; the sound's controls have keys of their own
  if (soundKey(e) || e.target.closest?.('.project-links a') || e.target.id === 'touch-line') return;
  if (splashKey(e, draw)) return;
  if (!e.metaKey && fpDying()) {
    e.preventDefault();
    return;
  }
  if (!['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) fpHurry();
  if (e.key === 'F1') {
    e.preventDefault();
    if (!e.repeat) helpToggle(draw);
    return;
  }
  if (helpOpen() && !/^F\d+$/.test(e.key)) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    e.preventDefault();
    helpKey(latinKey(e), draw);
    return;
  }
  if (onDisplayKey(e.key)) {
    e.preventDefault();
    return;
  }
  const window_ = { F6: fpToggle, F7: fpSmall, F10: panelToggle }[e.key];
  if (window_) {
    e.preventDefault();
    if (!e.repeat) window_(draw);
    return;
  }
  if (state.mode === 'pick' && !e.ctrlKey && !e.metaKey && !e.altKey && fpHallKey(latinKey(e), takeHero, draw)) {
    e.preventDefault();
    return;
  }
  const byFacing = fpKey(e);
  if (byFacing === '') {
    e.preventDefault();
    return;
  }
  const key = byFacing ?? keyOf(e);
  const named = ['Escape', 'Enter', 'Backspace', ...(itemList() ? ['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End'] : [])];
  if (key === null || (key.length > 1 && !named.includes(key))) return;
  e.preventDefault();
  if (state.mode === 'pick') pickKey(key);
  else if (state.mode === 'prev' && key === '\x10') prevMessage();
  else if (modalKey(key)) {
    /* handled */
  } else {
    state.mode = 'play';
    state.prev = null;
    playKey(key);
  }
  draw();
}

window.addEventListener('keydown', onKey);
window.addEventListener('nh-command', (e) => {
  fpHurry();
  if (state.mode !== 'play' && state.mode !== 'prev') return;
  state.mode = 'play';
  state.prev = null;
  state.message = '';
  fpCommand(e.detail, () => runNamed(e.detail), draw);
  draw();
});
window.addEventListener('nh-redraw', draw);

if (pixel) {
  const t0 = performance.now();
  const loop = (now) => {
    if (pixel.frame((now - t0) / 1000)) mapFrame();
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
}

try { state.showTime = localStorage.getItem('nethacked.time') !== '0'; state.showExp = localStorage.getItem('nethacked.exp') === '1'; } catch { /* storage unavailable */ }
const packParam = params.get('pack');
if (packParam) state.packLabel = packParam;
splashStart(draw);
draw();
fpStart(draw, takeHero);
helpStart(draw);
const handbook = document.getElementById('handbook-link');
handbook.textContent = STR.handbook;
if (LANG === 'uk') handbook.search = '?lang=uk';
term.focus();
