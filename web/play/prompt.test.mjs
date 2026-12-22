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
    "export const commandForKey = () => 'null';" +
    "export class WasmMenu { view() { return JSON.stringify({ rows: [], label: null, count: 0 }); } };",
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
const { promptKey, run, askPending, arrowKey, extKey: promptKey2 } = await import('./prompt.js');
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
  state.pending = { command: 'wield', answers: [], kind: 'Item', prompt: { text: 'What do you want to wield? [b or ?*]', kind: { Item: { candidates: [], all: [] } } }, count: '' };
  for (let i = 0; i < 11; i++) promptKey('9');
  assert.equal(state.pending.count, '32767');
  assert.equal(state.message, 'Count: 32767');
  promptKey('b');
  assert.deepEqual(s.sent.at(-1), [{ ItemCount: ['b', 32767] }]);
});

test('the getpos cursor starts where the engine says for the prompt', () => {
  state.session = session({ cursorStartJson: (id) => JSON.stringify(id === 'getpos:travel' ? { x: 40, y: 3 } : { x: 12, y: 7 }) });
  cursorStart('getpos:travel');
  assert.deepEqual(state.cursor, { x: 40, y: 3 });
  cursorStart('getpos:call');
  assert.deepEqual(state.cursor, { x: 12, y: 7 });
});

test('yes/no lowercases the key unless the choices have a capital', () => {
  const s = session();
  state.session = s;
  const ask = (choices) => {
    state.mode = 'prompt';
    state.pending = { command: 'p', answers: [], kind: 'YesNo', prompt: { text: 'q', kind: { YesNo: { choices } } } };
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
};
function questionSession(prompt) {
  return session({
    pending: true,
    moreLabel: () => '--More--',
    pendingQuestionJson() {
      const kind = typeof prompt.kind === 'string' ? prompt.kind : Object.keys(prompt.kind)[0];
      return JSON.stringify(this.pending ? { text: prompt.text, kind } : null);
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
  assert.equal(state.mode, 'play');
});

test('a restored game with a pending question asks it at once', () => {
  state.mode = 'play';
  const s = (state.session = questionSession(QUESTIONS.yesno));
  askPending();
  assert.equal(state.mode, 'prompt');
  assert.equal(s.sent.at(-1).cmd, 'answer');
});

test('a line unread when a question is asked waits behind --More--, of every kind', () => {
  const menu = { text: 'Pay for which?', kind: { Menu: { mode: 'Any', items: [] } } };
  for (const prompt of [QUESTIONS.text, QUESTIONS.yesno, menu]) {
    Object.assign(state, { mode: 'play', messages: ['first --More--'], message: 'The guard enters!' });
    state.session = questionSession(prompt);
    askPending();
    assert.deepEqual(state.messages, ['first --More--', 'The guard enters! --More--']);
  }
});

test('a yes/no with no choices is answered by any key, its case kept, and draws no []', () => {
  const ask = { text: 'Adjust letter to what?', kind: { YesNo: { choices: '' } } };
  const s = session({ command_json: (c, answers) => (s.sent.push(JSON.parse(answers)), JSON.stringify({ reply: { Ask: ask }, pages: [] })) });
  state.session = s;
  run('adjust');
  assert.equal(state.message, 'Adjust letter to what? ');
  assert.ok(!state.message.includes('['));
  promptKey('Q');
  assert.deepEqual(s.sent.at(-1), [{ YesNo: 'Q' }]);
});

test('a text prompt sends its line as typed, untrimmed, and an empty line too', () => {
  const s = session();
  state.session = s;
  const ask = () => {
    state.mode = 'prompt';
    state.pending = { command: 'name', answers: [], kind: 'Text', text: '', prompt: { text: 'Name it:', kind: 'Text' } };
  };
  ask();
  for (const k of ' ab ') promptKey(k);
  promptKey('Enter');
  assert.deepEqual(s.sent.at(-1), [{ Text: ' ab ' }]);
  ask();
  promptKey('Enter');
  assert.deepEqual(s.sent.at(-1), [{ Text: '' }]);
});

// GR3-13: an arrow is a move on the map (and in a direction or position
// prompt); in a menu, a text line, an any-key or a letter prompt it is ignored.
test('an arrow key is a move only on the map, in a direction and in a position prompt', () => {
  const asking = (kind, extra = {}) => {
    state.mode = 'prompt';
    state.pending = { kind, text: '', ...extra };
  };
  state.mode = 'play';
  state.pending = null;
  assert.equal(arrowKey('ArrowDown'), 'j');
  assert.equal(arrowKey('x'), 'x');
  asking('Direction');
  assert.equal(arrowKey('ArrowLeft'), 'h');
  asking('Position');
  assert.equal(arrowKey('ArrowUp'), 'k');
  for (const [kind, extra] of [['Menu', {}], ['Text', {}], ['Text', { ext: true }], ['Item', {}], ['YesNo', {}], ['Page', {}]]) {
    asking(kind, extra);
    for (const a of ['ArrowLeft', 'ArrowDown', 'ArrowUp', 'ArrowRight']) {
      assert.equal(arrowKey(a), a, `${kind} ignores ${a}`);
    }
  }
  state.mode = 'play';
});

// GR3-17: a line takes what C getlin takes: ' ' up, not DEL.
test('a text line takes no control character and no DEL', () => {
  state.session = session();
  state.mode = 'prompt';
  state.pending = { command: 'name', answers: [], kind: 'Text', text: '', prompt: { text: 'Name it:', kind: 'Text' } };
  for (const k of ['a', '\x16', '\x7f', '\x00', 'b', ' ', 'é']) promptKey(k);
  assert.equal(state.pending.text, 'ab é');
});

// GR3-12: C getlin: the first Escape empties a line that has text and goes on
// asking; an Escape on an empty line cancels.
test('Escape empties a text line that has text, and cancels an empty one', () => {
  const s = session();
  state.session = s;
  state.mode = 'prompt';
  state.pending = { command: 'name', answers: [], kind: 'Text', text: '', prompt: { text: 'Name it:', kind: 'Text' } };
  for (const k of 'ab') promptKey(k);
  promptKey('Escape');
  assert.equal(s.sent.length, 0, 'nothing is sent yet');
  assert.equal(state.pending.text, '');
  assert.equal(state.message, 'Name it: ');
  promptKey('c');
  assert.equal(state.pending.text, 'c');
  promptKey('Escape');
  promptKey('Escape');
  assert.deepEqual(s.sent.at(-1), ['Cancel']);
});

test('Escape in the # line empties it first, as in C getlin', () => {
  state.mode = 'prompt';
  state.pending = { ext: true, kind: 'Text', text: '' };
  for (const k of 'pr') promptKey2(k);
  promptKey2('Escape');
  assert.equal(state.mode, 'prompt');
  assert.equal(state.pending.text, '');
  assert.equal(state.message, '# ');
  promptKey2('Escape');
  assert.equal(state.mode, 'play');
});
