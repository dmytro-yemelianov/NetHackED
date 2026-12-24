// node --test web/handbook/model.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { buildDb } from './data.js';
import { entryModel } from './model.js';
import { parseHash } from './route.js';
import { UI } from './strings.js';

const db = buildDb((name) => JSON.parse(readFileSync(new URL(name, import.meta.url))));
const model = (kind, id, lang = 'en') => entryModel(db, kind, id, lang);

function sections(list) {
  return list.flatMap((s) => [s, ...sections(s.sections ?? [])]);
}
const parts = (m) => sections(m.sections).flatMap((s) => [
  ...(s.rows ?? []).flatMap((r) => r.parts), ...(s.list ?? []).flat(),
]);
const text = (m) => parts(m).map((p) => p.text ?? p).join('\n');
const named = (m, title) => sections(m.sections).find((s) => s.title === title);

// A word that data/ lacks makes the model throw, so this is also "never a raw code".
test('every entry builds in both languages, and its links lead to entries', () => {
  for (const lang of ['en', 'uk']) {
    for (const e of db.entries) {
      const m = model(e.kind, e.id, lang);
      assert.equal(m.title, e.name[lang]);
      for (const p of parts(m)) {
        if (typeof p === 'string') {
          assert.doesNotMatch(p, /undefined|NaN|\[object|\b[A-Z]{3,}_[A-Z_]+\b|\b[a-z]+_[a-z_]+\b/, `${e.id}: ${p}`);
        } else {
          const route = parseHash(p.href);
          assert.ok(db[route.kind].has(route.id), `${e.id} -> ${p.href}`);
          assert.ok(p.text);
        }
      }
    }
  }
});

test('an artifact links to its base item, and the item back', () => {
  assert.ok(parts(model('artifact', 'EXCALIBUR')).some((p) => p.href === '#/item/LONG_SWORD'));
  assert.ok(parts(model('item', 'LONG_SWORD')).some((p) => p.href === '#/artifact/EXCALIBUR'));
});

test('a level and what is always on it link both ways', () => {
  assert.ok(parts(model('level', 'oracle')).some((p) => p.href === '#/monster/ORACLE'));
  assert.ok(parts(model('monster', 'ORACLE')).some((p) => p.href === '#/level/oracle'));
  assert.ok(parts(model('item', 'STATUE')).some((p) => p.href === '#/level/oracle'));
});

test('depths are seen at, over the stated number of games', () => {
  const m = model('level', 'oracle');
  assert.match(text(m), /depth 5\n — in \d+ of 200 games/);
  assert.equal(named(m, UI.en.sec.depth).note, UI.en.seenAt(db.seeds.first, db.seeds.count));
});

test('an entry without a note says so, and a note names who checked it', () => {
  assert.equal(named(model('item', 'LONG_SWORD'), 'What it does').note, UI.en.noNote);
  const noted = { ...db, notes: { items: { LONG_SWORD: { en: 'Cuts.', uk: 'Рубає.', checked_by: 'A', checked: '2026-12-24' } }, artifacts: {} } };
  const s = named(entryModel(noted, 'item', 'LONG_SWORD', 'uk'), 'Що робить');
  assert.deepEqual(s.list, [['Рубає.']]);
  assert.match(s.note, /A, 2026-12-24/);
});

test('each written note is about a listed entry and says who checked it', () => {
  for (const [group, kind] of [['items', 'item'], ['artifacts', 'artifact']]) {
    for (const [id, note] of Object.entries(db.notes[group])) {
      assert.ok(db[kind].has(id), `${group} ${id}`);
      for (const k of ['en', 'uk', 'checked_by', 'checked']) assert.ok(note[k], `${id}: ${k}`);
    }
  }
});

test('the two languages have the same page words', () => {
  const keys = (o, p = '') => Object.entries(o).flatMap(([k, v]) => (
    typeof v === 'object' ? keys(v, `${p}${k}.`) : [`${p}${k}`]));
  assert.deepEqual(keys(UI.uk), keys(UI.en));
});

test('an unknown entry has no model', () => {
  assert.equal(model('item', 'SC01'), null);
  assert.equal(model('level', 'nowhere'), null);
});

// C weapon.c dmgval adds 2d6 to a two-handed sword against a large monster.
test('a weapon is shown with the dice that dmgval adds', () => {
  assert.match(text(model('item', 'TWO_HANDED_SWORD')), /d12 against small monsters, d6\+2d6 against large ones/);
  assert.match(text(model('item', 'MORNING_STAR')), /d4\+d4 against small monsters, d6\+1 against large ones/);
});

// C spell.c study_book: 8 * oc_delay for a spell of level 7.
test('a spellbook shows its spell’s level and the turns of study', () => {
  const rows = model('item', 'SPE_FINGER_OF_DEATH').sections[1].rows.map((r) => `${r.label}: ${r.parts}`);
  assert.ok(rows.includes('Level of the spell: 7'), rows.join(', '));
  assert.ok(rows.includes('Turns to study it: 80'), rows.join(', '));
  assert.ok(!rows.some((r) => r.startsWith(UI.en.f.delay)));
});

// C eat.c intrinsic_possible: the floating eye gives telepathy, which is not in its mconveys.
test('what a corpse can give has the properties of its species’ flags', () => {
  assert.match(text(model('monster', 'FLOATING_EYE')), /^telepathy$/m);
  assert.match(text(model('monster', 'TENGU')), /^poison, teleportation, teleport control$/m);
  assert.match(text(model('monster', 'STONE_GIANT')), /strength$/m);
});

// C monsters.h G_NOCORPSE: nothing to eat, but for the globs of eat.c cpostfx.
test('a species that leaves no corpse has no row of what its corpse gives', () => {
  const rows = (id) => sections(model('monster', id).sections).flatMap((s) => s.rows ?? []);
  const gives = (id) => rows(id).some((r) => r.label === UI.en.f.conveys);
  for (const id of ['LICH', 'ARCH_LICH', 'LEMURE', 'FREEZING_SPHERE', 'GIANT_ZOMBIE', 'GIANT_MUMMY']) {
    assert.equal(gives(id), false, id);
  }
  for (const id of ['BLACK_PUDDING', 'GREEN_SLIME', 'FLOATING_EYE']) assert.equal(gives(id), true, id);
});
