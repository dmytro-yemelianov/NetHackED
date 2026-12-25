// node --test web/play/bar.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { barFor } from './bar.js';

const words = new Proxy({}, { get: (_, k) => k });
const state = (over) => ({ mode: 'play', messages: [], overlay: null, pending: null, ...over });
const prompt = (kind, body = {}) => state({ mode: 'prompt', pending: { kind, prompt: { kind: { [kind]: body } }, view: {} } });
const keys = (bar) => bar.keys.map((b) => b.key ?? b.cmd);

test('in play the buttons are commands by name, and #: what fits now comes first', () => {
  const b = barFor(state({ actions: ['up', 'pickup', 'eat'] }), words);
  assert.deepEqual(keys(b), ['travel', 'retravel', 'run', 'inventory', '#']);
  assert.deepEqual(b.pad.map((x) => x.cmd ?? x.key), ['up', 'pickup', 'eat', 'search', 'drop', 'look', 'glance']);
  // a command the page has no word for is left out
  assert.deepEqual(barFor(state({ actions: ['up', 'dance'] }), { up: 'Up' }).pad.map((x) => x.cmd), ['up', 'search', 'drop']);
});

test('in the first-person view the keys walk and turn, and a direction goes by the facing', () => {
  const b = barFor(state({}), words, { fp: true });
  assert.deepEqual(keys(b), ['ArrowLeft', 'ArrowUp', 'ArrowDown', 'ArrowRight', 'inventory', '#']);
  const codes = (fp) => barFor(prompt('Direction'), words, { fp }).pad.map((x) => x.code);
  assert.deepEqual(codes(true).slice(0, 5), ['Numpad7', 'Numpad8', 'Numpad9', 'Numpad4', undefined]);
  assert.ok(codes(false).every((c) => c === undefined));
});

test('the hall has its heroes, the pet, any hero and the saved games', () => {
  const b = barFor(state({ mode: 'pick' }), words, { hall: { pet: 'pet: cat', saved: ['Ann', 'Bob'] } });
  assert.deepEqual(keys(b), ['ArrowLeft', 'Enter', 'ArrowRight']);
  assert.deepEqual(b.pad.map((x) => [x.key, x.label]), [['p', 'pet: cat'], ['*', 'any'], ['1', 'Ann'], ['2', 'Bob']]);
});

test('the window of the keys turns its pages, whatever is under it', () => {
  assert.equal(barFor(state({}), words, { help: true }).kind, 'page');
});

test('a yes/no question has a button for each of its choices', () => {
  assert.deepEqual(keys(barFor(prompt('YesNo', { choices: 'ynq' }), words)), ['y', 'n', 'q', 'Escape']);
  assert.deepEqual(barFor(prompt('YesNo', { choices: 'yn' }), words).keys.map((b) => b.label), ['yes', 'no', 'esc']);
});

test('a line, a direction, a square and an item have their controls', () => {
  assert.equal(barFor(prompt('Text'), words).kind, 'text');
  assert.equal(barFor(prompt('Direction'), words).pad.length, 11);
  assert.deepEqual(keys(barFor(prompt('Position'), words)), ['.', 'Escape']);
  const [a, b] = [{ letter: 'a' }, { letter: 'b' }];
  // the buttons are the rows of the list: its letters, bare hands, the way to the other list
  const asked = (candidates, all, text, whole) => {
    const s = prompt('Item', { candidates, all });
    s.pending.prompt.text = text;
    s.pending.pick = { whole, at: 0 };
    const made = barFor(s, words);
    return [made.pad.map((x) => x.key).join(''), keys(made).join(' ')];
  };
  assert.deepEqual(asked([a], [a, b], 'Wear? [a or ?*]', false), ['a', '* Escape']);
  assert.deepEqual(asked([a], [a, b], 'Wear? [a or ?*]', true), ['ab', '? Escape']);
  assert.deepEqual(asked([a], [a, b], 'Wield? [- a or ?*]', false), ['-a', '* Escape']);
  assert.deepEqual(asked([a, b], [a, b], 'Drop? [ab or ?*]', false), ['ab', 'Escape'], 'nothing more to show');
});

test('--More-- and a text window come before the question; the picker has no bar', () => {
  assert.equal(barFor(state({ messages: ['x'] }), words).kind, 'page');
  assert.equal(barFor({ ...prompt('Item', { candidates: [], all: [] }), overlay: ['x'] }, words).kind, 'page');
  assert.equal(barFor(state({ mode: 'pick' }), words), null);
});

test('the choice of a character has a button for every row and answer', () => {
  const choice = { yesno: true, paged: false, rows: [], pet: 'pet', saved: ['Ann'] };
  const first = barFor(state({ mode: 'pick' }), words, { choice });
  assert.deepEqual(first.keys.map((k) => k.key), ['y', 'n', 'a', 'q', '=', '1']);
  const menu = barFor(state({ mode: 'pick' }), words, { choice: { ...choice, yesno: false, paged: true, rows: ['v', 'w'] } });
  assert.deepEqual(menu.keys.map((k) => k.key), ['<', '>', 'Enter', 'Escape', '=', '1']);
  assert.deepEqual(menu.pad.map((k) => k.key), ['v', 'w']);
});

test('a menu keeps its pages, its page tick and its counts', () => {
  const menu = (mode, label) => state({ mode: 'prompt', pending: { kind: 'Menu', view: { label }, prompt: { kind: { Menu: { mode } } } } });
  assert.deepEqual(keys(barFor(menu('Any', [1, 2]), words)), ['^', '<', '>', '|', ',', 'Enter', 'Escape']);
  assert.deepEqual(keys(barFor(menu('One', null), words)), ['Enter', 'Escape']);
  assert.equal(barFor(menu('None', null), words).pad.length, 0);
});
