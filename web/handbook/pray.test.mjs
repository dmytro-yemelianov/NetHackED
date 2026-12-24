// node --test web/handbook/pray.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { answerModel, changed, DEFAULTS, fill, toQuery } from './pray-model.js';
import { parseHash, prayHref } from './route.js';
import { UI } from './strings.js';

test('an address keeps the form, and the query has the types the calculator reads', () => {
  const values = fill({ altar: 'lawful', temple: '1', luck: '-2', junk: 'x' });
  const route = parseHash(prayHref(changed(values)));
  assert.equal(route.view, 'pray');
  assert.deepEqual(fill(route.values), values);
  assert.deepEqual(toQuery(route.values), {
    alignment: 'neutral', altar: 'lawful', temple: true, record: 10, luck: -2, anger: 0, timeout: 0,
    trouble: 'none', gehennom: false, water: false,
  });
  assert.deepEqual(changed(DEFAULTS), {});
});

const answer = (over) => ({
  verdict: 'pleased', safe: true, water: null, wrath: null, wrath_may_spare: false,
  mend: null, favor_share: null, favor: null, ...over,
});

test('counted draws have their share, the others only their names', () => {
  for (const lang of ['en', 'uk']) {
    const w = UI[lang].pray;
    const m = answerModel(answer({
      mend: { of: 0, outcomes: [['nothing', 0], ['worst', 0]] },
      favor_share: [3, 7], favor: { of: 4, outcomes: [['weapon', 1]] },
    }), lang);
    assert.equal(m.status, w.verdict.pleased);
    assert.deepEqual(m.notes, [w.safe, w.follows.pleased]);
    assert.deepEqual(m.lists, [
      { title: w.mendByLuck, lines: [w.mend.nothing, w.mend.worst] },
      { title: w.favorTitle(43), lines: [w.share(w.favor.weapon, 1, 4, 25)] },
    ]);
  }
});

test('every code the engine may answer with has words', () => {
  const codes = {
    verdict: ['moloch', 'gehennom', 'too_soon', 'water_abroad', 'angry', 'not_your_god', 'pleased', 'undead'],
    mend: ['nothing', 'worst', 'major', 'worst_and_major', 'all'],
    favor: ['nothing', 'weapon', 'tune', 'golden_glow', 'uncurse', 'progress', 'crowned', 'spell'],
    wrath: ['displeased', 'teaches', 'punishes', 'curses', 'minion', 'zaps'],
  };
  for (const lang of ['en', 'uk']) {
    const w = UI[lang].pray;
    for (const [group, list] of Object.entries(codes)) for (const c of list) assert.ok(w[group][c], `${lang} ${group} ${c}`);
    for (const c of codes.verdict) assert.ok(w.follows[c], `${lang} follows ${c}`);
    assert.equal(answerModel(answer({ water: false }), lang).notes[2], w.waterUnholy);
  }
});
