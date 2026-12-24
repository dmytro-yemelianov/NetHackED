// The price calculator's view: the form and its answers. The game's wasm is loaded when this
// view is first opened, not with the page.
import { answerModel, asked, changed, fill, FLAGS, HUNGERS, perShown, toQuery } from './price-model.js';
import { el } from './render.js';
import { priceHref } from './route.js';

// The deploy's build id, as the game's page takes it (web/play/env.js): a browser never pairs a
// cached old wasm module with new page code.
const BUILD = () => document.querySelector('meta[name="nethacked-build"]')?.content ?? 'dev';

let ready = null;
function loadCalculator() {
  ready ??= import(`../pkg/nethacked_wasm.js?v=${BUILD()}`)
    .then(async (wasm) => {
      await wasm.default({ module_or_path: new URL(`../pkg/nethacked_wasm_bg.wasm?v=${BUILD()}`, import.meta.url) });
      return { candidates: wasm.priceCandidates, limits: JSON.parse(wasm.priceLimits()) };
    })
    .catch((e) => {
      ready = null;
      throw e;
    });
  return ready;
}

function numberField(t, values, name, hint) {
  const input = el('input', { id: `p-${name}`, name, type: 'number', step: '1', inputmode: 'numeric', required: '' });
  input.value = values[name];
  return el('p', {}, el('label', { for: input.id }, t.price[name]), input,
    hint ? el('span', { class: 'hint' }, hint) : null);
}

function selectField(t, values, name, options, hint) {
  const select = el('select', { id: `p-${name}`, name },
    ...options.map(([value, text]) => el('option', { value }, text)));
  select.value = values[name];
  return el('p', {}, el('label', { for: select.id }, t.price[name]), select,
    hint ? el('span', { class: 'hint' }, hint) : null);
}

function radioField(t, values, name, codes) {
  const radio = (value) => {
    const input = el('input', { type: 'radio', name, value });
    input.checked = values[name] === value;
    return el('label', {}, input, ` ${t.price[value]}`);
  };
  return el('fieldset', { id: `p-${name}`, class: 'stack' }, el('legend', {}, t.price[name]), ...codes.map(radio));
}

function flagField(t, values, name) {
  const input = el('input', { type: 'checkbox', name, value: '1' });
  input.checked = values[name] !== '';
  return el('label', { class: 'check' }, input, ` ${t.price[name]}`);
}

function formNode(db, t, lang, values) {
  const roles = Object.entries(db.words.role).map(([code, w]) => [code, w[lang]]);
  return el('form', { id: 'price-form', 'aria-labelledby': 'price-title' },
    numberField(t, values, 'price'),
    radioField(t, values, 'keeper', ['sells', 'buys']),
    el('div', { class: 'pair' },
      numberField(t, values, 'quantity'),
      numberField(t, values, 'charisma'),
      numberField(t, values, 'level'),
      selectField(t, values, 'hunger', HUNGERS.map((h) => [h, t.price.hungers[h]]))),
    radioField(t, values, 'per', ['stack', 'each']),
    selectField(t, values, 'role', roles, t.price.roleHint),
    ...FLAGS.map((name) => flagField(t, values, name)),
    el('p', {}, el('button', { type: 'submit' }, t.price.submit)));
}

function formValues(form) {
  const data = new FormData(form);
  return fill(Object.fromEntries([...data].map(([k, v]) => [k, String(v)])));
}

function answerNodes(model) {
  return model.matches.map((m) => el('li', {},
    el('a', { href: m.link.href }, m.link.text),
    el('ul', {}, ...m.causes.map((c) => el('li', {}, c)))));
}

function assumedNode(t, max) {
  return el('section', {}, el('h3', {}, t.price.assumed),
    el('ul', {}, ...t.price.assumptions(max).map((a) => el('li', {}, a))));
}

// Puts the view into `view`. What happens is said between the form and its answers.
// `moved()` is called when the address changed.
export async function showPrice({ db, t, lang, view, moved }, routeValues) {
  const values = fill(routeValues);
  const form = formNode(db, t, lang, values);
  const answers = el('ul', { class: 'answers' });
  const assumed = el('div', {}, assumedNode(t));
  const said = el('p', { class: 'note', role: 'status' });
  const status = (text) => { said.textContent = text; };
  view.replaceChildren(el('h2', { id: 'price-title', tabindex: '-1' }, t.price.title),
    el('p', { class: 'note' }, t.price.intro), form, said, answers, assumed);
  const per = form.querySelector('#p-per');
  const showPer = () => { per.hidden = !perShown(formValues(form)); };
  showPer();
  const here = () => form.isConnected;
  let calculate = null;
  const run = () => {
    const now = formValues(form);
    history.replaceState(null, '', priceHref(changed(now)));
    moved();
    try {
      const answer = JSON.parse(calculate(JSON.stringify(toQuery(now))));
      const model = answerModel(db, answer, lang);
      answers.replaceChildren(...answerNodes(model));
      assumed.replaceChildren(assumedNode(t, answer.max_enchantment));
      status(model.status);
    } catch (e) {
      console.error(e);
      answers.replaceChildren();
      status(t.price.error);
    }
  };
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    if (calculate) run();
  });
  // An answer that no longer matches the form is taken away.
  form.addEventListener('input', () => {
    showPer();
    answers.replaceChildren();
    if (calculate) status('');
  });
  const button = form.querySelector('button');
  button.disabled = true;
  status(t.price.loading);
  try {
    const loaded = await loadCalculator();
    // the form's limits are the engine's
    for (const [name, range] of Object.entries(loaded.limits)) Object.assign(form.elements[name], range);
    calculate = loaded.candidates;
  } catch (e) {
    console.error(e);
    if (here()) status(t.price.failed);
    return;
  }
  if (!here()) return;
  button.disabled = false;
  status('');
  if (asked(formValues(form)) && form.checkValidity()) run();
}
