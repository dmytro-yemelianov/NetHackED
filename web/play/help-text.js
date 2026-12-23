// The keys' window as lines of text: no page, no engine.

const KEY = 12, WIDE = 78; // the keys' column, and a line's length

function wrap(text, cols) {
  const out = [''];
  for (const word of text.split(' ')) {
    const last = out.at(-1);
    if (last && last.length + 1 + word.length > cols) out.push(word);
    else out[out.length - 1] = last ? `${last} ${word}` : word;
  }
  return out;
}

// `[title, [[key, what it does], ...]]` sections as `{ text, head }` lines.
export function keyRows(sections) {
  return sections.flatMap(([title, keys], i) => [
    ...(i ? [{ text: '', head: false }] : []),
    { text: title, head: true },
    ...keys.flatMap(([key, what]) => wrap(what, WIDE - KEY - 2)
      .map((t, k) => ({ text: `  ${(k ? '' : key).padEnd(KEY)}${t}`, head: false }))),
  ]);
}

// The window of `room` lines whose first row is `top`, under a title that says how far it is.
export function helpPage(all, top, room, title) {
  const page = Math.max(1, room - 2);
  const from = Math.max(0, Math.min(top, all.length - page));
  const rows = all.slice(from, from + page);
  const far = `${from + rows.length}/${all.length}`;
  return {
    top: from,
    page,
    lines: [title.padEnd(WIDE - far.length) + far, '', ...rows.map((r) => r.text)],
    heads: [0, ...rows.flatMap((r, i) => (r.head ? [i + 2] : []))],
  };
}

// The first row after a key; null when the key closes the window.
export function scrolled(key, top, page, length) {
  const last = Math.max(0, length - page);
  const by = { ArrowDown: 1, ArrowUp: -1, j: 1, k: -1, PageDown: page, PageUp: -page, ' ': page, Home: -length, End: length }[key];
  if (by !== undefined) return key === ' ' && top >= last ? null : Math.max(0, Math.min(top + by, last));
  return ['Escape', 'Enter', 'q'].includes(key) ? null : top;
}
