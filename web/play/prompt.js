// Commands and prompts on the engine's command API: one generic loop for
// every prompt kind. The page holds no key table and no game text.
import { wasm, LANG } from './env.js';
import { state } from './state.js';
import { COLS, ROWS, STR } from './strings.js';
import { cursorStart, cursorKey } from './cursor.js';
import { dirOf } from './dirs.js';
import { writeSave } from './saves.js';
import { addRecord, setEndContext } from './records.js';

// A key's command from the engine's table (C `parse`: count digits too).
export const commandOf = (key) => JSON.parse(wasm.commandForKey(key));
const ARROWS = { ArrowLeft: 'h', ArrowDown: 'j', ArrowUp: 'k', ArrowRight: 'l' };
export const arrowKey = (k) => ARROWS[k] || k;

// A key as C shows it: ^P for a control key, M-p for a meta key.
export function keyLabel(k) {
  const c = k.charCodeAt(0);
  if (c < 0x20) return `^${String.fromCharCode(c + 64)}`;
  if (c >= 0x80 && c <= 0xff) return `M-${String.fromCharCode(c & 0x7f)}`;
  return k;
}

// A command from a key or the # line. The inventory and ^P are shown by the
// page, as the terminal does: the engine's reply for them is empty or the whole ring.
export function runCommand(cmd) {
  if (cmd === 'inventory') showInventory();
  else if (cmd === 'prevmsg') {
    state.prev = null;
    prevMessage();
  } else run(cmd);
}

// C global.h LARGEST_INT: get_count clamps the typed count to it.
const LARGEST_INT = 32767;

const kindName = (kind) => (typeof kind === 'string' ? kind : Object.keys(kind)[0]);

// Run a command with the answers so far, then show the reply.
export function run(command, answers = []) {
  const out = JSON.parse(state.session.command_json(JSON.stringify(command), JSON.stringify(answers), COLS));
  if (out.error) {
    state.message = out.error;
    return;
  }
  const { reply, pages } = out;
  state.mode = 'play';
  state.pending = null;
  state.cursor = null;
  if (reply.Ask) return ask(command, answers, reply.Ask);
  if (reply.Saved) return saved(reply.Saved.bytes);
  if (reply.Ended) return ended(reply.Ended);
  if (reply.Refused) {
    state.message = pages[0] || '';
    // an answer the engine refuses is not asked again at once
    if (command === 'answer') return;
  } else showPages(pages, reply.Done.observation.is_game_over);
  askPending();
}

// C is blocked inside a question (yn_function, getlin, a menu): the engine
// gives its words and kind, and the page asks it with the prompt of that kind.
export function askPending() {
  if (state.mode === 'play' && JSON.parse(state.session.pendingQuestionJson())) run('answer');
}

export function showPages(pages, over) {
  if (over) {
    state.messages = [...pages];
    if (state.messages.length) state.messages[state.messages.length - 1] += ` ${state.session.moreLabel()}`;
    state.mode = 'over';
    if (!state.messages.length) beginEnd();
  } else {
    // C: the last page stays on the top line and the next key is a command.
    state.messages = pages.slice(0, -1);
    state.message = pages.at(-1) ?? '';
  }
}

const heroName = () => JSON.parse(state.session.statusJson(true, false)).name;

// The game is over (C `end.c done`): the engine asks the disclosure
// questions, shows the tombstone and the score list, and ends with the summary.
export function beginEnd() {
  state.messages = [];
  state.message = '';
  setEndContext(state.session); // C `really_done`: the end time is taken now
  run('disclose');
}

// C `topten`: the record is updated and the dumplog offered; a key starts over.
function ended(summary) {
  addRecord(summary.record_line);
  state.over = { dumplog: summary.dumplog, name: heroName() };
  state.overlay = null;
  state.message = STR.ended;
  state.mode = 'ended';
}

// C `dosave`: the game is saved and the session has ended.
// A save the browser cannot store keeps the game running and says why.
function saved(bytes) {
  const failed = writeSave(heroName(), bytes);
  if (failed) {
    state.message = STR.saveFail(failed);
    return;
  }
  // C `dosave`: "Saving..." now; "Be seeing you..." when the screen closes.
  const [saving, bye] = JSON.parse(state.session.saveLinesJson());
  state.message = saving;
  state.bye = bye;
  state.mode = 'saved';
}

function ask(command, answers, prompt) {
  const kind = kindName(prompt.kind);
  if (kind === 'Position') cursorStart();
  if (kind === 'Page') openPages(pagesOf(prompt.kind.Page.lines, prompt.text ? [prompt.text, ''] : []));
  state.mode = 'prompt';
  state.pending = { command, answers, prompt, kind, text: '', count: '', picked: new Set(), page: 0 };
  state.message = promptLine();
  fitPrompt();
}

// The prompt as the top line shows it.
function promptLine() {
  const p = state.pending;
  const { prompt, kind, text } = p;
  if (kind === 'Item' && Number(p.count) > 9) return STR.count(Number(p.count)); // C get_count echo
  const base = p.question ?? (kind === 'YesNo' ? `${prompt.text} [${prompt.kind.YesNo.choices}] ` : prompt.text);
  return kind === 'Text' ? base + text : base;
}

// A prompt too long for the top line: the lines said before it come first,
// behind --More--, then the whole question (C update_topl, tty_yn_function).
function fitPrompt() {
  const p = state.pending;
  const full = state.message;
  if (full.length < COLS || p.kind === 'Page') return;
  const cut = full.lastIndexOf('  ');
  const lines = cut > 0 ? [full.slice(0, cut), full.slice(cut + 2)] : [full];
  const pages = JSON.parse(state.session.packJson(JSON.stringify(lines), COLS));
  state.messages = pages.slice(0, -1);
  p.question = pages.at(-1) ?? '';
  state.message = p.question;
}

const answer = (a) => run(state.pending.command, [...state.pending.answers, a]);

// A text window is 22 rows: longer text is paged, each page ends with the hint.
export function pagesOf(lines, head = []) {
  const room = ROWS - 2 - head.length - 2;
  const pages = [];
  for (let i = 0; i < Math.max(lines.length, 1); i += room) {
    pages.push([...head, ...lines.slice(i, i + room), '', STR.anyKey]);
  }
  return pages;
}

export function openPages(pages) {
  [state.overlay, ...state.overlayRest] = pages;
}

// The next page of the open text window; false when it was the last.
export function nextPage() {
  state.overlay = state.overlayRest.shift() ?? null;
  return state.overlay !== null;
}

function list(items) {
  const lines = items.length ? items.map((it) => `${it.letter} - ${it.name}`) : [state.session.emptyInventoryText()];
  openPages(pagesOf(lines, [STR.inventory, '']));
}

export function showInventory() {
  list(JSON.parse(state.session.inventory_json()));
  state.mode = 'overlay';
}

// Any key turns the page; after the last the engine is answered Cancel.
function pageKey(send) {
  if (nextPage()) return undefined;
  return send('Cancel');
}

// One key in a prompt. Esc is Cancel for every kind.
export function promptKey(key) {
  const { kind, prompt } = state.pending;
  if (kind === 'Page') return pageKey(answer);
  if (key === 'Escape') return answer('Cancel');
  if (kind === 'Item') return itemKey(key, prompt.kind.Item);
  if (kind === 'Direction') return dirKey(key);
  if (kind === 'Position') return positionKey(key);
  if (kind === 'Menu') return menuKey(key, prompt.kind.Menu);
  if (kind === 'YesNo') return yesNoKey(key, prompt.kind.YesNo.choices);
  return textKey(key, (text) => answer({ Text: text }));
}

// As the tty: the key is lower-cased unless the choices carry a capital.
function yesNoKey(key, choices) {
  if (key.length !== 1) return undefined;
  const c = /[A-Z]/.test(choices) ? key : key.toLowerCase();
  return choices.includes(c) ? answer({ YesNo: c }) : undefined;
}

function positionKey(key) {
  const at = cursorKey(key);
  if (at) answer({ Position: at });
}

// A one-choice menu answers on its key; a many-choice menu (MenuMode::Any)
// toggles on the key and answers on Enter. A row without keys cannot be picked.
function menuKey(key, menu) {
  const p = state.pending;
  if (menu.mode === 'None') return answer('Cancel'); // C PICK_NONE: any key ends it
  const { pages } = menuPaging(menu.items);
  if (key === '>' || key === ' ') {
    if (p.page < pages - 1) p.page++;
    else if (key === ' ' && menu.mode === 'Any') return answer({ Menu: [...p.picked].sort((a, b) => a - b) });
    return undefined;
  }
  if (key === '<') {
    p.page = Math.max(0, p.page - 1);
    return undefined;
  }
  if (menu.mode === 'Any' && key === 'Enter') return answer({ Menu: [...p.picked].sort((a, b) => a - b) });
  // C checks group accelerators first: a class symbol ticks every row carrying it.
  if (menu.mode === 'Any' && key.length === 1 && menu.items.some((it) => it.keys.slice(1).includes(key))) {
    menu.items.forEach((it, j) => {
      if (it.keys.slice(1).includes(key) && !p.picked.delete(j)) p.picked.add(j);
    });
    return undefined;
  }
  const i = key.length === 1 ? menu.items.findIndex((it) => it.keys.includes(key)) : -1;
  if (i < 0) return undefined;
  if (menu.mode !== 'Any') return answer({ Menu: [i] });
  if (!p.picked.delete(i)) p.picked.add(i);
  return undefined;
}

// A menu row: "a - text", "a + text" when picked; a row with no keys is a
// heading, legend or blank and is drawn as its bare text.
function menuRow(it, i, picked) {
  return it.keys ? `${it.keys[0]} ${picked.has(i) ? '+' : '-'} ${it.text}` : it.text;
}

// A menu window is 22 lines: title, blank, the rows and, when the menu has
// more than one page, "(n of m)" (C wintty.c process_menu_window).
const MENU_ROOM = 20;

function menuPaging(items) {
  const pages = items.length > MENU_ROOM ? Math.ceil(items.length / (MENU_ROOM - 1)) : 1;
  const size = pages > 1 ? MENU_ROOM - 1 : MENU_ROOM;
  return { pages, size };
}

// The lines of a pending menu's current page, drawn like an overlay window,
// and which of them are unpickable text rows (drawn as headings).
export function menuLines() {
  const p = state.mode === 'prompt' && state.pending;
  if (!p || p.kind !== 'Menu') return null;
  const { items } = p.prompt.kind.Menu;
  const { pages, size } = menuPaging(items);
  const from = p.page * size;
  const rows = items.slice(from, from + size).map((it, i) => menuRow(it, from + i, p.picked));
  return [p.prompt.text, '', ...rows, ...(pages > 1 ? [STR.pageOf(p.page + 1, pages)] : [])];
}

export function menuHeadings() {
  const p = state.mode === 'prompt' && state.pending;
  if (!p || p.kind !== 'Menu') return [];
  const { items } = p.prompt.kind.Menu;
  const { size } = menuPaging(items);
  const from = p.page * size;
  return [0, ...items.slice(from, from + size).flatMap((it, i) => (it.keys || !it.text.trim() ? [] : [i + 2]))];
}

// Digits before the letter are C getobj's count: ItemCount(letter, n).
function itemKey(key, item) {
  const p = state.pending;
  if (key === '?' || key === '*') {
    list(key === '?' ? item.candidates : item.all);
  } else if (/^[0-9]$/.test(key)) {
    p.count = String(Math.min(Number(p.count + key), LARGEST_INT));
    state.message = promptLine();
  } else if (key === 'Backspace') {
    p.count = p.count.slice(0, -1);
    state.message = promptLine();
  } else if (/^[A-Za-z#$-]$/.test(key)) {
    const n = Number(p.count);
    answer(n > 0 ? { ItemCount: [key, n] } : { Item: key });
  }
}

function dirKey(key) {
  if (key === '?') return;
  const d = key.length === 1 ? dirOf(key) : null;
  answer(d ? { Direction: d[0] } : 'Cancel');
}

// Line editing for a Text prompt and the # line.
export function textKey(key, submit) {
  const p = state.pending;
  if (key === 'Enter') return submit(p.text.trim());
  if (key === 'Backspace') p.text = p.text.slice(0, -1);
  else if (key.length === 1 && p.text.length < 60) p.text += key;
  state.message = p.ext ? `# ${p.text}` : promptLine();
}

// `#`: a text line, then the command by its C name.
export function startExt() {
  state.mode = 'prompt';
  state.pending = { ext: true, kind: 'Text', text: '' };
  state.message = '# ';
}

export function extKey(key) {
  if (key === 'Escape') {
    state.mode = 'play';
    state.pending = null;
    state.message = '';
    return;
  }
  textKey(key, (name) => {
    state.mode = 'play';
    state.pending = null;
    const cmd = JSON.parse(wasm.command_for_name_json(name, LANG));
    if (cmd.Unknown) state.message = cmd.Unknown;
    else if (name) runCommand(cmd);
    else state.message = '';
  });
}

// ^P, the C tty way: each press shows the next older line.
export function prevMessage() {
  const lines = JSON.parse(state.session.messages_json());
  const at = state.prev === null ? lines.length - 1 : Math.max(state.prev - 1, 0);
  state.prev = lines.length ? at : null;
  state.message = lines[at] || '';
  state.mode = 'prev';
}

export function helpPages() {
  const rows = JSON.parse(wasm.help_json(LANG)).map(([k, t]) => `${keyLabel(k).padEnd(4)}${t}`.slice(0, 74));
  const pages = [];
  for (let i = 0; i < rows.length; i += 19) pages.push([STR.helpTitle, '', ...rows.slice(i, i + 19), '', STR.helpTail]);
  return pages;
}
