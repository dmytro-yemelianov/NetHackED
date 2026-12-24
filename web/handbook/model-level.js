// The entry of a level: where it was seen, and what its files always put on it.
import { row, section, variantName } from './model-base.js';
import { entryHref } from './route.js';

// A depth that has counts links to them.
const depthPart = (c, depth) => (c.db.depth.has(String(depth))
  ? { text: c.t.depth(depth), href: entryHref('depth', String(depth)) } : c.t.depth(depth));
const depthList = (c, depths) => depths.map((d) => (
  [depthPart(c, d.depth), ` — ${c.t.seenIn(d.seeds, c.db.seeds.count)}`]
));

function depthSection(c, level) {
  const { first, count } = c.db.seeds;
  return section(c.t.sec.depth, { list: depthList(c, level.depths), note: c.t.seenAt(first, count) });
}

// The branches that lead into the level's dungeon.
function entranceSection(c, level) {
  const into = c.db.branches.filter((b) => b.to === level.dungeon);
  return section(c.t.sec.entrance, { sections: into.map((b) => {
    if (!b.from) return { title: c.word('dungeon', b.to), note: c.t.noDepth };
    return { title: c.t.from(c.word('dungeon', b.from)), list: depthList(c, b.depths) };
  }) });
}

const counted = (c, kind, list) => list.map(({ id, count }) => [c.link(kind, id), ` — ${c.t.atLeast(count)}`]);
const named = (c, group, list) => list.map(({ id, count }) => [`${c.word(group, id)} — ${c.t.atLeast(count)}`]);

function fileSections(c, file) {
  const s = c.t.sec;
  return [
    section(s.monsters, { list: counted(c, 'monster', file.monsters) }),
    section(s.items, { list: counted(c, 'item', file.items) }),
    section(s.artifacts, { list: counted(c, 'artifact', file.artifacts) }),
    section(s.features, { list: named(c, 'feature', file.features) }),
    section(s.traps, { list: named(c, 'trap', file.traps) }),
  ];
}

export function levelSections(c, id) {
  const level = c.db.level.get(id);
  const { files } = level;
  const variants = files.map((file, i) => ({
    title: files.length > 1 ? variantName(c, files, i) : c.t.sec.always,
    note: c.t.loads(file.loads),
    sections: fileSections(c, file).filter(Boolean),
  }));
  const note = !files.length ? c.t.noFile : files.length > 1 ? c.t.oneOf : undefined;
  return [
    section(c.t.sec.place, { rows: [row(c.t.f.dungeon, c.word('dungeon', level.dungeon))] }),
    depthSection(c, level),
    entranceSection(c, level),
    section(c.t.sec.files, { note }),
    ...variants,
  ];
}
