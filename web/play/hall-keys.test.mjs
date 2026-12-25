// node --test web/play/hall-keys.test.mjs  (needs web/pkg: scripts/build-web.sh)
// The start screen's keys as play.js routes them, the first-person view stood in for: while its
// hall is shown, a question the hall does not show takes no key.
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import test from 'node:test';
import { setup } from './flows.mjs';

const fp = `
  export const fpHallShown = () => globalThis.hallShown;
  export const fpHallKey = () => false, fpDying = () => false;
  export const fpKey = () => null;
  export const fpShows = () => null;
  export const fpLetters = () => null;
  export const fpCommand = (cmd, run) => run();
  export const fpHurry = () => {}, fpSmall = () => {}, fpStart = () => {}, fpSync = () => {}, fpToggle = () => {};
`;
registerHooks({
  resolve: (specifier, context, next) => (specifier === './fp.js'
    ? { url: `data:text/javascript,${encodeURIComponent(fp)}`, shortCircuit: true }
    : next(specifier, context)),
});

await setup('en');
const keydown = [];
globalThis.window.addEventListener = (type, run) => type === 'keydown' && keydown.push(run);
globalThis.fakeTerm.focus = () => {};
await import('./play.js');
const { choiceBegun, choiceDrop, choiceLines } = await import('./choice.js');

const press = (key) => keydown.forEach((run) => run({ key, code: '', target: { id: '', closest: () => null }, preventDefault() {} }));

test('no key of the hall answers the question it does not show', () => {
  globalThis.hallShown = true;
  for (const key of [' ', 'y', 'n', '@', 'q', 'Escape']) press(key);
  assert.equal(choiceBegun(), false);
  assert.match(choiceLines().join('\n'), /Shall I pick/);
});

test('on the terminal screen the space answers it', () => {
  globalThis.hallShown = false;
  choiceDrop();
  press(' ');
  assert.equal(choiceBegun(), true);
  assert.match(choiceLines().join('\n'), /Is this ok/);
});
