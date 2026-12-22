// A button of the touch bar or of the panel: it sends a key the page already takes, or a command
// by its name. In the first-person view its words are in the engine's own letters.
import { wasm, LANG } from './env.js';
import { keyLabel } from './prompt.js';
import { fpLetters } from './fp.js';

const press = (spec) => window.dispatchEvent(new KeyboardEvent('keydown', { key: spec.key, code: spec.code ?? '', bubbles: true }));
const send = (name, detail) => window.dispatchEvent(new CustomEvent(name, { detail }));

// The key a command is bound to, as the help shows it; '' for none.
let keys = null;
export function keyOfCommand(name) {
  keys ??= Object.entries(JSON.parse(wasm.keymap_json())).map(([k, c]) => [JSON.stringify(c), keyLabel(k)]);
  const command = wasm.command_for_name_json(name, LANG);
  return keys.find(([c]) => c === command)?.[1] ?? '';
}

// `size`: the CSS pixels of one pixel of a letter; 0 for the page's own font.
function words(text, size, color) {
  const box = size ? fpLetters(text, color) : null;
  if (!box) {
    const s = document.createElement('span');
    s.textContent = text;
    return s;
  }
  Object.assign(box.style, { width: `${box.width * size}px`, height: `${8 * size}px`, imageRendering: 'pixelated' });
  return box;
}

export function button(spec, size = 0, hint = '') {
  const b = document.createElement('button');
  b.type = 'button';
  b.ariaLabel = spec.label;
  b.append(words(spec.label, size, '#d8d8d8'));
  if (hint) b.append(words(hint, size, '#ffd75f'));
  b.dataset[spec.cmd ? 'cmd' : 'key'] = spec.cmd ?? spec.key;
  // a button must not take the focus: the page reads the keyboard itself
  b.addEventListener('pointerdown', (e) => e.preventDefault());
  b.addEventListener('click', () => (spec.cmd ? send('nh-command', spec.cmd) : press(spec)));
  return b;
}
