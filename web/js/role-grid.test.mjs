// node --test web/js/role-grid.test.mjs  (needs web/pkg: scripts/build-web.sh)
// The developer page's creator over the real engine: a button per role, each a game.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import test from 'node:test';
import init, { WasmGameSession } from '../pkg/nethacked_wasm.js';
import { roleButtons } from './role-grid.js';

await init({ module_or_path: fs.readFileSync(new URL('../pkg/nethacked_wasm_bg.wasm', import.meta.url)) });
const catalog = JSON.parse(WasmGameSession.get_roles_json());

test('the creator offers the thirteen roles, each with a race the engine takes', () => {
  const buttons = roleButtons(catalog, false);
  assert.equal(buttons.length, 13);
  for (const b of buttons) {
    assert.ok(WasmGameSession.new_with_character(1n, b.role, b.race, 'T'), `${b.role} ${b.race}`);
  }
  assert.equal(buttons.find((b) => b.role === 'barbarian').label, 'Barbarian (Orc)');
  assert.equal(buttons.find((b) => b.role === 'archaeologist').label, 'Archeologist (Human)');
  assert.equal(roleButtons(catalog, true).find((b) => b.role === 'valkyrie').label, 'Валькірія (Людина)');
});
