// The keys' window: F1 or the `?` button. The commands come from the engine's own table, in its
// words; the keys that are the page's are here. `?` in a game keeps C's pages in the terminal.
import { wasm, LANG, term } from './env.js';
import { STR } from './strings.js';
import { keyLabel } from './prompt.js';

const el = (tag, props = {}, ...kids) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
};

function section(title, rows) {
  return el('section', {}, el('h2', { textContent: title }),
    el('dl', {}, ...rows.map(([k, t]) => el('div', {}, el('dt', {}, el('kbd', { textContent: k })), el('dd', { textContent: t })))));
}

const dialog = el('dialog', { id: 'help' });
document.body.append(dialog);
dialog.addEventListener('close', () => term.focus());
// A click beside the window closes it.
dialog.addEventListener('click', (e) => { if (e.target === dialog) dialog.close(); });

function fill() {
  const h = STR.help;
  const commands = JSON.parse(wasm.help_json(LANG)).map(([k, t]) => [keyLabel(k), t]);
  const close = el('button', { type: 'button', textContent: h.close });
  close.addEventListener('click', () => dialog.close());
  dialog.replaceChildren(el('div', { className: 'help-body' },
    el('header', {}, el('h1', { textContent: h.title }), close),
    section(h.windows, h.windowKeys), section(h.fp, h.fpKeys), section(h.map, h.mapKeys), section(h.commands, commands)));
  dialog.setAttribute('aria-label', h.title);
}

export const helpOpen = () => dialog.open;

export function helpToggle() {
  if (dialog.open) return dialog.close();
  if (!dialog.firstChild) fill();
  dialog.showModal();
}

export function helpStart() {
  const b = document.getElementById('help-open');
  b.title = b.ariaLabel = STR.help.title;
  b.addEventListener('click', () => { b.blur(); helpToggle(); });
}
