// The choice of a character before a new game: one engine object (C `genl_player_setup`) asks in
// the page's language, takes the keys and at last becomes the game. The page holds no rule of who
// fits whom.
import { wasm, LANG, pixel } from './env.js';
import { state } from './state.js';
import { STR, PETS } from './strings.js';
import { saves } from './saves.js';
import { seedNow } from './start.js';
import { choiceKeyOf, choiceScreen, turn } from './choice-text.js';

let made = null, page = 0, begun = false, shown = null;

const make = (role) => new wasm.WasmChoice(seedNow(), STR.hero, PETS[state.pet], LANG, role);
const now = () => made ??= make('');

// Past the first screen: the hall gives way to the questions.
export const choiceBegun = () => begun;

export function choiceDrop() {
  made?.free();
  made = null;
  page = 0;
  begun = false;
}

function said() {
  const lines = JSON.parse(made.messagesJson());
  if (lines.length) state.pickMessage = lines.join(' ');
}

// The hall has taken a hero: the role is chosen, the rest is asked.
export function choiceRole(role) {
  choiceDrop();
  made = make(role);
  begun = true;
  said();
}

export const choicePet = () => made?.setPet(PETS[state.pet]);

function frame() {
  const games = saves().map((name, i) => `${i + 1} - ${STR.cont}: ${name}`).join('   ');
  const foot = [
    '',
    `  = - ${STR.pet}: ${STR.pets[PETS[state.pet]]}`,
    games && `  ${games}`,
    state.packLabel && `  ${STR.pack}: ${state.packLabel}`,
  ].filter((l, i) => i === 0 || l);
  if (!begun) foot.push('', `  ${STR.pickHint}`, ...(pixel ? [`  ${STR.displayKeys}`] : []));
  const title = ['', `  ${STR.tagline}`, '  from Yemelianov (Emelyanov Dmytro)', ''];
  return { title, foot, message: state.pickMessage, of: STR.pageOf };
}

// The screen's lines. A choice already made waits for its ruleset on the screen it left.
export function choiceLines() {
  const view = JSON.parse(now().viewJson());
  if (view) shown = choiceScreen(view, page, frame());
  return shown.lines;
}

// A key of the choice. True when the character is chosen; a choice that was left starts over.
export function choiceKey(key) {
  if (!shown) choiceLines();
  const to = turn(key, page, shown.pages);
  if (to !== null) {
    page = to;
    return false;
  }
  const given = choiceKeyOf(key);
  if (given === null) return false;
  const before = now().viewJson();
  state.pickMessage = '';
  const step = made.key(given);
  said();
  if (step === 'quit') choiceDrop();
  else if (step === 'asking' && made.viewJson() !== before) {
    // a tick keeps the page; another question starts at its first
    if (JSON.parse(before).prompt !== JSON.parse(made.viewJson()).prompt) page = 0;
    begun = true;
  }
  return step === 'done';
}

// The key of the row a tap fell on, if any.
export const choiceTapKey = (row) => shown?.keys.get(row) ?? null;

// What the touch bar offers while the choice waits.
export function choiceBarData() {
  const view = JSON.parse(now().viewJson());
  if (!view) return null;
  return {
    yesno: !view.lines.length,
    paged: (shown?.pages ?? 1) > 1,
    rows: view.lines.filter((l) => l.key).map((l) => l.key),
    pet: `${STR.pet}: ${STR.pets[PETS[state.pet]]}`,
    saved: saves(),
  };
}

// The chosen character's game, on the pack's ruleset when its `bytes` are given.
export function choiceSession(bytes) {
  const pack = bytes && wasm.WasmPack.fromNhpack(bytes); // a bad pack leaves the choice
  const chosen = made;
  made = null;
  choiceDrop();
  return pack ? chosen.intoPackSession(pack) : chosen.intoSession();
}

// The hero the game to come would give for `role`, the rest left to chance, for the hall's portrait.
export function heroSession(role, bytes) {
  const c = make(role);
  c.key('a');
  return bytes ? c.intoPackSession(wasm.WasmPack.fromNhpack(bytes)) : c.intoSession();
}
