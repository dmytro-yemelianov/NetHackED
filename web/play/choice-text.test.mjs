import test from 'node:test';
import assert from 'node:assert/strict';
import { PAGE, choiceKeyOf, choiceScreen, turn, wrap } from './choice-text.js';

const frame = { title: ['', '  title', ''], foot: ['', '  foot'], message: 'said', of: (n, m) => `(${n}/${m})` };
const rows = (n) => Array.from({ length: n }, (_, i) => ({ key: String.fromCharCode(97 + i), text: `row ${i}`, on: i === 0 }));

test('the first question stands under the title and has no rows', () => {
  const s = choiceScreen({ prompt: 'Shall I pick? [ynaq]', lines: [] }, 0, frame);
  assert.deepEqual(s.lines.slice(0, 4), ['', '  title', '', '  Shall I pick? [ynaq]']);
  assert.equal(s.keys.size, 0);
});

test('a menu keeps the letters of the engine and turns its pages within 24 rows', () => {
  const view = { prompt: 'Pick a role', lines: [{ key: null, text: 'head', on: false }, ...rows(PAGE + 3)] };
  const first = choiceScreen(view, 0, frame);
  assert.equal(first.pages, 2);
  assert.equal(first.lines[0], 'said');
  assert.equal(first.lines[3], '  head');
  assert.equal(first.lines[4], '    a + row 0');
  assert.equal(first.keys.get(4), 'a');
  assert.ok(first.lines.length <= 24);
  const second = choiceScreen(view, 5, frame);
  assert.equal(second.page, 1);
  assert.ok(second.lines.includes('  (2/2)  < >'));
});

test('the space turns a page before the last and answers on it', () => {
  assert.equal(turn(' ', 0, 2), 1);
  assert.equal(turn(' ', 1, 2), null);
  assert.equal(turn('>', 1, 2), 1);
  assert.equal(turn('<', 0, 2), 0);
  assert.equal(turn('a', 0, 2), null);
  assert.deepEqual([choiceKeyOf('Enter'), choiceKeyOf('Escape'), choiceKeyOf('v'), choiceKeyOf('ArrowUp')], ['\n', '\x1b', 'v', null]);
});

test('a long question is broken between words', () => {
  assert.deepEqual(wrap('one two three', 7), ['one two', 'three']);
});
