// M6c F1: the endgame on the page: the questions of an instrument, the candles
// and the climb out, the bridge, and the ascension with its record. Run by
// flows.*.test.mjs.
import assert from 'node:assert/strict';
import test from 'node:test';

const WORDS = {
  en: {
    improvise: 'Improvise?', tune: 'What tune', attach: 'Attach', climb: 'Still climb?',
    reward: 'You went to your reward with',
  },
  uk: {
    improvise: 'Імпровізувати?', tune: 'Яку мелодію', attach: 'Приєднати', climb: 'Все одно піднятися?',
    reward: 'Ви отримали свою нагороду з',
  },
};

export function runEndFlows(t, lang) {
  const { state, hero, keys, seen, through } = t;
  const words = WORDS[lang];
  const tag = (s) => `${lang}: ${s}`;
  // the letter of the carried thing the glyph and the class name; the list is
  // in the pack's order, not the order of the stage
  const carried = () => JSON.parse(state.session.get_inventory_json());
  const letterOf = (cls) => carried().filter((r) => r.class === cls).at(-1).letter;
  // `a` then the letter of the last staged tool, and the question it asks.
  const apply = (items) => {
    hero({ items });
    keys('a', letterOf('Tool'));
    through();
  };
  const asked = (text) => {
    assert.equal(state.mode, 'prompt', `asks ${text}, saw: ${seen()}`);
    assert.ok(seen().includes(text), `${text}, saw: ${seen()}`);
  };
  const done = () => {
    through();
    assert.equal(state.mode, 'play', `still asking, saw: ${seen()}`);
    assert.equal(state.session.pendingQuestionJson(), 'null');
  };

  test(tag('an instrument asks to improvise, then its tune (C music.c)'), () => {
    apply([{ name: 'wooden flute' }]);
    asked(words.improvise);
    keys('n');
    through();
    asked(words.tune);
    keys('AAAAA', '<Enter>');
    done();
    apply([{ name: 'wooden flute' }]);
    keys('y');
    done();
  });

  test(tag('the candles are asked about, and go on (C apply.c use_candle)'), () => {
    apply([{ name: 'Candelabrum of Invocation', spe: 0 }, { name: 'wax candle', qty: 3 }]);
    asked(words.attach);
    keys('y');
    done();
  });

  for (const [how, items] of [['without', []], ['with', [{ name: 'Amulet of Yendor' }]]]) {
    test(tag(`the climb out ${how} the Amulet is asked about (C do.c doup)`), () => {
      hero({ items });
      t.press('<');
      through();
      asked(words.climb);
      keys('n');
      done();
    });
  }

  // C defsym.h S_hcdbridge '#' CLR_BROWN, S_hodbridge '.' CLR_BROWN
  test(tag('a drawbridge is drawn with C\'s symbol and colour'), async () => {
    const { draw } = await import('./draw.js');
    for (const [kind, ch] of [['raised_bridge', '#'], ['lowered_bridge', '\\.']]) {
      hero({ terrain: [{ kind, dx: 1 }] });
      state.messages = [];
      draw();
      const rows = globalThis.fakeTerm.innerHTML.split('\n').slice(1, 22);
      const run = new RegExp(`<span class="k3">[^<]*${ch}`);
      assert.ok(rows.some((r) => run.test(r)), `the page draws the ${kind}`);
    }
  });

  test(tag('the offering ascends: her words, her score and her line (C end.c)'), () => {
    const stored = new Map();
    const before = globalThis.localStorage;
    globalThis.localStorage = { getItem: (k) => stored.get(k) ?? null, setItem: (k, v) => stored.set(k, v) };
    try {
      // a game of no points is not recorded (C topten): she has gold
      const s = hero({ goto: 'astral', items: [{ name: 'gold piece', qty: 500 }, { name: 'Amulet of Yendor' }] });
      const out = JSON.parse(s.step('stage', JSON.stringify({ terrain: [{ kind: 'high_altar' }] })));
      assert.ok(!out.error, JSON.stringify(out));
      state.messages = [];
      keys('#offer', '<Enter>', letterOf('Amulet'));
      // the last lines, the questions of the disclosure and the windows
      for (let i = 0; i < 100 && state.mode !== 'ended'; i++) {
        if (state.messages.length) {
          keys(' ');
          // play.js: the key after the last line starts the end
          if (!state.messages.length && state.mode === 'over') t.beginEnd();
        }
        else if (state.mode === 'prompt' && state.pending.kind === 'YesNo') keys('n');
        else keys('<Escape>');
      }
      assert.equal(state.mode, 'ended', `the game ended, saw: ${seen()}`);
      assert.ok(state.over.dumplog.includes(words.reward), state.over.dumplog);
      const record = [...stored.values()].join('\n');
      assert.match(record, /,ascended/);
    } finally {
      globalThis.localStorage = before;
    }
  });
}
