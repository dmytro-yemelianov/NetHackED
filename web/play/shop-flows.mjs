// M5c W1: a shop's, a temple's and a vault's questions and commands as the
// page asks them, on levels staged by the engine. Run by flows.*.test.mjs.
import assert from 'node:assert/strict';
import test from 'node:test';
import { barFor } from './bar.js';

const GOLD = { name: 'gold piece', qty: 2000 };
const shop = (unpaid) => ({ room: { shop: { type: 'general store', ...(unpaid ? { unpaid } : {}) } }, items: [GOLD] });
const words = new Proxy({}, { get: (_, k) => k });

export function runShopFlows(t, lang) {
  const { state, hero, keys, id, menuHeadings, menuLines, runNamed, tapMap, setLine, through } = t;
  const tag = (s) => `${lang}: ${s}`;
  const coord = () => JSON.parse(state.session.get_observation_json()).player_coord;
  const gold = () => JSON.parse(state.session.get_observation_json()).player_gold;
  const bar = () => barFor(state, words);

  test(tag('p pays the bill from its menu'), () => {
    hero(shop('food ration'));
    keys('p');
    assert.equal(state.pending.kind, 'Menu');
    assert.equal(bar().kind, 'menu');
    keys('a', '<Enter>');
    through();
    assert.ok(gold() < 2000, 'the ration is paid for');
  });

  test(tag('the titles of the bill cannot be picked'), () => {
    hero(shop('potion of healing'));
    keys('q', 'e');
    through();
    keys('p');
    assert.equal(menuHeadings().length, 2, 'the prompt and the title');
    const titles = state.pending.prompt.kind.Menu.items.filter((it) => it.heading);
    assert.ok(titles.length === 1 && titles[0].keys === '' && menuLines().includes(titles[0].text));
    keys('<Escape>');
    assert.equal(gold(), 2000);
  });

  test(tag('a drop in a shop asks to sell, with a button for each choice'), () => {
    hero(shop());
    keys('d', 'a');
    assert.equal(id(), 'question:answer');
    // the drop's line is read before the offer is answered (C tty_yn_function)
    const more = ` ${state.session.moreLabel()}`;
    const log = JSON.parse(state.session.messages_json());
    const unread = state.messages.map((l) => l.replace(more, '')).join('  ');
    assert.ok(state.messages.length && state.messages.every((l) => l.endsWith(more)), unread);
    assert.ok(log.some((l) => unread.includes(l)) && !state.message.includes(unread), unread);
    through();
    assert.deepEqual(bar().keys.map((b) => b.key), ['y', 'n', 'q', 'Escape']);
    keys('y');
    through();
    assert.ok(gold() > 2000, 'the spear is sold');
  });

  test(tag('a tap on the map travels there, and names the square a question asks'), () => {
    hero(shop());
    const at = coord();
    assert.ok(tapMap(at.x, at.y + 1));
    assert.deepEqual(coord(), { x: at.x, y: at.y + 1 });
    runNamed('travel');
    assert.equal(state.pending.kind, 'Position');
    assert.equal(bar().kind, 'position');
    assert.ok(tapMap(at.x, at.y));
    assert.deepEqual(coord(), at);
    assert.equal(state.mode, 'play');
  });

  test(tag('the commands of the buttons ask their direction'), () => {
    hero({ room: { temple: {} } });
    for (const name of ['chat', 'run']) {
      runNamed(name);
      assert.equal(state.pending.kind, 'Direction', name);
      keys('<Escape>');
    }
  });

  test(tag('the guard of a vault comes and speaks'), () => {
    hero({ room: { vault: {} } });
    keys('s');
    assert.match([state.message, ...state.messages].join(' '), /"|«/);
    through();
  });

  test(tag('a line typed in the field answers a text question'), () => {
    hero({ question: { kind: 'wish', prompt: 'Who?' } });
    assert.equal(bar().kind, 'text');
    setLine('dagger');
    assert.ok(state.message.endsWith('dagger'));
    keys('<Enter>');
    assert.equal(state.mode, 'play');
  });
}
