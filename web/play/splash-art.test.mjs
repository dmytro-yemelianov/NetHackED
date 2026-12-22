import test from 'node:test';
import assert from 'node:assert/strict';
import { COLS, ROWS, COME, picture } from './splash-art.js';

const words = [[7, 'a line', 7], [23, 'press', 15]];

test('the picture is whole: 80 by 24 cells of CP437 in 16 colours', () => {
  for (const t of [0, 0.7, COME, 3, 5.35, 60]) {
    const p = picture(t, words);
    for (const part of [p.chars, p.fg, p.bg]) assert.equal(part.length, COLS * ROWS);
    assert.ok(p.chars.every((c) => /^[ -~█▀▄]$/.test(c)));
    assert.ok([...p.fg, ...p.bg].every((c) => c < 16));
  }
});

test('it comes line by line, and then only the fire and the eyes move', () => {
  const text = (t) => picture(t, words).chars.join('');
  assert.equal(text(0).trim(), '█');
  assert.ok(text(COME).includes('press') && !text(COME / 2).includes('press'));
  const a = picture(3, words), b = picture(3, words), c = picture(3.5, words);
  assert.deepEqual(a, b);
  assert.notDeepEqual(a, c);
  assert.deepEqual(a.chars.slice(0, 8 * COLS), c.chars.slice(0, 8 * COLS), 'the name stands still');
});
