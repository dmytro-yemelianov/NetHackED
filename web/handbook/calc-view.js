// What the calculators' views share: the fields of a form, the game's wasm, and the run of a
// form. The wasm is loaded when a calculator is first opened, not with the page.
import { el } from './render.js';

// The deploy's build id, as the game's page takes it (web/play/env.js): a browser never pairs a
// cached old wasm module with new page code.
const BUILD = () => document.querySelector('meta[name="nethacked-build"]')?.content ?? 'dev';

let ready = null;
export function loadWasm() {
  ready ??= import(`../pkg/nethacked_wasm.js?v=${BUILD()}`)
    .then(async (wasm) => {
      await wasm.default({ module_or_path: new URL(`../pkg/nethacked_wasm_bg.wasm?v=${BUILD()}`, import.meta.url) });
      return wasm;
    })
    .catch((e) => {
      ready = null;
      throw e;
    });
  return ready;
}

// The fields of one calculator: `id` starts each element's id, `words` holds the labels.
export function fields(id, words, values) {
  const labelled = (name, control, hint) => el('p', {}, el('label', { for: control.id }, words[name]), control,
    hint ? el('span', { class: 'hint' }, hint) : null);
  return {
    number(name, hint) {
      const input = el('input', { id: `${id}-${name}`, name, type: 'number', step: '1', inputmode: 'numeric', required: '' });
      input.value = values[name];
      return labelled(name, input, hint);
    },
    select(name, options, hint) {
      const select = el('select', { id: `${id}-${name}`, name },
        ...options.map(([value, text]) => el('option', { value }, text)));
      select.value = values[name];
      return labelled(name, select, hint);
    },
    radio(name, codes) {
      const radio = (value) => {
        const input = el('input', { type: 'radio', name, value });
        input.checked = values[name] === value;
        return el('label', {}, input, ` ${words[value]}`);
      };
      return el('fieldset', { id: `${id}-${name}`, class: 'stack' }, el('legend', {}, words[name]), ...codes.map(radio));
    },
    flag(name) {
      const input = el('input', { type: 'checkbox', name, value: '1' });
      input.checked = values[name] !== '';
      return el('label', { class: 'check' }, input, ` ${words[name]}`);
    },
  };
}

export function assumedNode(words, list) {
  return el('section', {}, el('h3', {}, words.assumed), el('ul', {}, ...list.map((a) => el('li', {}, a))));
}

// Puts a calculator into `view`. What happens is said between the form and its answers.
//   form      its fields (without the submit button), `read(form)` gives its values
//   href      the address of values; `moved()` is called when the address changed
//   load      (wasm) -> {limits, ask(values) -> {status, nodes, assumed?}}
//   now       whether the values as opened are a question already
export async function showCalculator({ view, moved, id, words, form, read, href, load, now, edited }) {
  const node = el('form', { id: `${id}-form`, class: 'calc', 'aria-labelledby': `${id}-title` }, ...form,
    el('p', {}, el('button', { type: 'submit' }, words.submit)));
  const answers = el('div', {});
  const assumed = el('div', {}, assumedNode(words, words.assumptions()));
  const said = el('p', { class: 'note', role: 'status' });
  const status = (text) => { said.textContent = text; };
  view.replaceChildren(el('h2', { id: `${id}-title`, tabindex: '-1' }, words.title),
    el('p', { class: 'note' }, words.intro), node, said, answers, assumed);
  edited?.(node);
  const here = () => node.isConnected;
  let calculator = null;
  const run = () => {
    const values = read(node);
    history.replaceState(null, '', href(values));
    moved();
    try {
      const answer = calculator.ask(values);
      answers.replaceChildren(...answer.nodes);
      if (answer.assumed) assumed.replaceChildren(assumedNode(words, answer.assumed));
      status(answer.status);
    } catch (e) {
      console.error(e);
      answers.replaceChildren();
      status(words.error);
    }
  };
  node.addEventListener('submit', (e) => {
    e.preventDefault();
    if (calculator) run();
  });
  // An answer that no longer matches the form is taken away.
  node.addEventListener('input', () => {
    edited?.(node);
    answers.replaceChildren();
    if (calculator) status('');
  });
  const button = node.querySelector('button');
  button.disabled = true;
  status(words.loading);
  try {
    const loaded = load(await loadWasm());
    // the form's limits are the engine's
    for (const [name, range] of Object.entries(loaded.limits)) Object.assign(node.elements[name], range);
    calculator = loaded;
  } catch (e) {
    console.error(e);
    if (here()) status(words.failed);
    return;
  }
  if (!here()) return;
  button.disabled = false;
  status('');
  if (now(read(node)) && node.checkValidity()) run();
}

export const formEntries = (form) => Object.fromEntries([...new FormData(form)].map(([k, v]) => [k, String(v)]));
