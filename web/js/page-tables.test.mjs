// node --test web/js/page-tables.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const html = readFileSync(new URL('../index.html', import.meta.url), 'utf8');
const game = readFileSync(new URL('./game.js', import.meta.url), 'utf8');

const columns = (id) => {
  const table = html.match(new RegExp(`<table[^>]*id="${id}"[\\s\\S]*?</table>`))[0];
  return (table.match(/<th[ >]/g) ?? []).length;
};

// The one-cell rows the page writes into the tournament table span all of
// its columns (the inventory table has four, the tournament table seven).
test('the tournament table spans its columns in every one-cell row', () => {
  const n = columns('tournamentTable');
  assert.equal(n, 7);
  const rows = [...game.matchAll(/<td colspan="(\d+)"[^>]*>(Running seed|Running 25 seeds|Error running tournament)/g)];
  assert.equal(rows.length, 3);
  for (const m of rows) assert.equal(Number(m[1]), n, m[2]);
});
