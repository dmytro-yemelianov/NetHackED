// node --test web/handbook/rates.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { buildDb } from './data.js';
import { entryModel } from './model.js';
import { ranges } from './model-rates.js';
import { search } from './search.js';
import { UI } from './strings.js';

const read = (name) => JSON.parse(readFileSync(new URL(name, import.meta.url)));
const db = buildDb(read);
const counts = read('data/counts.json');
const flat = (m) => m.sections.flatMap((s) => (s.list ?? []).map((parts) => parts.map((p) => p.text ?? p).join('')));
const rates = (kind, id, lang = 'en') => entryModel(db, kind, id, lang).sections.find((s) => s.title === UI[lang].sec.rates);

test('an entry says at which depths it turns up, and a count under ten is rare, not a number', () => {
  const d = counts.depths.find((x) => x.items.rates.length && x.items.rare.length);
  const [index, rate, margin] = d.items.rates[0];
  const id = counts.ids.items[index];
  const line = rates('item', id).list.find((p) => p[0].href === `#/depth/${d.depth}`);
  assert.equal(line.at(-1), ` — ${(rate * 100).toFixed(1)}%\u00a0±\u00a0${(margin * 100).toFixed(1)}`);
  const rareId = counts.ids.items[d.items.rare[0]];
  const s = rates('item', rareId);
  assert.ok(!s.list.some((p) => p[0].href === `#/depth/${d.depth}`));
  assert.ok(s.list.some((p) => String(p[0]).startsWith('Rare at depths:')));
});

test('the basis of a rate is said in the file’s numbers', () => {
  const { note } = rates('monster', 'NEWT');
  for (const word of [counts.levels, counts.role && 'Valkyrie', 'The Dungeons of Doom', 'from 1 to 28', counts.rare_below]) {
    assert.ok(note.includes(String(word)), `${word}: ${note}`);
  }
});

test('what is never counted says so', () => {
  assert.deepEqual(rates('monster', 'ORACLE').list, [[UI.en.neverSeen]]);
});

test('a depth lists what turns up there, commonest first, and links back', () => {
  const m = entryModel(db, 'depth', '5', 'uk');
  assert.equal(m.title, 'Глибина 5');
  const d = counts.depths.find((x) => x.depth === 5);
  assert.equal(flat(m).filter((l) => l.includes('%')).length,
    d.monsters.rates.length + d.items.rates.length + d.artifacts.rates.length);
  const shares = db.depth.get('5').monsters.rates.map((r) => r.rate);
  assert.deepEqual(shares, [...shares].sort((a, b) => b - a));
});

test('depths are found with the levels, in order', () => {
  const found = search(db.entries, '', 'level', 'en').filter((e) => e.kind === 'depth');
  assert.deepEqual(found.map((e) => e.id), counts.depths.map((d) => String(d.depth)));
  assert.equal(search(db.entries, 'глибина 12', '', 'uk')[0].id, '12');
});

test('runs of depths are written as ranges', () => {
  assert.equal(ranges([1, 2, 3, 7]), '1–3, 7');
  assert.equal(ranges([]), '');
});
