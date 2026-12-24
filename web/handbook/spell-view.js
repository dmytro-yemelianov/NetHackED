// The spell calculator's view: the form, and every spell with its chance to fail.
import { fields, formEntries, showCalculator } from './calc-view.js';
import { el } from './render.js';
import { spellHref } from './route.js';
import { answerModel, armourOf, asked, changed, fill, SKILLS, SLOTS, toQuery } from './spell-model.js';

function formFields(db, t, lang, values) {
  const w = t.spell;
  const f = fields('s', w, values);
  const roles = Object.entries(db.words.role).map(([code, r]) => [code, r[lang]]);
  return [
    f.select('role', roles),
    el('div', { class: 'pair' },
      f.number('level'),
      f.select('skill', SKILLS.map((s) => [s, w.skills[s]])),
      f.number('int'),
      f.number('wis')),
    el('div', { class: 'pair' },
      ...Object.entries(SLOTS).map(([name, slot]) => f.select(name, [['', w.nothing], ...armourOf(db, slot, lang)]))),
    f.flag('quarterstaff'),
  ];
}

function table(t, model) {
  const w = t.spell;
  return el('table', { class: 'spells' },
    el('thead', {}, el('tr', {}, ...[w.name, w.spellLevel, w.failure].map((h) => el('th', { scope: 'col' }, h)))),
    el('tbody', {}, ...model.spells.map((s) => el('tr', {},
      el('th', { scope: 'row' }, el('a', { href: s.link.href }, s.link.text)),
      el('td', {}, String(s.level)),
      el('td', {}, `${s.failure}%`)))));
}

export function showSpell({ db, t, lang, view, moved }, routeValues) {
  const values = fill(routeValues);
  return showCalculator({
    view, moved, id: 'spell', words: t.spell, now: asked,
    read: (form) => fill(formEntries(form)),
    form: formFields(db, t, lang, values),
    href: (v) => spellHref(changed(v)),
    load: (wasm) => ({
      limits: JSON.parse(wasm.spellLimits()),
      ask: (v) => {
        const model = answerModel(db, JSON.parse(wasm.spellFailures(JSON.stringify(toQuery(v)))), lang);
        return { status: model.status, nodes: [table(t, model)] };
      },
    }),
  });
}
