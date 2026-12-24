// The JSON of data/ and notes.json, indexed: one map by kind, the entries the search
// reads, where each monster, item and artifact always is (from ways.json), and how often
// it turns up (from counts.json).
import { UI } from './strings.js';

export const FILES = ['data/items.json', 'data/monsters.json', 'data/artifacts.json',
  'data/words.json', 'data/ways.json', 'data/counts.json', 'notes.json'];

const byId = (list) => new Map(list.map((e) => [e.id, e]));

// Level id (words `level`) -> the level of ways.json.
const levelMap = (levels) => new Map(levels.map((l) => [l.level, l]));

// kind -> id -> [{level, files: [{index, role, count}]}]: the files of a level that always
// hold it, out of all the files of that level.
function whereAlways(levels) {
  const where = { item: new Map(), monster: new Map(), artifact: new Map() };
  const fields = { item: 'items', monster: 'monsters', artifact: 'artifacts' };
  for (const l of levels) {
    for (const [kind, field] of Object.entries(fields)) {
      const here = new Map();
      l.files.forEach((f, index) => {
        for (const { id, count } of f[field]) {
          if (!here.has(id)) here.set(id, []);
          here.get(id).push({ index, role: f.role, count });
        }
      });
      for (const [id, files] of here) {
        if (!where[kind].has(id)) where[kind].set(id, []);
        where[kind].get(id).push({ level: l.level, files });
      }
    }
  }
  return where;
}

const KIND_OF = { monsters: 'monster', items: 'item', artifacts: 'artifact' };

// counts.json names a thing by its place in `ids`. -> `depth`, the depths by their number as a
// string, each with `rates` [{id, rate, margin}], commonest first, and `rare` ids by kind; and
// `rates`, kind -> id -> [{depth, hero_level, rate, margin} or {depth, hero_level, rare: true}].
function countIndex(counts) {
  const depth = new Map();
  const rates = { item: new Map(), monster: new Map(), artifact: new Map() };
  for (const d of counts.depths) {
    const here = { depth: d.depth, hero_level: d.hero_level, levels: d.levels };
    for (const [field, kind] of Object.entries(KIND_OF)) {
      const id = (i) => counts.ids[field][i];
      const found = d[field].rates.map(([i, rate, margin]) => ({ id: id(i), rate, margin }));
      here[field] = { rates: found.sort((a, b) => b.rate - a.rate), rare: d[field].rare.map(id) };
      const all = [...found, ...here[field].rare.map((r) => ({ id: r, rare: true }))];
      for (const { id: thing, ...rest } of all) {
        if (!rates[kind].has(thing)) rates[kind].set(thing, []);
        rates[kind].get(thing).push({ depth: d.depth, hero_level: d.hero_level, ...rest });
      }
    }
    depth.set(String(d.depth), here);
  }
  const { role, branch, levels, rare_below: rareBelow } = counts;
  const range = { first: counts.depths[0].depth, last: counts.depths.at(-1).depth };
  return { depth, rates, counted: { role, branch, levels, rareBelow, ...range } };
}

// What the search reads of an entry: its names in both languages.
function entry(kind, id, names, sub) {
  const en = names.map((n) => n.en);
  const uk = names.map((n) => n.uk);
  return { kind, id, name: names[0], sub, text: { en, uk } };
}

function searchEntries(db) {
  const word = (group, code) => db.words[group][code];
  const out = [];
  for (const it of db.item.values()) out.push(entry('item', it.id, [it.name], word('item_class', it.class)));
  for (const m of db.monster.values()) {
    const names = [m.name, m.name_male, m.name_female].filter(Boolean);
    out.push(entry('monster', m.id, names, word('monster_class', m.class)));
  }
  for (const a of db.artifact.values()) {
    out.push(entry('artifact', a.id, [a.name], db.item.get(a.base)?.name));
  }
  for (const l of db.level.values()) {
    out.push(entry('level', l.level, [word('level', l.level)], word('dungeon', l.dungeon)));
  }
  for (const d of db.depth.keys()) {
    const name = { en: UI.en.depthTitle(d), uk: UI.uk.depthTitle(d) };
    out.push(entry('depth', d, [name], db.words.dungeon[db.counted.branch]));
  }
  return out;
}

// `json(name)` gives the parsed content of one of FILES.
export function buildDb(json) {
  const [items, monsters, artifacts, words, ways, counts, notes] = FILES.map(json);
  const levels = levelMap(ways.levels);
  const db = {
    // C's spare looks have no name and are not listed.
    item: byId(items.items.filter((i) => i.name)),
    monster: byId(monsters.monsters),
    artifact: byId(artifacts.artifacts),
    level: levels,
    words: words.words,
    seeds: ways.seeds,
    branches: ways.branches,
    where: whereAlways([...levels.values()]),
    notes,
    ...countIndex(counts),
  };
  db.entries = searchEntries(db);
  return db;
}
