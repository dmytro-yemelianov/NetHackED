// How often a thing turns up (counts.json): on an entry, by depth; on a depth, by thing.
import { section } from './model-base.js';
import { entryHref } from './route.js';

// A share of 1 and its margin, as percents.
function percent(c, rate, margin) {
  const n = (x) => (x * 100).toFixed(1);
  // unbroken, so that a narrow screen never parts a rate from its margin
  const text = `${n(rate)}%\u00a0±\u00a0${n(margin)}`;
  return c.lang === 'uk' ? text.replace(/\./g, ',') : text;
}

// [1, 2, 3, 7] -> "1–3, 7".
export function ranges(numbers) {
  const runs = [];
  for (const n of numbers) {
    const last = runs.at(-1);
    if (last && last[1] === n - 1) last[1] = n;
    else runs.push([n, n]);
  }
  return runs.map(([a, b]) => (a === b ? String(a) : `${a}–${b}`)).join(', ');
}

// What a rate is, in the words of the file's own numbers.
function basis(c) {
  const n = c.db.counted;
  return c.t.basis({
    levels: n.levels, role: c.word('role', n.role), branch: c.word('dungeon', n.branch),
    first: n.first, last: n.last, rare: n.rareBelow,
  });
}

export function rateSection(c, kind, id) {
  const all = c.db.rates[kind].get(id) ?? [];
  const list = all.filter((r) => !r.rare).map((r) => [
    { text: c.t.depth(r.depth), href: entryHref('depth', String(r.depth)) },
    kind === 'monster' ? ` (${c.t.heroLevel(r.hero_level)})` : '',
    ` — ${percent(c, r.rate, r.margin)}`,
  ]);
  const rare = all.filter((r) => r.rare).map((r) => r.depth);
  if (rare.length) list.push([c.t.rareAt(ranges(rare))]);
  if (!all.length) list.push([c.t.neverSeen]);
  return section(c.t.sec.rates, { list, note: basis(c) });
}

// The things of one kind found at a depth: the counted ones, then the rare ones in a line.
function found(c, kind, title, { rates, rare }) {
  const list = rates.map((r) => [c.link(kind, r.id), ` — ${percent(c, r.rate, r.margin)}`]);
  if (rare.length) {
    const links = rare.map((id) => c.link(kind, id)).sort((a, b) => a.text.localeCompare(b.text, c.lang));
    list.push([`${c.t.rare}: `, ...links.flatMap((l, i) => (i ? [', ', l] : [l]))]);
  }
  return section(title, { list: list.length ? list : [[c.t.neverSeen]] });
}

export function depthSections(c, id) {
  const d = c.db.depth.get(id);
  const s = c.t.sec;
  return [
    section(s.counted, { note: `${basis(c)} ${c.t.heroAt(d.depth, d.hero_level)}` }),
    found(c, 'monster', s.monsters, d.monsters),
    found(c, 'item', s.items, d.items),
    found(c, 'artifact', s.artifacts, d.artifacts),
  ];
}
