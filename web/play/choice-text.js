// The choice of a character on the 80x24 screen, as data: no page, no engine. The questions, their
// rows and letters are the engine's (C `genl_player_setup`); here they are only laid out.

export const PAGE = 17; // rows of a menu to a screen
const WIDTH = 76;

// `text` in lines no wider than the screen.
export function wrap(text, width = WIDTH) {
  const out = [''];
  for (const word of text.split(/(?<= )/)) {
    if (out[out.length - 1] && (out[out.length - 1] + word).trimEnd().length > width) out.push('');
    out[out.length - 1] += word;
  }
  return out.map((l) => l.trimEnd());
}

// The screen for `view` at `page`: `title` stands over the first question, which has no rows;
// `message` is the top line of a menu and `foot` closes both. `keys` maps a screen line to the
// key of the row on it.
export function choiceScreen(view, page, { title, message = '', foot, of }) {
  const keys = new Map();
  if (!view.lines.length) {
    const lines = [...title, ...wrap(view.prompt).map((l) => `  ${l}`), '', ...(message ? [`  ${message}`, ''] : []), ...foot];
    return { lines, keys, page: 0, pages: 1 };
  }
  const pages = Math.ceil(view.lines.length / PAGE);
  const at = Math.min(page, pages - 1);
  const lines = [message, ...wrap(view.prompt).map((l) => ` ${l}`), ''];
  for (const { key, text, on } of view.lines.slice(at * PAGE, (at + 1) * PAGE)) {
    if (key) keys.set(lines.length, key);
    lines.push(key ? `    ${key} ${on ? '+' : '-'} ${text}` : `  ${text}`);
  }
  lines.push(pages > 1 ? `  ${of(at + 1, pages)}  < >` : '');
  return { lines: [...lines, ...foot], keys, page: at, pages };
}

// The page a key turns to; null when the key is the question's. The space turns a page before
// the last, as in the terminal.
export function turn(key, page, pages) {
  if (key === '>' || (key === ' ' && page + 1 < pages)) return Math.min(page + 1, pages - 1);
  return key === '<' ? Math.max(page - 1, 0) : null;
}

// What the engine takes for a key of the page; null for one it has no use for.
export function choiceKeyOf(key) {
  const named = { Enter: '\n', Escape: '\x1b' }[key];
  return named ?? (key.length === 1 ? key : null);
}
