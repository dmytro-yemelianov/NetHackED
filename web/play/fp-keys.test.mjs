import test from 'node:test';
import assert from 'node:assert/strict';
import { facingKey } from './fp-keys.js';

const key = (code, more = {}) => ({ code, key: code, ...more });

test('arrows walk and turn', () => {
  assert.deepEqual(facingKey(key('ArrowUp'), false), { step: 'forward' });
  assert.deepEqual(facingKey(key('ArrowLeft'), false), { turn: -1 });
});

test('a direction prompt takes the side arrows as sides', () => {
  assert.deepEqual(facingKey(key('ArrowLeft'), true), { step: 'left' });
  assert.deepEqual(facingKey(key('ArrowDown'), true), { step: 'back' });
});

test('the number pad walks eight ways, with NumLock or without', () => {
  assert.equal(facingKey({ code: 'Numpad7', key: '7' }, false).step, 'forward_left');
  assert.equal(facingKey({ code: 'Numpad7', key: 'Home' }, false).step, 'forward_left');
});

test('letters, digits and chords are the game\'s', () => {
  assert.equal(facingKey(key('KeyW'), false), null);
  assert.equal(facingKey({ code: 'Digit8', key: '8' }, false), null);
  assert.equal(facingKey(key('ArrowUp', { ctrlKey: true }), false), null);
});
