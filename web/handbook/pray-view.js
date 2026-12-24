// The prayer calculator's view: the conditions, and what a prayer under them brings.
import { fields, formEntries, showCalculator } from './calc-view.js';
import { ALIGNMENTS, ALTARS, answerModel, changed, fill, FLAGS, toQuery, TROUBLES } from './pray-model.js';
import { el } from './render.js';
import { prayHref } from './route.js';

function formFields(t, values) {
  const w = t.pray;
  const f = fields('r', w, values);
  const choice = (name, codes, words, hint) => f.select(name, codes.map((c) => [c, words[c]]), hint);
  // a numeric keypad has no minus sign
  const signed = (name, hint) => {
    const field = f.number(name, hint);
    field.querySelector('input').removeAttribute('inputmode');
    return field;
  };
  return [
    el('div', { class: 'pair' },
      choice('alignment', ALIGNMENTS, w.alignments),
      choice('altar', ALTARS, w.altars)),
    ...FLAGS.map((name) => f.flag(name)),
    choice('trouble', TROUBLES, w.troubles),
    el('div', { class: 'pair' },
      signed('record', w.recordHint),
      signed('luck'),
      f.number('anger'),
      f.number('timeout', w.timeoutHint)),
  ];
}

function answerNodes(model) {
  return [
    ...model.notes.map((n) => el('p', {}, n)),
    ...model.lists.map((l) => el('section', { class: 'outcomes' }, el('h3', {}, l.title),
      el('ul', {}, ...l.lines.map((line) => el('li', {}, line))))),
  ];
}

export function showPray({ t, lang, view, moved }, routeValues) {
  const values = fill(routeValues);
  return showCalculator({
    view, moved, id: 'pray', words: t.pray, now: () => true,
    read: (form) => fill(formEntries(form)),
    form: formFields(t, values),
    href: (v) => prayHref(changed(v)),
    load: (wasm) => ({
      limits: JSON.parse(wasm.prayerLimits()),
      ask: (v) => {
        const model = answerModel(JSON.parse(wasm.prayerForecast(JSON.stringify(toQuery(v)))), lang);
        return { status: model.status, nodes: answerNodes(model) };
      },
    }),
  });
}
