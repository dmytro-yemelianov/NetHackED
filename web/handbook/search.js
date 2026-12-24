// Search by name in either language, with a filter by kind.

export function normalize(s) {
  return s.toLocaleLowerCase('uk').replace(/[’ʼ‘`]/g, "'").replace(/\s+/g, ' ').trim();
}

// Lower is better: the whole name, its start, the start of a word, anywhere.
function rank(name, query) {
  if (name === query) return 0;
  if (name.startsWith(query)) return 1;
  if (` ${name}`.includes(` ${query}`)) return 2;
  return 3;
}

// Every word of the query has to be in one name. -> the best rank, or null.
function match(names, query, words) {
  let best = null;
  for (const raw of names) {
    const name = normalize(raw);
    if (!words.every((w) => name.includes(w))) continue;
    const r = rank(name, query);
    if (best === null || r < best) best = r;
  }
  return best;
}

// -> the entries that fit, best first; with no query, all of the kind by name.
export function search(entries, q, kind = '', lang = 'en') {
  const query = normalize(q);
  const words = query.split(' ');
  const found = [];
  for (const e of entries) {
    // A depth is listed with the levels.
    if (kind && e.kind !== kind && !(kind === 'level' && e.kind === 'depth')) continue;
    const r = query ? match([...e.text.en, ...e.text.uk], query, words) : 0;
    if (r !== null) found.push([r, e]);
  }
  const collator = new Intl.Collator(lang, { numeric: true });
  found.sort((a, b) => a[0] - b[0] || collator.compare(a[1].name[lang], b[1].name[lang]));
  return found.map(([, e]) => e);
}
