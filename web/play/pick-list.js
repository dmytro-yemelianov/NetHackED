// The list under "What do you want to throw?" (C getobj): its rows, and the row a key goes to.
// Pure decisions only. A row's `key` is what the prompt takes for it, `thing` the inventory
// letter whose picture the first-person view draws.

const row = (it) => ({ key: it.letter, thing: it.letter, text: `${it.letter} - ${it.name}` });

// What fits, or with `whole` all that is carried; then the row that turns to the other list. Bare
// hands are a row when C's brackets begin with them.
export function pickRows({ candidates, all }, text, whole, words) {
  const more = (key, what) => ({ key, thing: '', text: `${key} - ${what}` });
  const rows = (whole ? all : candidates).map(row);
  if (/\[-[^[\]]*\]\s*$/.test(text)) rows.unshift(more('-', words.hands));
  if (!whole && all.length > candidates.length) rows.push(more('*', words.whole));
  if (whole && candidates.length && all.length > candidates.length) rows.push(more('?', words.fit));
  return rows;
}

// The row after a key; null when the key does not move.
export function moved(key, at, length) {
  const last = Math.max(0, length - 1);
  if (key === 'ArrowDown') return at >= last ? 0 : at + 1;
  if (key === 'ArrowUp') return at <= 0 ? last : at - 1;
  const to = { PageDown: at + 10, PageUp: at - 10, Home: 0, End: last }[key];
  return to === undefined ? null : Math.max(0, Math.min(to, last));
}

// The first row of a window of `room` rows with row `at` in it.
export const windowed = (at, length, room) => Math.max(0, Math.min(at - Math.floor(room / 2), length - room));

// The first column of a window over the screen of `cols` columns: it stands at the right, and one
// that reaches the status lines takes the whole screen (C clears it).
export const windowLeft = (lines, cols) => (lines.length > 21 ? 0 : cols - Math.min(cols, Math.max(...lines.map((l) => l.length)) + 2));
