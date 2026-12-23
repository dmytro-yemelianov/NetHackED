import test from 'node:test';
import assert from 'node:assert/strict';
import { keyRows, helpPage, scrolled } from './help-text.js';

const all = keyRows([['One', [['a', 'short'], ['b', 'word '.repeat(30).trim()]]], ['Two', Array.from({ length: 40 }, (_, i) => [`k${i}`, 'x'])]]);

test('a long text goes on under itself, and no line is wider than the window', () => {
  assert.ok(all.every((r) => r.text.length <= 78));
  const b = all.findIndex((r) => r.text.startsWith('  b '));
  assert.ok(all[b + 1].text.startsWith(' '.repeat(14) + 'word'));
  assert.deepEqual(all.filter((r) => r.head).map((r) => r.text), ['One', 'Two']);
});

test('a page keeps to its room, and its headings are the rows that say so', () => {
  for (const room of [3, 21, 33, 500]) {
    for (const top of [0, 5, 9999]) {
      const p = helpPage(all, top, room, 'Keys');
      assert.ok(p.lines.length <= room && p.top >= 0);
      assert.ok(p.lines[0].length <= 78);
      for (const h of p.heads.slice(1)) assert.ok(['One', 'Two'].includes(p.lines[h]));
    }
  }
});

test('space goes through the whole list and closes it at the end', () => {
  let top = 0, n = 0;
  while (top !== null) {
    top = scrolled(' ', top, 19, all.length);
    assert.ok(++n < 10);
  }
  assert.equal(scrolled('Escape', 0, 19, all.length), null);
  assert.equal(scrolled('End', 0, 19, all.length), all.length - 19);
  assert.equal(scrolled('ArrowUp', 0, 19, all.length), 0);
  assert.equal(scrolled('d', 7, 19, all.length), 7, 'a command key does nothing');
});
