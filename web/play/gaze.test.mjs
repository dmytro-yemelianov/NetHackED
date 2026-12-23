import test from 'node:test';
import assert from 'node:assert/strict';
import { Gaze } from './gaze.js';

function view() {
  const said = [];
  return { said, mark: (at, look) => said.push(at ? ['mark', ...at, look] : ['mark', null]), lookDown: (on) => said.push(['down', on]), all() { return said.splice(0); } };
}

test('a look lasts till the next command', () => {
  const g = new Gaze(), v = view();
  g.sync(v, null, true);
  assert.deepEqual(v.all(), []);
  g.look('look');
  g.sync(v, null, false);
  g.sync(v, null, true);
  assert.deepEqual(v.all(), [['down', true]]);
  g.next();
  g.sync(v, null, true);
  assert.deepEqual(v.all(), [['down', false]]);
});

test('to take a thing the hero looks down till it is taken', () => {
  const g = new Gaze(), v = view();
  g.look('take');
  g.sync(v, null, false); // a list is asked
  g.sync(v, null, false);
  assert.deepEqual(v.all(), [['down', true]]);
  g.sync(v, null, true);
  assert.deepEqual(v.all(), [['down', false]]);
});

test('a square is framed at once and looked at when the keys move it, not the mouse', () => {
  const g = new Gaze(), v = view();
  g.sync(v, { x: 3, y: 4 }, false);
  g.byKeys(true);
  g.sync(v, { x: 3, y: 5 }, false);
  g.byKeys(false);
  g.sync(v, { x: 9, y: 9 }, false);
  assert.deepEqual(v.all(), [['mark', 3, 4, false], ['mark', 3, 5, true], ['mark', 9, 9, false]]);
});

test('a picked square stays in sight till the next command, a dropped one does not', () => {
  for (const yes of [true, false]) {
    const g = new Gaze(), v = view();
    g.sync(v, { x: 3, y: 4 }, false);
    v.all();
    g.picked(yes);
    g.sync(v, null, true);
    assert.deepEqual(v.all(), yes ? [] : [['mark', null]]);
    g.next();
    g.sync(v, null, true);
    assert.deepEqual(v.all(), yes ? [['mark', null]] : []);
  }
});

test('a question of a square ends the look at the feet', () => {
  const g = new Gaze(), v = view();
  g.look('look');
  g.sync(v, null, true);
  g.sync(v, { x: 3, y: 4 }, false);
  g.sync(v, null, true);
  assert.deepEqual(v.all(), [['down', true], ['down', false], ['mark', 3, 4, false], ['mark', null]]);
});

test('another question begins ahead, not at the square that was read about', () => {
  const g = new Gaze(), v = view();
  g.sync(v, { x: 3, y: 4 }, false);
  g.byKeys(true);
  g.picked(true);
  g.sync(v, null, true);
  v.all();
  g.next();
  g.sync(v, { x: 5, y: 5 }, false);
  assert.deepEqual(v.all(), [['mark', null], ['mark', 5, 5, false]]);
});
