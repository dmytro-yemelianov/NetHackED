// The page's own code over the real engine (web/pkg, built by build-web.sh):
// each command of the lists is driven by keys on a state made by `stage`.
// Used by flows.en.test.mjs and flows.uk.test.mjs, one language per process.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { runShopFlows } from './shop-flows.mjs';
import { runTerrainFlows } from './terrain-flows.mjs';
import { runLevelFlows } from './level-flows.mjs';
import { runEndFlows } from './end-flows.mjs';
import { runMagicFlows } from './magic-flows.mjs';

export async function setup(lang) {
  const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
  const base = pathToFileURL(web).href + '/';
  // just enough of an element for draw.js and the touch bar it brings
  const element = () => ({
    style: {}, dataset: {}, innerHTML: '', classList: { add() {}, toggle() {} },
    setAttribute() {}, addEventListener() {}, append() {}, replaceChildren() {},
    getBoundingClientRect: () => ({ width: 800, height: 600 }),
  });
  globalThis.fakeTerm = element();
  const elements = { term: globalThis.fakeTerm };
  globalThis.document = {
    querySelector: (sel) => (sel.includes('base') ? { content: base } : null),
    // the page's elements by id; the pixel renderer refuses the fake canvas
    getElementById: (id) => (elements[id] ??= element()),
    createElement: element,
    documentElement: {},
    body: { classList: { add() {}, toggle() {}, contains: () => false }, append() {} },
  };
  globalThis.window = { addEventListener() {}, innerWidth: 800, innerHeight: 600 };
  globalThis.localStorage = { getItem: () => null, setItem() {} };
  globalThis.location = { search: lang === 'uk' ? '?splash=0&lang=uk' : '?splash=0' }; // no title picture over the map
  // the module is read from disk, not fetched
  globalThis.fetch = async (url) =>
    new Response(fs.readFileSync(fileURLToPath(String(url).split('?')[0])), { headers: { 'content-type': 'application/wasm' } });
  console.warn = () => {};
  const { wasm } = await import('./env.js');
  const { state } = await import('./state.js');
  const prompt = await import('./prompt.js');
  const page = { wasm, state, ...prompt };
  return { ...page, ...harness(page, lang) };
}

// New games, and the seed of one that is fit to stage in.
function games(wasm) {
  const newGame = (seed, role, pet) => wasm.WasmGameSession.new_with_pet(seed, role, 'human', 'Tester', pet);
  // The game the stages are laid in is looked for, not numbered: no monster but
  // the pet within two steps of the hero, and bare floor to her west (one
  // square) and east (two): nothing lies there, and a trap can be set, so it
  // is no doorway.
  const BOARDS = JSON.stringify({ terrain: [-1, 1, 2].map((dx) => ({ kind: 'squeaky_board', dx })) });
  const clear = (s, role) => {
    const at = JSON.parse(s.get_observation_json()).player_coord;
    const grid = JSON.parse(s.screen_json());
    const alone = grid.every((row, y) => row.every((c, x) =>
      c[1] !== 'Monster' || c[3] || Math.max(Math.abs(x - at.x), Math.abs(y - at.y)) > 2));
    const empty = [-1, 1, 2].every((dx) => grid[at.y][at.x + dx]?.[0] === '.');
    // the letters the flows name for their staged things are the ones after
    // the valkyrie's usual four (she may also be given a lamp)
    const kit = JSON.parse(s.get_inventory_json()).map((r) => r.letter).sort().join('');
    // the boards are laid last: the game looked at is thrown away
    s.setDev(true);
    return alone && empty && (role !== 'valkyrie' || kit === 'abcd') && !JSON.parse(s.step('stage', BOARDS)).error;
  };
  const found = new Map();
  const seedFor = (role, pet) => {
    const key = `${role} ${pet}`;
    for (let seed = 12n; !found.has(key); seed++) {
      assert.ok(seed < 200n, `no clear game for ${key}`);
      if (clear(newGame(seed, role, pet), role)) found.set(key, seed);
    }
    return found.get(key);
  };
  return { newGame, seedFor };
}

function harness({ wasm, state, commandOf, runCommand, promptKey, extKey, startExt, nextPage, menuLines, askPending }, lang) {
  const { newGame, seedFor } = games(wasm);
  // A new hero; `stage` JSON puts items and questions in place. She has no pet,
  // which would stand or walk on the staged squares, unless a test asks for one.
  // `skip` takes a later game, for a test whose own roll may go against it.
  function hero(stage = {}, role = 'valkyrie', { pet = 'none', skip = 0n } = {}) {
    const s = newGame(seedFor(role, pet) + skip, role, pet);
    if (lang === 'uk') s.set_locale('uk');
    s.setDev(true);
    const out = JSON.parse(s.step('stage', JSON.stringify(stage)));
    assert.ok(!out.error, JSON.stringify(out));
    Object.assign(state, { session: s, mode: 'play', pending: null, overlay: null, overlayRest: [], messages: [], message: '' });
    askPending(); // a staged question is asked at once, as a restored game's is
    return s;
  }
  // One key as the page's key handler routes it (play.js modalKey/playKey).
  function press(key) {
    if (state.messages.length) state.messages.shift();
    else if (state.mode === 'overlay') {
      if (!nextPage(key)) state.mode = 'play';
    } else if (state.mode === 'prompt' && state.overlay && state.pending.kind !== 'Page') nextPage(key);
    else if (state.mode === 'prompt') (state.pending.ext ? extKey : promptKey)(key);
    else if (key === '#') startExt();
    else {
      state.message = '';
      const cmd = commandOf(key);
      if (cmd) runCommand(cmd);
    }
  }
  // Keys are characters; 'Enter', 'Escape' are named with a leading `<` `>`.
  function keys(...ks) {
    for (const k of ks.flatMap((k) => (k.startsWith('<') ? [k.slice(1, -1)] : [...k]))) press(k);
  }
  const id = () => state.pending?.prompt?.id;
  // Every text the player could see now: window lines, top line, queued lines.
  function seen() {
    const win = state.overlay ? state.overlay : null;
    const menu = state.mode === 'prompt' && state.pending?.kind === 'Menu' ? menuLines() : null;
    return [state.message, ...state.messages, ...(win || []), ...(menu || [])].join('\n');
  }
  // Read every --More-- that waits.
  const through = () => {
    while (state.messages.length) press(' ');
  };
  return { hero, press, keys, id, seen, through };
}

// ---- the flows ------------------------------------------------------------

import test from 'node:test';

const UNKNOWN = { known: false, dknown: false, bknown: false };
const STACK = {
  items: [
    { name: 'dagger', qty: 5, ...UNKNOWN },
    { name: 'scroll of identify', qty: 1, type_known: true, buc: 'cursed' },
    { name: 'potion of water', ...UNKNOWN },
  ],
};

export async function runFlows(lang) {
  const t = await setup(lang);
  runShopFlows(t, lang);
  runTerrainFlows(t, lang);
  runLevelFlows(t, lang);
  runEndFlows(t, lang);
  runMagicFlows(t, lang);
  const { wasm, state, hero, keys, id, seen, menuLines, menuHeadings, through } = t;
  const carried = () => JSON.parse(state.session.get_inventory_json());
  const names = () => carried().map((r) => r.name || r.display_name || '').join('\n');
  const done = () => assert.equal(state.mode, 'play', `still asking ${id()}`);
  const tag = (s) => `${lang}: ${s}`;

  test(tag('i draws the inventory with headings and any key closes it'), () => {
    hero();
    keys('i');
    assert.equal(id(), 'display_inventory:inventory');
    assert.ok(menuHeadings().length >= 2, 'class headings are drawn as headings');
    assert.ok(menuLines().some((l) => l.startsWith('a - ')));
    keys('Z');
    done();
  });

  test(tag('I asks a class, lists it, and any key ends it'), () => {
    hero();
    keys('I');
    assert.equal(id(), 'select_menu:typeinv_category');
    keys('a');
    assert.equal(id(), 'select_menu:typeinv_objlist');
    keys('<Enter>');
    done();
  });

  test(tag('\\ lists the discoveries in pages and any key turns them'), () => {
    hero();
    keys('\\');
    assert.equal(id(), 'display_nhwindow:known');
    for (let i = 0; i < 20 && state.mode === 'prompt'; i++) keys('x');
    done();
  });

  test(tag('Escape closes a list of several pages at once'), () => {
    hero();
    keys('\\');
    assert.ok(state.overlayRest.length > 0, 'more than one page');
    keys('<Escape>');
    done();
  });

  test(tag('the backtick asks a class and lists it'), () => {
    hero();
    keys('`');
    assert.equal(id(), 'select_menu:knownclass');
    keys('a');
    assert.notEqual(id(), 'select_menu:knownclass');
    for (let i = 0; i < 20 && state.mode === 'prompt'; i++) keys('x');
    done();
  });

  test(tag('an item question lists its things at once; arrows and Enter pick one'), () => {
    hero(STACK);
    keys('t');
    through();
    assert.equal(id(), 'getobj:throw');
    const { candidates, all } = state.pending.prompt.kind.Item;
    assert.ok(candidates.length > 0 && candidates.length < all.length);
    const letters = () => menuLines().map((l) => l[2]).join('');
    assert.equal(letters(), `${candidates.map((c) => c.letter).join('')}*`);
    assert.ok(menuLines()[0].startsWith(`> ${candidates[0].letter} - ${candidates[0].name}`));
    keys('*');
    assert.equal(letters(), `${all.map((c) => c.letter).join('')}?`);
    keys('?');
    keys('<ArrowUp>', '<Enter>'); // the last row is the way to the whole pack
    assert.equal(letters(), `${all.map((c) => c.letter).join('')}?`);
    const at = all.findIndex((c) => c.letter === candidates[0].letter);
    keys(...Array(at).fill('<ArrowDown>'), '<Enter>');
    assert.equal(state.pending.kind, 'Direction', 'thrown: asks where');
    assert.equal(menuLines(), null, 'the list is gone');
    assert.deepEqual(state.pending.answers, [{ Item: candidates[0].letter }]);
  });

  test(tag('a count goes with the picked row, and a click on a row is its letter'), () => {
    hero(STACK);
    keys('d');
    through();
    const { all } = state.pending.prompt.kind.Item;
    const row = all.findIndex((c) => /\b5\b/.test(c.name));
    assert.ok(row >= 0, all.map((c) => c.name).join());
    assert.equal(t.menuTapKey(row), all[row].letter);
    keys('2', ...Array(row).fill('<ArrowDown>'), '<Enter>');
    through();
    done();
    assert.match(names(), /\b3\b/);
  });

  test(tag('C names an object: a menu, an item, a line as typed'), () => {
    hero();
    keys('C', 'i');
    assert.equal(id(), 'getobj:name');
    keys('a');
    assert.equal(id(), 'getlin:name');
    keys(' Zed ', '<Enter>');
    done();
    assert.ok(names().includes(' Zed '), names());
  });

  // The pets the engine marks on the map, as [x, y].
  const pets = (s) => JSON.parse(s.screen_json()).flatMap((row, y) => row.flatMap((c, x) => (c[3] ? [[x, y, c]] : [])));

  const withPet = () => hero({}, 'valkyrie', { pet: 'dog' });

  test(tag('a new game draws the pet marked, and only the pet'), () => {
    const s = withPet();
    const [one, ...rest] = pets(s);
    assert.ok(one && !rest.length, 'one pet cell');
    assert.equal(one[2][1], 'Monster');
    assert.ok(state.session.screen_json().includes('"Hero"'));
  });

  test(tag('the new-game form chooses the pet; none leaves the hero alone'), () => {
    const s = wasm.WasmGameSession.new_with_pet(7n, 'valkyrie', 'human', 'Tester', 'none');
    assert.equal(pets(s).length, 0);
    const d = wasm.WasmGameSession.new_with_pet(7n, 'valkyrie', 'human', 'Tester', 'dog');
    assert.equal(pets(d)[0][2][0], 'd');
    assert.throws(() => wasm.WasmGameSession.new_with_pet(7n, 'valkyrie', 'human', 'Tester', 'xyz'));
  });

  test(tag('the choice asks in the page language and becomes a game'), () => {
    const c = new t.wasm.WasmChoice(7n, 'Tester', 'none', lang, '');
    const view = () => JSON.parse(c.viewJson());
    assert.equal(view().prompt.startsWith(lang === 'uk' ? 'Обрати' : 'Shall I pick'), true);
    for (const key of ['n', 'w']) assert.equal(c.key(key), 'asking');
    assert.ok(view().lines.some((l) => l.key === 'e'), 'a wizard may be an elf');
    assert.ok(!view().lines.some((l) => l.key === 'd'), 'a wizard is never a dwarf');
    for (let i = 0; i < 3 && c.step() === 'asking'; i += 1) c.key('*');
    assert.equal(c.key('y'), 'done');
    assert.equal(c.intoSession().get_locale(), lang);
  });

  // The key that moves the getpos cursor from the hero one step to the pet.
  const toPet = (s) => {
    const [x, y] = pets(s)[0];
    const hero = JSON.parse(s.screen_json()).flatMap((row, j) => row.flatMap((c, i) => (c[1] === 'Hero' ? [[i, j]] : [])))[0];
    const [dx, dy] = [Math.sign(x - hero[0]), Math.sign(y - hero[1])];
    return { '-1,0': 'h', '1,0': 'l', '0,-1': 'k', '0,1': 'j', '-1,-1': 'y', '1,-1': 'u', '-1,1': 'b', '1,1': 'n' }[`${dx},${dy}`];
  };

  test(tag('C names a monster: a position, a line; the pet then has its name'), () => {
    const s = withPet();
    const step = toPet(s);
    keys('C', 'm');
    assert.equal(id(), 'getpos:call');
    keys(step, '.');
    assert.equal(id(), 'getlin:call');
    keys('Rex', '<Enter>');
    done();
    keys(';', step, '.');
    done();
    assert.ok(seen().includes('Rex'), seen());
  });

  test(tag('C on a square without a monster, and on the hero, is refused by the engine'), () => {
    hero();
    keys('C', 'm', 'l', '.');
    done();
    assert.ok(seen().length > 0, 'the engine says why');
    keys('C', 'm', '.');
    done();
    assert.ok(seen().length > 0);
  });

  test(tag('#name takes the same way; an empty line changes nothing'), () => {
    hero();
    keys('#', 'name', '<Enter>', 'i', 'a');
    assert.equal(id(), 'getlin:name');
    const before = names();
    keys('<Enter>');
    done();
    assert.equal(names(), before);
  });

  test(tag('#adjust answers on any key and keeps its case'), () => {
    hero();
    keys('#', 'adjust', '<Enter>', 'a');
    assert.equal(id(), 'yn_function:adjust');
    assert.ok(!state.message.includes('[]'));
    keys('Q');
    done();
    assert.ok(carried().some((r) => r.letter === 'Q'), 'the letter keeps its capital');
  });

  test(tag('d with a count drops that many; , picks a count out of a stack'), () => {
    hero(STACK);
    keys('d', '3', 'e');
    done();
    keys('d', 'f');
    done();
    keys(',');
    assert.equal(id(), 'select_menu:pickup');
    keys('2', 'a');
    assert.equal(state.pending.view.rows.find((r) => r.letter === 'a').ticked, 2, 'the count is drawn with the row');
    keys('<Enter>');
    done();
    // the starting dagger and the 2 picked up make 3; 2 stay in the stack, 1 on the floor
    assert.ok(/\b3\b/.test(names()), names());
  });

  test(tag('the scroll of identify asks a menu and ends'), () => {
    hero(STACK);
    keys('r', 'f');
    through();
    assert.equal(state.pending.kind, 'Menu');
    const rows = state.pending.prompt.kind.Menu.items.filter((it) => it.keys);
    assert.ok(rows.length >= 1);
    // the scroll asks again while it has something left to identify
    for (let i = 0; i < 5 && state.mode === 'prompt'; i++) keys('a', '<Enter>');
    done();
  });

  test(tag('the wish takes its line and ends'), () => {
    hero({ question: { kind: 'wish', prompt: 'For what do you wish?' } });
    assert.equal(state.pending.kind, 'Text');
    keys('blessed tsurugi', '<Enter>');
    done();
    assert.ok(carried().length >= 5);
  });

  // The answers the page sends the engine, in order (the last is the menu's).
  const spy = () => {
    const sent = [];
    const s = state.session;
    const real = s.command_json.bind(s);
    s.command_json = (cmd, answers, cols) => (sent.push(JSON.parse(answers)), real(cmd, answers, cols));
    return sent;
  };

  test(tag('Escape in a real menu sends Cancel and ends it'), () => {
    hero(STACK);
    keys('r', 'f');
    through();
    assert.equal(state.pending.kind, 'Menu', 'the identify menu is open');
    keys('a'); // a tick that Escape must drop
    const sent = spy();
    keys('<Escape>');
    assert.deepEqual(sent.at(-1).at(-1), 'Cancel');
    assert.notEqual(state.pending?.kind, 'Menu', 'the menu is gone');
  });

  test(tag('Enter on a menu with nothing ticked sends an empty pick'), () => {
    hero(STACK);
    keys('r', 'f');
    through();
    assert.equal(state.pending.kind, 'Menu', 'the identify menu is open');
    const sent = spy();
    keys('<Enter>');
    // the engine answers an empty identify with its question again: the first send is the pick
    assert.deepEqual(sent[0].at(-1), { Menu: [] });
  });

  test(tag('the : search line of a menu: Escape empties text, then cancels the line, not the menu'), () => {
    hero(STACK);
    keys('r', 'f');
    through();
    keys(':', 'ab');
    assert.equal(state.pending.search, 'ab');
    keys('<Escape>');
    assert.equal(state.pending.search, '', 'the first Escape empties the line');
    assert.equal(state.pending.kind, 'Menu');
    keys('c', '\x16', '\x7f');
    assert.equal(state.pending.search, 'c', 'no control character');
    keys('<Escape>', '<Escape>');
    assert.equal(state.pending.search, null, 'the second Escape on an empty line ends it');
    assert.equal(state.pending.kind, 'Menu', 'the menu stays');
  });

  test(tag('the wish line: one Escape empties it and the question stays'), () => {
    hero({ question: { kind: 'wish', prompt: 'For what do you wish?' } });
    keys('blessed', '<Escape>');
    assert.equal(state.pending.kind, 'Text');
    assert.equal(state.pending.text, '');
    keys('<Escape>');
    assert.equal(state.mode, 'play');
  });

  test(tag('a menu longer than the window has pages, letters start again, : searches'), () => {
    const many = ['axe', 'mace', 'club', 'flail', 'bullwhip', 'sling', 'pick-axe', 'bow', 'crossbow', 'spear', 'trident', 'lance', 'scimitar', 'katana', 'dart', 'shuriken', 'boomerang', 'war hammer', 'morning star', 'silver saber', 'broadsword', 'short sword', 'orcish dagger', 'elven dagger', 'athame'];
    hero({ items: many.map((name) => ({ name, ...UNKNOWN })) });
    keys('i');
    assert.ok(state.pending.view.label, 'more than one page');
    assert.equal(menuLines().length, 22);
    const [n, of] = state.pending.view.label;
    assert.equal(n, 1);
    keys('>');
    assert.equal(state.pending.view.label[0], 2);
    keys('^');
    assert.equal(state.pending.view.label[0], 1);
    keys('|');
    assert.equal(state.pending.view.label[0], of);
    keys('Z');
    done();
    // the scroll of identify asks a paged menu of everything unknown
    hero({ items: [{ name: 'scroll of identify', type_known: true, buc: 'cursed' }, ...many.map((name) => ({ name, ...UNKNOWN }))] });
    keys('r', carried().find((r) => r.class === 'Scroll').letter);
    through();
    assert.equal(state.pending.kind, 'Menu');
    assert.ok(state.pending.view.label, 'a paged menu');
    const last = state.pending.prompt.kind.Menu.items.filter((it) => it.keys).at(-1).text;
    keys(':', last.slice(-5), '<Enter>'); // the text of a row, on the last page
    const ticked = state.pending.view;
    keys('|');
    assert.ok(ticked.rows.some((r) => r.ticked !== null) || state.pending.view.rows.some((r) => r.ticked !== null), 'the search ticked the row');
    keys('<Escape>');
    done();
  });

  test(tag('the help lists the keys of the identification commands as A0 bound them'), () => {
    hero();
    const text = t.helpPages().flat().join('\n');
    for (const label of ['\\', '`', 'C   ', 'I   ', 'M-n', 'M-a']) assert.ok(text.includes(label), `${label} is in the help`);
  });
}
