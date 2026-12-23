// node --test web/play/sound.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { choiceOf, soundKey } from './sound.js';

test('the kept choice is read back; what is missing or broken is on at 0.6', () => {
  assert.deepEqual(choiceOf(null), { on: true, volume: 0.6 });
  assert.deepEqual(choiceOf('{"on":false,"volume":0.25}'), { on: false, volume: 0.25 });
  assert.deepEqual(choiceOf('{"on":false}'), { on: false, volume: 0.6 });
  assert.deepEqual(choiceOf('{"on":"no","volume":7}'), { on: true, volume: 1 });
  for (const text of ['', '{', 'null', '3', '{"volume":null}']) assert.deepEqual(choiceOf(text), { on: true, volume: 0.6 }, text);
});

test('the controls keep their own keys while they have the focus; the rest are the game\'s', () => {
  const key = (id, k) => soundKey({ target: { id }, key: k });
  for (const k of ['Tab', ' ', 'Enter']) assert.ok(key('sound', k), k);
  for (const k of ['Tab', 'ArrowLeft', 'ArrowUp', 'PageDown', 'Home', 'End']) assert.ok(key('volume', k), k);
  assert.ok(!key('sound', 'ArrowUp') && !key('sound', 'h') && !key('volume', 'h') && !key('volume', ' '));
  assert.ok(!key('term', 'Enter') && !key('term', 'ArrowLeft'));
});
