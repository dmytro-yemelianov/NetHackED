// The JSON of data/ and notes.json, indexed: one map by kind, the entries the search
// reads, and where each monster, item and artifact always is (from ways.json).

export const FILES = ['data/items.json', 'data/monsters.json', 'data/artifacts.json',
  'data/words.json', 'data/ways.json', 'notes.json'];

const byId = (list) => new Map(list.map((e) => [e.id, e]));

// ways.json names two Quest files by the role's male name, words and artifacts.json by
// C's monster. Until the generator writes one of them, the page reads both.
const ROLE_ALIAS = { CAVEMAN: 'CAVE_DWELLER', PRIEST: 'CLERIC' };

const asRole = (file) => ({ ...file, role: ROLE_ALIAS[file.role] ?? file.role });

// Level id (words `level`) -> the level of ways.json.
const levelMap = (levels) => new Map(levels.map((l) => [l.level, { ...l, files: l.files.map(asRole) }]));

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
  return out;
}

// `json(name)` gives the parsed content of one of FILES.
export function buildDb(json) {
  const [items, monsters, artifacts, words, ways, notes] = FILES.map(json);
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
  };
  db.entries = searchEntries(db);
  return db;
}
