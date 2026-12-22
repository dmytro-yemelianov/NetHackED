// The game's commands are Latin letters and signs. On a layout without them (Ukrainian, Greek) a
// key counts by its place: what a US keyboard has there.
const SIGNS = {
  Comma: ',<', Period: '.>', Semicolon: ';:', Quote: '\'"', BracketLeft: '[{', BracketRight: ']}',
  Backslash: '\\|', Backquote: '`~',
};

// The key of a keydown, or the Latin one at its place when it is a letter of another script.
export function latinKey(e) {
  if (e.key === '№') return '#'; // Shift+3 there
  if (!/^\p{L}$/u.test(e.key) || /^\p{Script=Latin}$/u.test(e.key)) return e.key;
  const letter = /^Key([A-Z])$/.exec(e.code)?.[1];
  // Caps Lock and Shift are in the key itself.
  if (letter) return e.key === e.key.toLowerCase() ? letter.toLowerCase() : letter;
  const sign = SIGNS[e.code];
  return sign ? sign[e.shiftKey ? 1 : 0] : e.key;
}
