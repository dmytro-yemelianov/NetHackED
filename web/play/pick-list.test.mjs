// node --test web/play/pick-list.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { moved, pickRows, windowed, windowLeft } from './pick-list.js';

const it = (letter) => ({ letter, index: 0, name: `thing ${letter}` });
const words = { hands: 'bare hands', whole: 'the whole pack', fit: 'only what fits' };
const keys = (item, text, whole) => pickRows(item, text, whole, words).map((r) => r.key).join('');

test('the list has what fits, then the way to the whole pack and back', () => {
  const item = { candidates: [it('a'), it('c')], all: [it('a'), it('b'), it('c')] };
  assert.equal(keys(item, 'Throw? [ac or ?*]', false), 'ac*');
  assert.equal(keys(item, 'Throw? [ac or ?*]', true), 'abc?');
  const every = { candidates: [it('a')], all: [it('a')] };
  assert.equal(keys(every, 'Drop? [a or ?*]', false), 'a', 'nothing more to show');
});

test('bare hands are a row where C offers them', () => {
  const item = { candidates: [it('a')], all: [it('a'), it('b')] };
  assert.equal(keys(item, 'What do you want to wield? [- a or ?*]', false), '-a*');
  assert.equal(keys(item, 'What do you want to wield? [- or ?*]', false), '-a*');
  assert.equal(keys(item, 'Really - so? [a or ?*]', false), 'a*');
});

test('only a thing has a picture', () => {
  const item = { candidates: [it('a')], all: [it('a'), it('b')] };
  const rows = pickRows(item, '[- a or ?*]', false, words);
  assert.deepEqual(rows.map((r) => r.thing), ['', 'a', '']);
  assert.equal(rows[1].text, 'a - thing a');
});

test('the arrows go round, the pages stop at the ends', () => {
  assert.equal(moved('ArrowDown', 0, 3), 1);
  assert.equal(moved('ArrowDown', 2, 3), 0);
  assert.equal(moved('ArrowUp', 0, 3), 2);
  assert.equal(moved('PageDown', 0, 30), 10);
  assert.equal(moved('PageDown', 25, 30), 29);
  assert.equal(moved('PageUp', 3, 30), 0);
  assert.equal(moved('Home', 7, 30), 0);
  assert.equal(moved('End', 7, 30), 29);
  assert.equal(moved('x', 7, 30), null);
  assert.equal(moved('ArrowDown', 0, 0), 0);
});

test('a window of a long list always holds the picked row', () => {
  for (let at = 0; at < 53; at++) {
    const from = windowed(at, 53, 20);
    assert.ok(from >= 0 && from <= at && at < from + 20 && from + 20 <= 53, `${at}: ${from}`);
  }
  assert.equal(windowed(2, 5, 20), 0);
});

test('a window is as wide as its lines, at the right; a tall one takes the screen', () => {
  assert.equal(windowLeft(['12345', '123'], 80), 73);
  assert.equal(windowLeft(['x'.repeat(100)], 80), 0);
  assert.equal(windowLeft(Array(22).fill('x'), 80), 0);
});
