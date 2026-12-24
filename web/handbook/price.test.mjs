// node --test web/handbook/price.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { buildDb } from './data.js';
import { answerModel, asked, changed, DEFAULTS, fill, toQuery } from './price-model.js';
import { parseHash, priceHref } from './route.js';
import { UI } from './strings.js';

const db = buildDb((name) => JSON.parse(readFileSync(new URL(name, import.meta.url))));

test('an address keeps the form, and the query has the types the calculator reads', () => {
  const values = fill({ price: '40', charisma: '11', angry: '1', junk: 'x' });
  const route = parseHash(priceHref(changed(values)));
  assert.equal(route.view, 'price');
  assert.deepEqual(fill(route.values), values);
  assert.deepEqual(toQuery(route.values), {
    price: 40, keeper: 'sells', quantity: 1, charisma: 11, level: 1, role: 'VALKYRIE',
    hunger: 'normal', angry: true, dunce_cap: false, shirt: false,
  });
  assert.equal(parseHash('#/price').view, 'price');
  assert.ok(!asked(DEFAULTS));
  assert.ok(asked(values));
  assert.ok(db.words.role[DEFAULTS.role]);
});

test('an answer is links to entries with each cause in words', () => {
  const answer = { max_enchantment: 7, matches: [
    { item: 'SHURIKEN', causes: [{ enchantment: 1, surcharge: true }] },
    { item: 'DIAMOND', causes: [{ priced_as_gem: true, keepers: [0, 4] }] },
    { item: 'C_RATION', causes: [{}] },
  ] };
  for (const lang of ['en', 'uk']) {
    const p = UI[lang].price;
    const m = answerModel(db, answer, lang);
    assert.equal(m.status, p.fits(3));
    assert.equal(m.matches[0].link.href, '#/item/SHURIKEN');
    assert.deepEqual(m.matches[0].causes, [`${p.enchant(1)}, ${p.surcharge}`]);
    assert.deepEqual(m.matches[1].causes, [`${p.gem}, ${p.someKeepers}`]);
    assert.deepEqual(m.matches[2].causes, [p.plain]);
  }
});

test('no match and an angry buyer each say so', () => {
  assert.equal(answerModel(db, { matches: [] }, 'en').status, UI.en.price.none);
  assert.equal(answerModel(db, { matches: [], note: 'angry' }, 'en').status, UI.en.price.angryPays);
});

// C shk.c addtobill: the keeper names the price of one of a stack.
test('a price for each is that of the whole stack in the query, and in no other case', () => {
  const values = fill({ price: '20', quantity: '2', charisma: '11', per: 'each' });
  assert.equal(toQuery(values).price, 40);
  assert.ok(!('per' in toQuery(values)));
  assert.equal(toQuery({ ...values, per: 'stack' }).price, 20);
  assert.equal(toQuery({ ...values, keeper: 'buys' }).price, 20);
  assert.equal(toQuery({ ...values, quantity: '1' }).price, 20);
  assert.deepEqual(fill(parseHash(priceHref(changed(values))).values), values);
});
