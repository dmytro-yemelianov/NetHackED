import test from 'node:test';
import assert from 'node:assert/strict';
import { corner, heroAt, mapPart, stepKey } from './mini.js';

// A level with a room of floor from (x0, y0) to (x1, y1) and the hero in it.
function level(x0, y0, x1, y1, hero) {
  return Array.from({ length: 21 }, (_, y) => Array.from({ length: 80 }, (_, x) => {
    if (x === hero[0] && y === hero[1]) return ['@', 'Hero', 15];
    return x >= x0 && x <= x1 && y >= y0 && y <= y1 ? ['.', 'Terrain', 7] : [' ', 'Blank', 0];
  }));
}

test('the map near the hero stays on the level', () => {
  assert.deepEqual(mapPart({ x: 40, y: 10 }, false), { x: 28, y: 6, cols: 25, rows: 9 });
  assert.deepEqual(mapPart({ x: 1, y: 1 }, false), { x: 0, y: 0, cols: 25, rows: 9 });
  assert.deepEqual(mapPart({ x: 79, y: 20 }, false), { x: 55, y: 12, cols: 25, rows: 9 });
  assert.deepEqual(mapPart({ x: 40, y: 10 }, true), { x: 0, y: 0, cols: 80, rows: 21 });
});

test('the small window keeps off the hero and the known level', () => {
  assert.equal(corner(level(1, 1, 5, 5, [2, 2]), 28, 7, null), 'right top');
  assert.equal(corner(level(60, 1, 75, 5, [62, 2]), 28, 7, 'right top'), 'right bottom');
  assert.equal(corner(level(50, 1, 79, 20, [70, 10]), 28, 7, null), 'left top');
});

test('it does not jump for a few squares', () => {
  const screen = level(70, 0, 74, 1, [40, 10]);
  assert.equal(corner(screen, 28, 7, 'right top'), 'right top');
  assert.equal(corner(screen, 28, 7, null), 'right bottom');
});

test('a step names its key; a jump and a stay do not', () => {
  assert.equal(stepKey({ x: 5, y: 5 }, { x: 6, y: 4 }), 'u');
  assert.equal(stepKey({ x: 5, y: 5 }, { x: 4, y: 5 }), 'h');
  assert.equal(stepKey({ x: 5, y: 5 }, { x: 5, y: 5 }), null);
  assert.equal(stepKey({ x: 5, y: 5 }, { x: 9, y: 5 }), null);
  assert.equal(stepKey(null, { x: 9, y: 5 }), null);
  assert.deepEqual(heroAt(level(1, 1, 5, 5, [3, 4])), { x: 3, y: 4 });
});
