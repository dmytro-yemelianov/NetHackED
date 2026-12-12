// node --test web/play/fit-math.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { fitTerm } from './fit-math.js';

const grid = { w: 640, h: 440 };
const outer = (f, g) => ({ w: g.w + 2 * f.mx, h: g.h + 2 * f.my }); // box + margins

test('without a bar the grid takes the window, as before', () => {
  const f = fitTerm({ winW: 1280, winH: 800, barW: 0, barH: 0, ...grid });
  assert.equal(f.scale, Math.min(1280 / 640, 800 / 440) * 0.96);
});

test('a bar under the screen leaves its height out', () => {
  const f = fitTerm({ winW: 1024, winH: 768, barH: 107, barW: 0, ...grid });
  assert.ok(grid.h * f.scale <= 768 - 107);
  assert.ok(grid.w * f.scale <= 1024);
});

test('a bar beside the screen leaves its width out', () => {
  const f = fitTerm({ winW: 844, winH: 390, barW: 208, barH: 0, ...grid });
  assert.ok(grid.w * f.scale <= 844 - 208);
  assert.ok(grid.h * f.scale <= 390);
});

test('the layout box is the scaled grid, so the bar keeps its place', () => {
  const f = fitTerm({ winW: 844, winH: 390, barW: 208, barH: 0, ...grid });
  const o = outer(f, grid);
  assert.ok(Math.abs(o.w - grid.w * f.scale) < 1e-9 && Math.abs(o.h - grid.h * f.scale) < 1e-9);
  assert.ok(f.mx < 0 && f.my < 0);
});

test('a bar bigger than the window does not give a zero or negative scale', () => {
  const f = fitTerm({ winW: 100, winH: 100, barW: 500, barH: 0, ...grid });
  assert.ok(f.scale > 0);
});
