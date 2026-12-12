// node --test web/js/inv-select.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { pickRow, actionIndex } from './inv-select.js';

// An unsorted pack: the rows are shown by class, so position != index.
const rows = [
  { index: 3, letter: 'd', name: 'a dagger' },
  { index: 0, letter: 'a', name: 'a long sword' },
  { index: 2, letter: 'c', name: 'a potion' },
  { index: 1, letter: 'b', name: 'a scroll' },
];

test('the action names the selected row, not its position', () => {
  assert.equal(actionIndex(rows, 'c'), '2');
  assert.equal(actionIndex(rows, 'd'), '3');
  assert.equal(pickRow(rows, 'b').name, 'a scroll');
});

test('the selection survives a list drawn anew in another order', () => {
  const again = [rows[2], rows[3], rows[0]];
  assert.equal(actionIndex(again, 'c'), '2');
  assert.equal(pickRow(again, 'c').name, 'a potion');
});

test('a letter that is gone falls back to the first row; an empty list has none', () => {
  assert.equal(actionIndex(rows, 'z'), '3');
  assert.equal(actionIndex([], 'a'), null);
});

test('the purse is a row with no index: no action names it', () => {
  const withPurse = [{ index: null, letter: '$', name: '5 gold pieces' }, ...rows];
  assert.equal(actionIndex(withPurse, '$'), null);
  assert.equal(actionIndex(withPurse, 'c'), '2');
});
