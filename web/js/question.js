// The engine's pending question, as the developer page answers it. Pure
// decisions only: the dialog and the session calls live in game.js.
// A question is `{ text, kind: 'YesNo'|'YesNoQuit'|'Text'|'Menu'|'Position', rows, heads }`
// (session.pendingQuestionJson()); an answer is `{ act, arg }` for doAction.

export const QUIT = { act: 'answer_quit', arg: null };

const say = (arg) => ({ act: 'answer', arg });

// A key pressed in the dialog: the answer it gives, or null when it is none.
// A menu row is toggled by its letter, not answered: see `rowOfKey`.
export function keyAnswer(q, key) {
  if (key === 'Escape') return QUIT;
  if (q.kind !== 'YesNo' && q.kind !== 'YesNoQuit') return null;
  const k = String(key).toLowerCase();
  if (k === 'y' || k === 'n') return say(k);
  if (k === 'q' && q.kind === 'YesNoQuit') return say('q');
  return null;
}

// The position of the menu row an engine letter names, or -1.
export function rowOfKey(q, key) {
  if (q.kind !== 'Menu') return -1;
  return q.rows.findIndex((r) => r.letter === key);
}

// A menu's lines in order: its rows, each under the titles the engine puts
// before it (`heads`, `[row, title]`: the bill's "Unpaid comestibles..."). A
// title is not a row: it cannot be ticked and takes no number.
export function menuEntries(q) {
  return q.rows.flatMap((row, i) => [
    ...(q.heads ?? []).filter(([at]) => at === i).map(([, title]) => ({ title })),
    { row, i },
  ]);
}

// Ticked rows (positions, from 0) to the `answer` text. None ticked: quit.
export function menuAnswer(ticked) {
  const rows = [...new Set(ticked)].sort((a, b) => a - b);
  return rows.length ? say(rows.join(' ')) : QUIT;
}

// A line typed in a text question, as it is. A blank line is an answer (the
// engine reads it as an empty line, C getlin), not Escape: only Escape quits.
export function lineAnswer(line) {
  return say(line);
}

// The arena's answer (the Rust bots, bot_step.rs): yes to yes/no/quit, no to
// a plain yes/no, quit to a line or a menu.
export function botAnswer(q) {
  if (q.kind === 'YesNoQuit') return say('y');
  if (q.kind === 'YesNo') return say('n');
  return QUIT;
}

// A position question is answered `x,y`, a square of the 80 by 21 map.
export const positionAnswer = ({ x, y }) => say(`${x},${y}`);

const COLNO = 80;
const ROWNO = 21;
const clamp = (v, n) => Math.min(n - 1, Math.max(0, v));

// The square under a click on the map's box (`rect`: its bounding box).
export function cellAt({ clientX, clientY }, rect) {
  return {
    x: clamp(Math.floor(((clientX - rect.left) / rect.width) * COLNO), COLNO),
    y: clamp(Math.floor(((clientY - rect.top) / rect.height) * ROWNO), ROWNO),
  };
}

const ARROWS = { ArrowLeft: 'h', ArrowDown: 'j', ArrowUp: 'k', ArrowRight: 'l' };

// One key on the map: `{ at }` the moved cursor, `{ pick }` a picked square
// (. , ; :, C getpos) or null. `dirOf`: the engine's key to [name, dx, dy];
// a capital moves 8 squares.
export function cursorKey(cursor, key, dirOf) {
  if (['.', ',', ';', ':'].includes(key)) return { pick: cursor };
  const k = ARROWS[key] ?? key;
  const d = k.length === 1 ? dirOf(k.toLowerCase()) : null;
  if (!d || !(d[1] || d[2])) return null;
  const n = k === k.toLowerCase() ? 1 : 8;
  return { at: { x: clamp(cursor.x + d[1] * n, COLNO), y: clamp(cursor.y + d[2] * n, ROWNO) } };
}

// The page's own words; the question's text comes from the engine.
export const WORDS = {
  en: { header: 'The game asks', yes: 'Yes', no: 'No', quit: 'Quit', ok: 'OK', close: 'Close' },
  uk: { header: 'Гра питає', yes: 'Так', no: 'Ні', quit: 'Вийти', ok: 'Гаразд', close: 'Закрити' },
};
export const words = (locale) => WORDS[locale] ?? WORDS.en;
