// node --test web/handbook/spell.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { buildDb } from './data.js';
import { parseHash, spellHref } from './route.js';
import { answerModel, armourOf, asked, changed, DEFAULTS, fill, SLOTS, toQuery } from './spell-model.js';
import { UI } from './strings.js';

const db = buildDb((name) => JSON.parse(readFileSync(new URL(name, import.meta.url))));

test('an address keeps the form, and the query has the types the calculator reads', () => {
  const values = fill({ int: '18', wis: '9', suit: 'PLATE_MAIL', quarterstaff: '1', junk: 'x' });
  const route = parseHash(spellHref(changed(values)));
  assert.equal(route.view, 'spell');
  assert.deepEqual(fill(route.values), values);
  assert.deepEqual(toQuery(route.values), {
    role: 'WIZARD', level: 1, int: 18, wis: 9, skill: 'basic', suit: 'PLATE_MAIL',
    cloak: '', shield: '', helm: '', gloves: '', boots: '', quarterstaff: true,
  });
  assert.ok(!asked(DEFAULTS));
  assert.ok(asked(values));
  assert.ok(db.words.role[DEFAULTS.role]);
});

test('every slot has armour to choose, in both languages', () => {
  for (const lang of ['en', 'uk']) {
    for (const slot of Object.values(SLOTS)) assert.ok(armourOf(db, slot, lang).length > 0, slot);
    assert.ok(armourOf(db, 'cloak', lang).some(([id]) => id === 'ROBE'));
  }
});

test('an answer is links to entries, the surest spell first', () => {
  const answer = { spells: [
    { item: 'SPE_FIREBALL', level: 4, failure: 90 },
    { item: 'SPE_FORCE_BOLT', level: 1, failure: 3 },
  ] };
  for (const lang of ['en', 'uk']) {
    const m = answerModel(db, answer, lang);
    assert.equal(m.status, UI[lang].spell.listed(2));
    assert.deepEqual(m.spells.map((s) => [s.link.href, s.failure]), [
      ['#/item/SPE_FORCE_BOLT', 3], ['#/item/SPE_FIREBALL', 90],
    ]);
  }
});
