// node --test web/play/bar.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { barFor } from './bar.js';

const words = new Proxy({}, { get: (_, k) => k });
const state = (over) => ({ mode: 'play', messages: [], overlay: null, pending: null, ...over });
const prompt = (kind, body = {}) => state({ mode: 'prompt', pending: { kind, prompt: { kind: { [kind]: body } }, view: {} } });
const keys = (bar) => bar.keys.map((b) => b.key ?? b.cmd);

test('in play the buttons are commands by name, and #', () => {
  const b = barFor(state({}), words);
  assert.deepEqual(keys(b), ['chat', 'run', 'travel', 'retravel', 'inventorybill']);
  assert.deepEqual(b.pad.map((x) => x.cmd ?? x.key), ['inventory', 'pickup', 'drop', 'pay', '#']);
});

test('a yes/no question has a button for each of its choices', () => {
  assert.deepEqual(keys(barFor(prompt('YesNo', { choices: 'ynq' }), words)), ['y', 'n', 'q', 'Escape']);
  assert.deepEqual(barFor(prompt('YesNo', { choices: 'yn' }), words).keys.map((b) => b.label), ['yes', 'no', 'esc']);
});

test('a line, a direction, a square and an item have their controls', () => {
  assert.equal(barFor(prompt('Text'), words).kind, 'text');
  assert.equal(barFor(prompt('Direction'), words).pad.length, 11);
  assert.deepEqual(keys(barFor(prompt('Position'), words)), ['.', 'Escape']);
  const item = barFor(prompt('Item', { candidates: [{ letter: 'a' }, { letter: 'd' }] }), words);
  assert.deepEqual(item.pad.map((b) => b.key), ['a', 'd']);
});

test('--More-- and a text window come before the question; the picker has no bar', () => {
  assert.equal(barFor(state({ messages: ['x'] }), words).kind, 'page');
  assert.equal(barFor({ ...prompt('Item', { candidates: [] }), overlay: ['x'] }, words).kind, 'page');
  assert.equal(barFor(state({ mode: 'pick' }), words), null);
});

test('a menu keeps its pages, its page tick and its counts', () => {
  const menu = (mode, label) => state({ mode: 'prompt', pending: { kind: 'Menu', view: { label }, prompt: { kind: { Menu: { mode } } } } });
  assert.deepEqual(keys(barFor(menu('Any', [1, 2]), words)), ['^', '<', '>', '|', ',', 'Enter', 'Escape']);
  assert.deepEqual(keys(barFor(menu('One', null), words)), ['Enter', 'Escape']);
  assert.equal(barFor(menu('None', null), words).pad.length, 0);
});
