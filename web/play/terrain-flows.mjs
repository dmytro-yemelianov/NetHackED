// M6a B1: the terrain's commands and questions as the page asks them, on
// squares staged by the engine. Run by flows.*.test.mjs.
import assert from 'node:assert/strict';
import test from 'node:test';

// M-d, M-s, M-f, M-u: C's keys (cmd.c extcmdlist).
const meta = (c) => String.fromCharCode(c.charCodeAt(0) | 0x80);
const LOCK_PICK = { items: [{ name: 'lock pick' }] };
const at = (kind, dx = 0, more = {}) => ({ terrain: [{ kind, dx, ...more }] });

export function runTerrainFlows(t, lang) {
  const { state, hero, keys, id, seen, through, helpPages, askPending } = t;
  const tag = (s) => `${lang}: ${s}`;
  const coord = () => JSON.parse(state.session.get_observation_json()).player_coord;
  // The staged item: the last of the pack, whatever its name in this language.
  const staged = () => {
    const rows = JSON.parse(state.session.get_inventory_json()).filter((r) => r.index != null);
    return rows.reduce((a, b) => (b.index > a.index ? b : a)).letter;
  };
  // A question the engine holds: asked with its own words, in the page's language.
  const asked = (english, kind, choices) => {
    through();
    assert.equal(state.pending?.kind, kind, `${kind} expected, saw: ${seen()}`);
    assert.equal(id(), 'question:answer');
    if (choices) assert.equal(state.pending.prompt.kind.YesNo.choices, choices);
    const { text } = state.pending.prompt;
    if (lang === 'en') assert.match(text, english);
    else assert.match(text, /\p{Script=Cyrillic}/u);
    assert.ok(state.message.length > 0);
  };
  const over = () => {
    through();
    assert.equal(state.mode, 'play', `still asking: ${seen()}`);
    assert.equal(state.session.pendingQuestionJson(), 'null');
  };

  test(tag('a known trap asks before the step (C hack.c avoid_trap_andor_region)'), () => {
    hero(at('hole', -1, { seen: true }));
    const from = coord();
    keys('h');
    asked(/^Really step into that hole\?/, 'YesNo', 'yn');
    keys('n');
    over();
    assert.deepEqual(coord(), from);
  });

  test(tag('q asks about the fountain underfoot and drinks (C potion.c dodrink)'), () => {
    hero(at('fountain'));
    keys('q');
    assert.equal(id(), 'question:quaff');
    if (lang === 'en') assert.match(state.message, /^Drink from the fountain\? \[yn\]/);
    keys('y');
    through();
    assert.notEqual(state.pending?.prompt?.id, 'question:quaff');
  });

  // A text action (wasm `step`) leaves the question pending: the page asks it too.
  test(tag('a fountain question the engine holds is asked and answered'), () => {
    hero(at('fountain'));
    state.session.step('quaff');
    askPending();
    asked(/^Drink from the fountain\?/, 'YesNo', 'yn');
    keys('y');
    over();
  });

  test(tag('M-d dips the chosen item into the fountain underfoot (C potion.c dodip)'), () => {
    hero(at('fountain'));
    keys(meta('d'));
    assert.equal(id(), 'getobj:dip');
    keys('a');
    assert.equal(id(), 'question:dip');
    if (lang === 'en') assert.match(state.message, /^Dip .* into the fountain\? \[yn\]/);
    keys('y');
    over();
  });

  test(tag('M-s sits on the throne underfoot (C sit.c dosit)'), () => {
    // the electric chair is rnd(30) without the resistance: the roll may kill
    // her, and a dead hero has no line to read (C sit.c throne_sit_effect)
    hero({ intrinsics: [{ prop: 'ShockResistance' }], ...at('throne') });
    keys(meta('s'));
    through();
    const lines = [state.message, ...state.messages].join(' ');
    assert.ok(lines.length > 0, 'the engine says what sitting does');
    if (lang === 'uk') assert.match(lines, /\p{Script=Cyrillic}/u);
  });

  test(tag('M-s is sit: on the up stairs it says what #sit says (C sit.c dosit)'), () => {
    hero();
    keys('#', 'sit', '<Enter>');
    const byName = state.message;
    hero();
    keys(meta('s'));
    assert.equal(state.message, byName);
    if (lang === 'en') assert.match(state.message, /^You sit on the stairs\./);
    else assert.match(state.message, /\p{Script=Cyrillic}/u);
  });

  test(tag('#sit runs by its name, here on the up stairs'), () => {
    hero();
    keys('#', 'sit', '<Enter>');
    assert.ok(state.message.length > 0);
    if (lang === 'en') assert.match(state.message, /^You sit on the stairs\./);
  });

  test(tag('M-f asks before forcing the box underfoot (C lock.c doforce)'), () => {
    hero(at('box'));
    keys(meta('f'));
    asked(/force its lock\?/, 'YesNo', 'ynq');
    keys('q');
    over();
  });

  test(tag('M-l opens the box underfoot, asks what to do and closes it (C pickup.c doloot)'), () => {
    hero(at('box', 0, { unlocked: true }));
    assert.ok(JSON.parse(state.session.actionsJson()).includes('loot'), 'the bar offers it');
    keys(meta('l'));
    assert.equal(id(), 'select_menu:in_or_out');
    if (lang === 'en') assert.match(state.pending.prompt.text, /box is empty\.  Do what with it\?$/);
    keys('i');
    assert.equal(id(), 'select_menu:loot_category');
    keys('A');
    keys('a');
    keys('<Enter>');
    through();
    over();
    keys(meta('l'));
    keys('q');
    over();
  });

  test(tag('M-T tips the box underfoot out on the floor (C pickup.c dotip)'), () => {
    hero(at('box', 0, { unlocked: true }));
    assert.ok(JSON.parse(state.session.actionsJson()).includes('tip'), 'the bar offers it');
    keys(meta('T'));
    asked(/There is an? .*box here, tip it\?/, 'YesNo', 'ynq');
    keys('y');
    assert.equal(id(), 'select_menu:tip_into');
    keys('-');
    if (lang === 'en') assert.match(seen(), /box is empty\./);
    over();
  });

  test(tag('#untrap checks the trapped box underfoot (C trap.c untrap)'), () => {
    hero(at('box', 0, { trapped: true }));
    keys('#', 'untrap', '<Enter>');
    assert.equal(state.pending.kind, 'Direction');
    keys('.');
    asked(/Check it for traps\?/, 'YesNo', 'ynq');
    keys('q');
    over();
  });

  test(tag('#untrap asks the item that quiets a squeaky board (C trap.c disarm_squeaky_board)'), () => {
    hero({ items: [{ name: 'can of grease', spe: 5 }], ...at('squeaky_board', 1, { seen: true }) });
    keys('#', 'untrap', '<Enter>');
    assert.equal(state.pending.kind, 'Direction');
    keys('l');
    through();
    assert.equal(state.pending?.kind, 'Item', `an item, saw: ${seen()}`);
    if (lang === 'en') assert.match(state.message, /^What do you want to untrap with\?/);
    else assert.match(state.message, /\p{Script=Cyrillic}/u);
    keys(staged());
    over();
  });

  // One key, as C getdir reads it; then lock.c pick_lock's own question.
  test(tag('a lock pick asks a direction, then whether to unlock the door'), () => {
    hero({ ...LOCK_PICK, ...at('locked_door', -1) });
    keys('a', staged());
    asked(/direction/, 'Direction');
    keys('h');
    asked(/^Unlock it\?/, 'YesNo', 'ynq');
    keys('n');
    over();
  });

  test(tag('a pick-axe asks its direction with one key, up and down too (C dig.c use_pick_axe)'), () => {
    for (const key of ['>', '<', '.', 's']) {
      hero({ items: [{ name: 'pick-axe' }] });
      keys('a', staged());
      asked(/direction/, 'Direction');
      keys(key);
      through();
      assert.notEqual(state.pending?.kind, 'Direction', `${key} answers`);
    }
  });

  const CONTROL = {
    intrinsics: [{ prop: 'TeleportControl' }],
    items: [{ name: 'scroll of teleportation', type_known: true, buc: 'uncursed' }],
  };

  test(tag('a controlled teleport moves the position cursor (C teleport.c scrolltele)'), () => {
    hero(CONTROL);
    const from = coord();
    keys('r', staged());
    const paged = state.messages.join('\n');
    asked(/^Where do you want to be teleported\?/, 'Position');
    // C asks once: nothing behind --More-- says the question (teleport.c scrolltele)
    assert.ok(!paged.includes(state.pending.prompt.text), paged);
    assert.deepEqual(state.cursor, from, 'C getpos starts on the hero');
    keys('h');
    assert.equal(state.cursor.x, from.x - 1);
    keys('<Escape>');
    over();
    assert.deepEqual(coord(), from);
  });

  test(tag('a picked square is where a controlled teleport goes'), () => {
    hero(CONTROL);
    keys('r', staged());
    through();
    const from = coord();
    keys('h', '.');
    over();
    assert.deepEqual(coord(), { x: from.x - 1, y: from.y });
  });

  test(tag('a cursed scroll with control asks the level as a line (C teleport.c level_tele)'), () => {
    hero({ ...CONTROL, items: [{ name: 'scroll of teleportation', type_known: true, buc: 'cursed' }] });
    keys('r', staged());
    through();
    asked(/^To what level/, 'Text');
    keys('<Escape>');
    over();
  });

  // Symbol and colour of C's defsym.h:104-141 (color.h CLR_*).
  const DRAWN = [
    ['fountain', '{', 12], ['sink', '{', 15], ['throne', '\\', 11], ['water', '}', 4],
    ['lava', '}', 1], ['iron_bars', '#', 6], ['locked_door', '+', 3], ['hole', '^', 3],
  ];
  for (const [kind, ch, color] of DRAWN) {
    test(tag(`${kind} is drawn with C's symbol and colour`), () => {
      hero(at(kind, -1, kind === 'hole' ? { seen: true } : {}));
      const { x, y } = coord();
      const cell = JSON.parse(state.session.screen_json())[y][x - 1];
      assert.deepEqual([cell[0], cell[2]], [ch, color]);
    });
  }

  test(tag('the help lists the keys of the terrain commands'), () => {
    hero();
    const text = helpPages().flat().join('\n');
    for (const label of ['M-d', 'M-s', 'M-f', 'M-u']) assert.ok(text.includes(label), `${label} is in the help`);
  });
}
