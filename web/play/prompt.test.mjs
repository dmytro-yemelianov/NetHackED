// node --test web/play/prompt.test.mjs
// The page's prompt code over a stubbed wasm module and DOM.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'nh-web-'));
fs.mkdirSync(path.join(dir, 'pkg'));
fs.writeFileSync(
  path.join(dir, 'pkg', 'nethacked_wasm.js'),
  "export default async () => {}; export const uiStringsJson = () => JSON.stringify({ role: {}, race: {} });" +
    "export const commandForKey = () => 'null';",
);
const base = pathToFileURL(dir).href + '/';
globalThis.document = {
  querySelector: (sel) => (sel.includes('base') ? { content: base } : null),
  getElementById: () => null,
  documentElement: {},
};
globalThis.window = { addEventListener() {}, innerWidth: 800, innerHeight: 600 };
globalThis.localStorage = { getItem: () => null, setItem() {} };
globalThis.location = { search: '' };

const { state } = await import('./state.js');
const { promptKey, menuLines, menuHeadings, run, askPending } = await import('./prompt.js');
const { cursorStart } = await import('./cursor.js');

const blank = () => Array.from({ length: 21 }, () => Array.from({ length: 80 }, () => [' ', 'Blank', 0]));
function session(over = {}) {
  return {
    sent: [],
    command_json(cmd, answers) {
      this.sent.push(JSON.parse(answers));
      return JSON.stringify({ error: 'bad answers: ' + answers });
    },
    packJson: (lines, width) => {
      const ls = JSON.parse(lines);
      return JSON.stringify(ls.map((l, i) => (i < ls.length - 1 ? `${l} --More--` : l)));
    },
    screen_json: () => JSON.stringify(blank()),
    get_observation_json: () => JSON.stringify({ player_coord: { x: 12, y: 7 } }),
    ...over,
  };
}
const menuPending = (n, mode = 'One') => {
  const items = Array.from({ length: n }, (_, i) => ({ keys: [String.fromCharCode(97 + (i % 26))], text: `skill ${i}` }));
  state.mode = 'prompt';
  state.pending = { kind: 'Menu', prompt: { text: 'Pick a skill', kind: { Menu: { items, mode } } }, picked: new Set(), page: 0 };
  return items;
};

test('a menu longer than a window is paged and every row is reachable', () => {
  menuPending(25);
  const first = menuLines();
  assert.equal(first.length, 22);
  assert.equal(first.at(-1), '(1 of 2)');
  promptKey('>');
  const second = menuLines();
  assert.ok(second.some((l) => l.includes('skill 24')));
  assert.equal(second.at(-1), '(2 of 2)');
  assert.equal(menuHeadings()[0], 0);
  promptKey('<');
  assert.equal(menuLines().at(-1), '(1 of 2)');
});

test('a menu that fits has one page and no footer', () => {
  menuPending(20);
  assert.equal(menuLines().length, 22);
  assert.ok(!menuLines().some((l) => l.startsWith('(')));
});

test('a long prompt shows its earlier line behind --More--, then the whole question', () => {
  const text = 'You only have 5 and can only throw one at a time.  What do you want to throw? [be or ?*]';
  state.session = session({ command_json: () => JSON.stringify({ reply: { Ask: { text, kind: { Item: { candidates: [], all: [] } } } }, pages: [] }) });
  run('throw');
  assert.equal(state.messages.length, 1);
  assert.ok(state.messages[0].startsWith('You only have 5'));
  assert.equal(state.message, 'What do you want to throw? [be or ?*]');
});

test('the item count is capped at LARGEST_INT and echoed as Count: N', () => {
  const s = session();
  state.session = s;
  state.mode = 'prompt';
  state.pending = { command: 'wield', answers: [], kind: 'Item', prompt: { text: 'What do you want to wield? [b or ?*]', kind: { Item: { candidates: [], all: [] } } }, count: '', picked: new Set(), page: 0 };
  for (let i = 0; i < 11; i++) promptKey('9');
  assert.equal(state.pending.count, '32767');
  assert.equal(state.message, 'Count: 32767');
  promptKey('b');
  assert.deepEqual(s.sent.at(-1), [{ ItemCount: ['b', 32767] }]);
});

test('the getpos cursor starts on a hidden hero at the engine position', () => {
  state.session = session();
  cursorStart();
  assert.deepEqual(state.cursor, { x: 12, y: 7 });
});

test('a class symbol ticks every row of its group in a pick-any menu', () => {
  const items = [
    { keys: [], text: 'Weapons' },
    { keys: ['a', ')'], text: 'a dagger' },
    { keys: ['b', ')'], text: 'a sword' },
    { keys: ['c', '['], text: 'a cloak' },
  ];
  state.mode = 'prompt';
  state.pending = { kind: 'Menu', prompt: { text: 'Drop what?', kind: { Menu: { items, mode: 'Any' } } }, picked: new Set(), page: 0 };
  promptKey(')');
  assert.deepEqual([...state.pending.picked].sort(), [1, 2]);
  promptKey(')');
  assert.deepEqual([...state.pending.picked], []);
});

test('yes/no lowercases the key unless the choices have a capital', () => {
  const s = session();
  state.session = s;
  const ask = (choices) => {
    state.mode = 'prompt';
    state.pending = { command: 'p', answers: [], kind: 'YesNo', prompt: { text: 'q', kind: { YesNo: { choices } } }, picked: new Set(), page: 0 };
  };
  ask('rl');
  promptKey('R');
  assert.deepEqual(s.sent.at(-1), [{ YesNo: 'r' }]);
  ask('yNa');
  promptKey('N');
  assert.deepEqual(s.sent.at(-1), [{ YesNo: 'N' }]);
  const n = s.sent.length;
  ask('yNa');
  promptKey('n');
  assert.equal(s.sent.length, n);
});

// M4 A4: a question the engine waits on is asked with the prompt of its kind,
// before the next key, and answered with the same answers every prompt sends.
const QUESTIONS = {
  yesno: { text: 'Continue?', kind: { YesNo: { choices: 'ynq' } } },
  text: { text: 'For what do you wish?', kind: 'Text' },
  menu: { text: 'Identify what?', kind: { Menu: { items: [{ keys: ['a'], text: 'a dagger' }, { keys: ['b'], text: 'a ring' }], mode: 'Any' } } },
};
function questionSession(prompt) {
  return session({
    pending: true,
    pendingQuestionJson() {
      return JSON.stringify(this.pending ? { text: prompt.text } : null);
    },
    command_json(cmd, answers) {
      const a = JSON.parse(answers);
      cmd = JSON.parse(cmd);
      this.sent.push({ cmd, answers: a });
      if (cmd === 'answer' && a.length === 0) return JSON.stringify({ reply: { Ask: { id: 'question:answer', ...prompt } }, pages: [] });
      if (cmd === 'answer') {
        this.pending = false;
        return JSON.stringify({ reply: { Done: { observation: { is_game_over: false } } }, pages: ['done'] });
      }
      return JSON.stringify({ reply: { Refused: { message: prompt.text } }, pages: [prompt.text] });
    },
  });
}

test('a command that meets a pending question asks it for each kind', () => {
  for (const [name, prompt] of Object.entries(QUESTIONS)) {
    state.mode = 'play';
    state.session = questionSession(prompt);
    run('search');
    assert.equal(state.mode, 'prompt', name);
    assert.equal(state.pending.command, 'answer', name);
    assert.equal(state.pending.prompt.text, prompt.text, name);
    assert.equal(state.pending.kind, typeof prompt.kind === 'string' ? prompt.kind : Object.keys(prompt.kind)[0]);
  }
});

test('the question is answered with its kind of answer and Escape cancels', () => {
  const answerOf = (name, keys) => {
    state.mode = 'play';
    const s = (state.session = questionSession(QUESTIONS[name]));
    run('answer');
    keys.forEach((k) => promptKey(k));
    return s.sent.at(-1);
  };
  assert.deepEqual(answerOf('yesno', ['y']).answers, [{ YesNo: 'y' }]);
  assert.deepEqual(answerOf('yesno', ['Escape']).answers, ['Cancel']);
  assert.deepEqual(answerOf('text', [...'axe', 'Enter']).answers, [{ Text: 'axe' }]);
  assert.deepEqual(answerOf('text', ['Escape']).answers, ['Cancel']);
  assert.deepEqual(answerOf('menu', ['b', 'Enter']).answers, [{ Menu: [1] }]);
  assert.deepEqual(answerOf('menu', ['Escape']).answers, ['Cancel']);
  assert.equal(state.mode, 'play');
});

test('a restored game with a pending question asks it at once', () => {
  state.mode = 'play';
  const s = (state.session = questionSession(QUESTIONS.yesno));
  askPending();
  assert.equal(state.mode, 'prompt');
  assert.equal(s.sent.at(-1).cmd, 'answer');
});
