// An entry of the page as plain data, for render.js and for the tests.
import { context } from './model-base.js';
import { levelSections } from './model-level.js';
import { artifactSections, itemSections, monsterSections } from './model-things.js';

const SECTIONS = {
  item: itemSections, monster: monsterSections, artifact: artifactSections, level: levelSections,
};

// -> the model of an entry, or null where there is none.
export function entryModel(db, kind, id, lang) {
  if (!db[kind]?.has(id)) return null;
  const c = context(db, lang);
  const e = db[kind].get(id);
  const other = lang === 'en' ? 'uk' : 'en';
  const name = kind === 'level' ? db.words.level[id] : e.name;
  return {
    kind,
    id,
    title: name[lang],
    other: { lang: other, text: name[other] },
    glyph: e.glyph,
    color: e.color,
    // P2 adds the rate of an entry here, as one more section.
    sections: SECTIONS[kind](c, id).filter(Boolean),
  };
}
