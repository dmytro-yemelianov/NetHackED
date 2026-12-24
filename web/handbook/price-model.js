// The price calculator as plain data: the form's values, the query `priceCandidates` of the
// game's wasm takes, and its answer in words. The prices themselves are the engine's.
import { entryHref } from './route.js';
import { UI } from './strings.js';

// Role is the new game's; the rest is an unremarkable hero. Price and charisma are asked.
export const DEFAULTS = {
  price: '', keeper: 'sells', per: 'stack', quantity: '1', charisma: '', level: '1', role: 'VALKYRIE',
  hunger: 'normal', angry: '', dunce_cap: '', shirt: '',
};
const NUMBERS = ['price', 'quantity', 'charisma', 'level'];
export const FLAGS = ['angry', 'dunce_cap', 'shirt'];
export const HUNGERS = ['satiated', 'normal', 'hungry', 'weak', 'fainting'];

// The values of the form over the defaults; an unknown name in an address is dropped.
export function fill(values) {
  return Object.fromEntries(Object.entries(DEFAULTS).map(([k, v]) => [k, values[k] ?? v]));
}

// What an address keeps: only what differs from the defaults.
export function changed(values) {
  return Object.fromEntries(Object.entries(values).filter(([k, v]) => v !== DEFAULTS[k]));
}

export const asked = (values) => values.price !== '' && values.charisma !== '';

// A keeper asking for a stack may name the price of one: C shk.c addtobill says "each" or "per".
export const perShown = (values) => values.keeper === 'sells' && Number(values.quantity) > 1;

// The query holds the price of the whole stack.
export function toQuery(values) {
  const v = fill(values);
  const q = { ...v };
  for (const k of NUMBERS) q[k] = Number(v[k]);
  for (const k of FLAGS) q[k] = v[k] !== '';
  if (perShown(v) && v.per === 'each') q.price *= q.quantity;
  delete q.per;
  return q;
}

function causeText(t, cause) {
  const p = t.price;
  const said = [
    cause.enchantment === undefined ? null : p.enchant(cause.enchantment),
    cause.surcharge === undefined ? null : cause.surcharge ? p.surcharge : p.noSurcharge,
    cause.priced_as_gem ? p.gem : null,
    cause.holy_or_unholy ? p.holy : null,
    cause.keepers ? p.someKeepers : null,
  ].filter(Boolean);
  return said.length ? said.join(', ') : p.plain;
}

// The answer of `priceCandidates` -> {status, matches: [{link, causes}]}.
export function answerModel(db, answer, lang) {
  const t = UI[lang];
  // C's spare looks have no name and no entry.
  const matches = answer.matches.filter((m) => db.item.has(m.item)).map((m) => ({
    link: { text: db.item.get(m.item).name[lang], href: entryHref('item', m.item) },
    causes: [...new Set(m.causes.map((c) => causeText(t, c)))],
  }));
  let status = matches.length ? t.price.fits(matches.length) : t.price.none;
  if (answer.note === 'angry') status = t.price.angryPays;
  return { status, matches };
}
