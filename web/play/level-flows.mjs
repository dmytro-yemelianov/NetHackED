// M6b B1: the dungeon's levels on the page: the overview, a level's name, the
// new tiles and the status line that names a level. Run by flows.*.test.mjs.
import assert from 'node:assert/strict';
import test from 'node:test';

const CTRL_O = '\x0f'; // C('o'): #overview
const M_A = String.fromCharCode('A'.charCodeAt(0) | 0x80); // M('A'): #annotate

// Each level's cells: the symbol and the colour of C's defsym.h.
const TILES = [
  ['air', [[' ', 6], ['#', 7]]], // S_air CLR_CYAN, S_cloud CLR_GRAY
  ['water', [['}', 12], [' ', 6]]], // S_water CLR_BRIGHT_BLUE, the air of a bubble
  ['fire', [['}', 1]]], // S_lava CLR_RED
  ['medusa', [['}', 4], ['#', 2]]], // S_pool CLR_BLUE, S_tree CLR_GREEN
];

export function runLevelFlows(t, lang) {
  const { state, hero, keys, seen, through } = t;
  const tag = (s) => `${lang}: ${s}`;
  const goto = (name) => hero({ goto: name, items: [{ name: 'Amulet of Yendor' }] });
  const inLanguage = (text) => {
    if (lang === 'uk') assert.match(text, /\p{Script=Cyrillic}/u);
  };

  // The page's text window, read to its end.
  const window = () => {
    const lines = [];
    while (state.mode !== 'play' && state.overlay) {
      lines.push(...state.overlay);
      keys(' ');
    }
    return lines.join('\n');
  };
  const overview = () => {
    keys(CTRL_O);
    through();
    assert.equal(state.pending?.kind, 'Page', `the overview window, saw: ${seen()}`);
    return window();
  };

  test(tag('^O shows the overview of the levels visited (C dungeon.c dooverview)'), () => {
    goto('oracle');
    const text = overview();
    if (lang === 'en') assert.match(text, /The Dungeons of Doom:[\s\S]*Level \d+:[\s\S]*You are here/);
    inLanguage(text);
    assert.equal(state.session.pendingQuestionJson(), 'null');
  });

  test(tag('the help lists ^O and M-A with C\'s descriptions'), () => {
    hero();
    const help = t.helpPages().flat().join('\n');
    for (const label of ['^O  ', 'M-A ']) assert.ok(help.includes(label), `${label} is in the help`);
  });

  for (const [how, ask] of [['M-A', () => keys(M_A)], ['#annotate', () => keys('#annotate', '<Enter>')]]) {
    test(tag(`${how} names the level and ^O tells the name (C dungeon.c donamelevel)`), () => {
      hero();
      ask();
      through();
      assert.equal(state.pending?.kind, 'Text', `asks the name, saw: ${seen()}`);
      if (lang === 'en') assert.match(state.message, /^What do you want to call this dungeon level\?/);
      inLanguage(state.message);
      keys('lair', '<Enter>');
      through();
      assert.match(overview(), /"lair"/);
    });
  }

  test(tag('each new tile is drawn with C\'s symbol and colour'), async () => {
    const { draw } = await import('./draw.js');
    const shown = ([ch, color]) => state.screen.flat().some((c) => c[0] === ch && c[2] === color && c[1] === 'Terrain');
    for (const [level, cells] of TILES) {
      // where she arrives, and so what she sees, is the game's roll: a game
      // that shows every tile of the level is looked for
      for (let skip = 0n; skip < 8n; skip++) {
        hero({ goto: level, items: [{ name: 'Amulet of Yendor' }] }, 'valkyrie', { skip });
        state.messages = [];
        draw();
        if (cells.every(shown)) break;
      }
      const rows = globalThis.fakeTerm.innerHTML.split('\n').slice(1, 22);
      for (const [ch, color] of cells) {
        assert.ok(shown([ch, color]), `${level}: the engine shows ${JSON.stringify(ch)} in colour ${color}`);
        const run = new RegExp(`<span class="k${color}">[^<]*${ch === '}' ? '\\}' : ch}`);
        assert.ok(rows.some((r) => run.test(r)), `${level}: the page draws it in .k${color}`);
      }
    }
  });

  // The key of a step from the hero onto bare floor, so that what she dropped
  // shows; east first.
  const stepAside = () => {
    const { x, y } = JSON.parse(state.session.get_observation_json()).player_coord;
    const grid = JSON.parse(state.session.screen_json());
    const ways = { l: [1, 0], h: [-1, 0], j: [0, 1], k: [0, -1] };
    const [key] = Object.entries(ways).find(([, [dx, dy]]) => grid[y + dy]?.[x + dx]?.[0] === '.') ?? [];
    assert.ok(key, 'a free square beside her');
    return key;
  };

  // C symbols.c init_rogue_symbols, drawing.c def_r_oc_syms: on the Rogue level
  // food is ':' and armor ']', elsewhere '%' and '['.
  for (const [level, food, armor] of [['rogue', ':', ']'], [undefined, '%', '[']]) {
    test(tag(`the page draws the things of ${level ?? 'the first level'} with ${food} and ${armor}`), async () => {
      const { draw } = await import('./draw.js');
      hero({ goto: level, items: [{ name: 'food ration' }, { name: 'leather armor' }] });
      through();
      const carried = JSON.parse(state.session.get_inventory_json());
      for (const glyph of ['%', '[']) {
        const last = carried.filter((i) => i.glyph === glyph).at(-1); // the staged one
        keys('d', last.letter);
        through();
        keys(stepAside());
        through();
      }
      draw();
      for (const ch of [food, armor]) {
        const cell = state.screen.flat().find((c) => c[0] === ch && c[1] !== 'Terrain');
        assert.ok(cell, `the engine shows ${ch}, saw: ${seen()}`);
        const rows = globalThis.fakeTerm.innerHTML.split('\n').slice(1, 22);
        assert.ok(rows.some((r) => r.replace(/<[^>]*>/g, '').includes(ch)), `the page draws ${ch}`);
      }
    });
  }

  // C botl.c describe_level: a plane and the quest have no "Dlvl:".
  test(tag('the status line names the level as the engine does'), async () => {
    const { statusLines } = await import('./draw.js');
    goto('astral');
    const [, astral] = statusLines();
    goto('oracle');
    const [, oracle] = statusLines();
    if (lang === 'en') {
      assert.match(astral, /^Astral Plane \$:/);
      assert.match(oracle, /^Dlvl:\d+ /);
    } else {
      inLanguage(astral);
      assert.doesNotMatch(astral, /Dlvl|Astral/);
    }
  });
}
