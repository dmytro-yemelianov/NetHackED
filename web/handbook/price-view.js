// The price calculator's view: the form and its answers.
import { fields, formEntries, showCalculator } from './calc-view.js';
import { answerModel, asked, changed, fill, FLAGS, HUNGERS, perShown, toQuery } from './price-model.js';
import { el } from './render.js';
import { priceHref } from './route.js';

function formFields(db, t, lang, values) {
  const f = fields('p', t.price, values);
  const roles = Object.entries(db.words.role).map(([code, w]) => [code, w[lang]]);
  return [
    f.number('price'),
    f.radio('keeper', ['sells', 'buys']),
    el('div', { class: 'pair' },
      f.number('quantity'),
      f.number('charisma'),
      f.number('level'),
      f.select('hunger', HUNGERS.map((h) => [h, t.price.hungers[h]]))),
    f.radio('per', ['stack', 'each']),
    f.select('role', roles, t.price.roleHint),
    ...FLAGS.map((name) => f.flag(name)),
  ];
}

const formValues = (form) => fill(formEntries(form));

function answerNodes(model) {
  return [el('ul', { class: 'answers' }, ...model.matches.map((m) => el('li', {},
    el('a', { href: m.link.href }, m.link.text),
    el('ul', {}, ...m.causes.map((c) => el('li', {}, c))))))];
}

export function showPrice({ db, t, lang, view, moved }, routeValues) {
  const values = fill(routeValues);
  const words = { ...t.price, assumptions: () => t.price.assumptions() };
  return showCalculator({
    view, moved, id: 'price', words, read: formValues, now: asked,
    form: formFields(db, t, lang, values),
    href: (v) => priceHref(changed(v)),
    edited: (form) => { form.querySelector('#p-per').hidden = !perShown(formValues(form)); },
    load: (wasm) => ({
      limits: JSON.parse(wasm.priceLimits()),
      ask: (v) => {
        const answer = JSON.parse(wasm.priceCandidates(JSON.stringify(toQuery(v))));
        const model = answerModel(db, answer, lang);
        return { status: model.status, nodes: answerNodes(model), assumed: t.price.assumptions(answer.max_enchantment) };
      },
    }),
  });
}
