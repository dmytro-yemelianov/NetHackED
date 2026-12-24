// The spell calculator as plain data: the form's values, the query `spellFailures` of the
// game's wasm takes, and its answer in words. The numbers themselves are the engine's.
import { entryHref } from './route.js';
import { UI } from './strings.js';

export const DEFAULTS = {
  role: 'WIZARD', level: '1', int: '', wis: '', skill: 'basic',
  suit: '', cloak: '', shield: '', helm: '', gloves: '', boots: '', quarterstaff: '',
};
// The form's name of a slot -> the data's `armor_slot`.
export const SLOTS = { suit: 'suit', cloak: 'cloak', shield: 'shield', helm: 'helm', gloves: 'gloves', boots: 'boots' };
export const SKILLS = ['unskilled', 'basic', 'skilled', 'expert'];

export function fill(values) {
  return Object.fromEntries(Object.entries(DEFAULTS).map(([k, v]) => [k, values[k] ?? v]));
}

export function changed(values) {
  return Object.fromEntries(Object.entries(values).filter(([k, v]) => v !== DEFAULTS[k]));
}

export const asked = (values) => values.int !== '' && values.wis !== '';

export function toQuery(values) {
  const v = fill(values);
  return { ...v, level: Number(v.level), int: Number(v.int), wis: Number(v.wis), quarterstaff: v.quarterstaff !== '' };
}

// The armour of a slot as [id, name], by name.
export function armourOf(db, slot, lang) {
  return [...db.item.values()]
    .filter((i) => i.class === 'armor' && i.armor_slot === slot)
    .map((i) => [i.id, i.name[lang]])
    .sort((a, b) => a[1].localeCompare(b[1], lang));
}

// The answer of `spellFailures` -> {status, spells: [{link, level, failure}]}, the surest first.
export function answerModel(db, answer, lang) {
  const spells = answer.spells.filter((s) => db.item.has(s.item)).map((s) => ({
    link: { text: db.item.get(s.item).name[lang], href: entryHref('item', s.item) },
    level: s.level,
    failure: s.failure,
  }));
  spells.sort((a, b) => a.failure - b.failure || a.level - b.level || a.link.text.localeCompare(b.link.text, lang));
  return { status: UI[lang].spell.listed(spells.length), spells };
}
