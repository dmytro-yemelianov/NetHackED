import test from 'node:test';
import assert from 'node:assert/strict';
import { WIDE, hallAct, hallHero, hallHints } from './hall-text.js';

test('the arrows go round, a letter and Enter take, the form keeps its keys', () => {
  assert.deepEqual(hallAct('ArrowLeft', 0, 9), { go: 8 });
  assert.deepEqual(hallAct('ArrowRight', 8, 9), { go: 0 });
  assert.deepEqual(hallAct('Enter', 4, 9), { take: 4 });
  assert.deepEqual(hallAct('b', 4, 9), { take: 1 });
  const { take } = hallAct('*', 4, 9);
  assert.ok(take >= 0 && take < 9);
  for (const key of ['p', '1', ' ', 'Escape', 'ArrowUp', 'j']) assert.equal(hallAct(key, 0, 9), null, key);
});

test('a hero is told by the first scene of their game', () => {
  const look = (key) => ({ key, ch: '@', color: 15 });
  const h = hallHero({
    hero: { face: look('hero:wizard:human'), hands: { main: look('obj:weapon:quarterstaff') } },
    creatures: [{ look: look('mon:newt') }, { look: look('mon:kitten'), pet: true }],
    hud: { status: ['Hero — Evoker        St:9 Dx:12', 'Dlvl:1  $:0'] },
  }, 'Wizard');
  assert.equal(h.pet.key, 'mon:kitten');
  assert.equal(h.main.key, 'obj:weapon:quarterstaff');
  assert.equal(h.off, null);
  assert.deepEqual(h.lines, ['Evoker St:9 Dx:12', 'Dlvl:1 $:0']);
  const en = hallHero({ hero: {}, hud: { status: ['Hero the Evoker  St:9'] } }, 'Wizard');
  assert.deepEqual([en.lines, en.pet, en.face], [['Evoker St:9'], null, null]);
});

test('no line is wider than the panel', () => {
  const str = { cont: 'continue', hallKeys: (pet) => `keys ${pet}` };
  const lines = hallHints(str, 'cat', ['A'.repeat(50), 'B'.repeat(50)], '');
  assert.equal(lines.length, 2);
  assert.ok(lines.every((l) => l.length <= WIDE));
});
