// An entry of the page as plain data, for render.js and for the tests.
import { context } from './model-base.js';
import { UI } from './strings.js';
import { levelSections } from './model-level.js';
import { depthSections, rateSection } from './model-rates.js';
import { artifactSections, itemSections, monsterSections } from './model-things.js';

const SECTIONS = {
  item: itemSections, monster: monsterSections, artifact: artifactSections, level: levelSections,
  depth: depthSections,
};

// -> the model of an entry, or null where there is none.
export function entryModel(db, kind, id, lang) {
  if (!db[kind]?.has(id)) return null;
  const c = context(db, lang);
  const e = db[kind].get(id);
  const other = lang === 'en' ? 'uk' : 'en';
  let { name } = e;
  if (kind === 'level') name = db.words.level[id];
  if (kind === 'depth') name = { en: UI.en.depthTitle(id), uk: UI.uk.depthTitle(id) };
  const sections = SECTIONS[kind](c, id);
  if (kind in db.rates) sections.push(rateSection(c, kind, id));
  return {
    kind,
    id,
    title: name[lang],
    other: { lang: other, text: name[other] },
    glyph: e.glyph,
    color: e.color,
    sections: sections.filter(Boolean),
  };
}
