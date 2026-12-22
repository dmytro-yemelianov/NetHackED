import test from 'node:test';
import assert from 'node:assert/strict';
import { latinKey } from './layout.js';

const key = (k, code, shiftKey = false) => latinKey({ key: k, code, shiftKey });

test('a Ukrainian layout gives the Latin letter at the key\'s place', () => {
  assert.equal(key('ш', 'KeyI'), 'i');
  assert.equal(key('Р', 'KeyH', true), 'H');
  assert.equal(key('і', 'KeyS'), 's');
});

test('letters on the keys of signs give the signs', () => {
  assert.equal(key('б', 'Comma'), ',');
  assert.equal(key('Ю', 'Period', true), '>');
  assert.equal(key('Б', 'Comma', true), '<');
  assert.equal(key('ж', 'Semicolon'), ';');
  assert.equal(key('№', 'Digit3', true), '#');
});

test('a Latin layout is left alone, AZERTY and Dvorak too', () => {
  assert.equal(key('a', 'KeyQ'), 'a');
  assert.equal(key('d', 'KeyH'), 'd');
  assert.equal(key('é', 'Digit2'), 'é');
  assert.equal(key('?', 'Digit7', true), '?');
  assert.equal(key('Escape', 'Escape'), 'Escape');
});
