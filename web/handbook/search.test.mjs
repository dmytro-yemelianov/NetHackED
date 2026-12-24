// node --test web/handbook/search.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { buildDb } from './data.js';
import { entryHref, listHref, parseHash } from './route.js';
import { search } from './search.js';

const db = buildDb((name) => JSON.parse(readFileSync(new URL(name, import.meta.url))));
const ids = (q, kind, lang) => search(db.entries, q, kind, lang).map((e) => e.id);

test('a name is found in either language, whatever the page speaks', () => {
  for (const lang of ['en', 'uk']) {
    assert.equal(ids('long sword', '', lang)[0], 'LONG_SWORD');
    assert.equal(ids('Екскалібур', '', lang)[0], 'EXCALIBUR');
    assert.ok(ids('гігантський мураха', '', lang).includes('GIANT_ANT'));
  }
});

test('case, spaces, word order and the apostrophe do not matter', () => {
  assert.equal(ids('  LONG   Sword ', '')[0], 'LONG_SWORD');
  assert.ok(ids('healing potion', 'item').length > 0);
  const apostrophe = db.entries.find((e) => e.text.uk[0].includes("'"));
  assert.ok(ids(apostrophe.text.uk[0].replace("'", '’'), '').includes(apostrophe.id));
});

test('a male or female name finds the monster', () => {
  assert.ok(ids('dwarf lady', 'monster').length === 1);
});

test('the whole name comes before a part of one', () => {
  const found = ids('orc', 'monster');
  assert.equal(found[0], 'ORC');
  assert.ok(found.length > 1);
});

test('the filter keeps one kind', () => {
  for (const kind of ['item', 'monster', 'artifact', 'level']) {
    const found = search(db.entries, '', kind);
    // the depths are listed with the levels
    const depths = kind === 'level' ? db.depth.size : 0;
    assert.equal(found.length, db[kind].size + depths);
    assert.ok(found.every((e) => e.kind === kind || e.kind === 'depth'));
  }
  assert.equal(search(db.entries, '').length, db.entries.length);
  assert.deepEqual(ids('excalibur', 'monster'), []);
  assert.deepEqual(ids('no such thing at all', ''), []);
});

test('an item without a name is not listed', () => {
  assert.ok(!db.item.has('SC01'));
  assert.ok(db.entries.every((e) => e.name.en && e.name.uk));
});

test('every entry and every search has an address that reads back', () => {
  for (const e of db.entries) {
    assert.deepEqual(parseHash(entryHref(e.kind, e.id)), { view: 'entry', kind: e.kind, id: e.id });
  }
  assert.deepEqual(parseHash(listHref('сумка & co', 'item')), { view: 'list', q: 'сумка & co', kind: 'item' });
  assert.deepEqual(parseHash(''), { view: 'list', q: '', kind: '' });
  assert.deepEqual(parseHash('#/?k=nonsense'), { view: 'list', q: '', kind: '' });
  assert.deepEqual(parseHash('#/item/%E0%A4%A'), { view: 'list', q: '', kind: '' });
});
