// node --test web/js/question.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { keyAnswer, rowOfKey, menuAnswer, menuEntries, lineAnswer, botAnswer, QUIT, words } from './question.js';

const yn = { kind: 'YesNo', rows: [] };
const ynq = { kind: 'YesNoQuit', rows: [] };
const menu = { kind: 'Menu', rows: [{ letter: 'a' }, { letter: 'c' }, { letter: 'f' }] };

test('keys answer a yes/no question; q only where the engine has it', () => {
  assert.deepEqual(keyAnswer(yn, 'y'), { act: 'answer', arg: 'y' });
  assert.deepEqual(keyAnswer(yn, 'N'), { act: 'answer', arg: 'n' });
  assert.equal(keyAnswer(yn, 'q'), null);
  assert.deepEqual(keyAnswer(ynq, 'q'), { act: 'answer', arg: 'q' });
  assert.equal(keyAnswer(yn, 'x'), null);
});

test('Escape quits every kind', () => {
  for (const q of [yn, ynq, menu, { kind: 'Text', rows: [] }]) assert.deepEqual(keyAnswer(q, 'Escape'), QUIT);
});

test('a menu key is a row, not an answer', () => {
  assert.equal(keyAnswer(menu, 'a'), null);
  assert.equal(rowOfKey(menu, 'c'), 1);
  assert.equal(rowOfKey(menu, 'z'), -1);
  assert.equal(rowOfKey(yn, 'y'), -1);
});

test('ticked rows make the answer text, in row order, once', () => {
  assert.deepEqual(menuAnswer([2, 0, 2]), { act: 'answer', arg: '0 2' });
  assert.deepEqual(menuAnswer([]), QUIT);
});

test('a line goes as typed; a blank one is an empty line, not a quit', () => {
  assert.deepEqual(lineAnswer('2 blessed scrolls'), { act: 'answer', arg: '2 blessed scrolls' });
  assert.deepEqual(lineAnswer(''), { act: 'answer', arg: '' });
  assert.deepEqual(lineAnswer('  '), { act: 'answer', arg: '  ' });
});

test('the arena answers as the Rust bots do', () => {
  assert.equal(botAnswer(ynq).arg, 'y');
  assert.equal(botAnswer(yn).arg, 'n');
  assert.deepEqual(botAnswer(menu), QUIT);
  assert.deepEqual(botAnswer({ kind: 'Text', rows: [] }), QUIT);
});

test('the page words exist in both languages', () => {
  assert.deepEqual(Object.keys(words('en')), Object.keys(words('uk')));
  assert.equal(words('xx').ok, 'OK');
});

test('the titles of a menu stand before their rows and take no number', () => {
  const q = { kind: 'Menu', rows: [{ letter: 'a' }, { letter: 'b' }], heads: [[0, 'Used'], [1, 'Unpaid']] };
  assert.deepEqual(menuEntries(q), [{ title: 'Used' }, { row: q.rows[0], i: 0 }, { title: 'Unpaid' }, { row: q.rows[1], i: 1 }]);
  assert.deepEqual(menuEntries(menu).map((e) => e.i), [0, 1, 2]);
});
