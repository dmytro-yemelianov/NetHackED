// The hall of heroes: how a game begins in the first-person view. Each portrait is of the very
// hero the game would give (their face, gear, numbers and pet), as the engine makes them from the
// seed of the game to come. The map keeps NetHack's list of letters.
import { state } from './state.js';
import { STR, ROLES, PETS } from './strings.js';
import { saves } from './saves.js';
import { packBytes, seedNow } from './start.js';
import { heroSession } from './choice.js';
import { hallAct, hallHero, hallHints } from './hall-text.js';
import { MOUSE } from './env.js';

let at = 0, taking = false, made = null, bytes;

// The ruleset is there; without one the game's own is used, as a new game does.
export async function hallReady() {
  bytes = await packBytes().catch(() => null);
}

function heroes() {
  const of = `${seedNow()} ${state.pet}`;
  if (made?.of === of) return made.heroes;
  const list = ROLES.map(([role, label]) => {
    const s = heroSession(role, bytes);
    try {
      return hallHero(JSON.parse(s.sceneJson(false, false)), label);
    } finally {
      s.free();
    }
  });
  made = { of, heroes: list };
  return list;
}

// Shows the hall in the view.
export function hallShow(view) {
  // On a phone the bar's buttons say the rest.
  const hints = MOUSE.matches ? hallHints(STR, STR.pets[PETS[state.pet]], saves(), state.pickMessage) : [state.pickMessage].filter(Boolean);
  view.hall({ title: 'NetHackED', heroes: heroes(), hints }, at);
}

// What the bar's buttons say in the hall.
export const hallBarData = () => ({ pet: `${STR.pet}: ${STR.pets[PETS[state.pet]]}`, saved: saves() });

const wait = (ms) => new Promise((done) => { setTimeout(done, ms); });

// The eye goes to hero `i` and into the picture, and the questions about them begin.
async function take(view, i, begin, redraw) {
  taking = true;
  const far = i !== at;
  at = i;
  redraw();
  if (far) await wait(550);
  await wait(view.hallEnter());
  try {
    await begin(i);
  } finally {
    taking = false;
    redraw();
  }
}

// A key before the portraits. False when it is the form's: the pet, a saved game.
export function hallKey(view, key, begin, redraw) {
  if (taking) return true;
  const act = hallAct(key, at, ROLES.length);
  if (!act) return false;
  if (act.take !== undefined) take(view, act.take, begin, redraw);
  else {
    at = act.go;
    redraw();
  }
  return true;
}

// A tap on the portrait before the eye takes its hero; on another it goes there.
export function hallTap(view, e, begin, redraw) {
  const i = taking ? -1 : view.hallAt(e);
  if (i === at) take(view, i, begin, redraw);
  else if (i >= 0) {
    at = i;
    redraw();
  }
}
