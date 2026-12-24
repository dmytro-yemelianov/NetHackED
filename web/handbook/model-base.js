// What the models share. A model is {kind, id, title, other, glyph, color, sections};
// a section is {title, note?, rows?: [{label, parts}], list?: [parts], sections?};
// a part is a string or {text, href}. Nothing here touches the DOM.
import { entryHref } from './route.js';
import { UI } from './strings.js';

export function context(db, lang) {
  const t = UI[lang];
  // A missing word is a fault in data/: no raw code is ever shown in its place.
  const word = (group, code) => {
    const w = db.words[group]?.[code];
    if (!w) throw new Error(`no word for ${group} ${code}`);
    return w[lang];
  };
  const words = (group, codes = []) => codes.map((c) => word(group, c)).join(', ');
  const link = (kind, id) => {
    const e = db[kind].get(id);
    if (!e) throw new Error(`no ${kind} ${id}`);
    const name = kind === 'level' ? word('level', id) : e.name[lang];
    return { text: name, href: entryHref(kind, id) };
  };
  return { db, lang, t, word, words, link };
}

// A row, or nothing where there is no value.
export function row(label, value) {
  if (value === undefined || value === null || value === '') return null;
  return { label, parts: [].concat(typeof value === 'number' ? String(value) : value) };
}

export function section(title, { rows, list, note, sections } = {}) {
  const s = { title, note };
  if (rows) s.rows = rows.filter(Boolean);
  if (list) s.list = list;
  if (sections) s.sections = sections.filter(Boolean);
  const empty = !s.rows?.length && !s.list?.length && !s.sections?.length && !note;
  return empty ? null : s;
}

// The hand-written sentence on what an item or an artifact does.
export function noteSection(c, group, id) {
  const note = c.db.notes[group][id];
  if (!note) return section(c.t.sec.note, { note: c.t.noNote });
  return section(c.t.sec.note, { list: [[note[c.lang]]], note: c.t.checked(note.checked_by, note.checked) });
}

// The levels where a thing always is.
export function whereSection(c, kind, id) {
  const found = c.db.where[kind].get(id) ?? [];
  const list = found.map(({ level, files }) => {
    const all = c.db.level.get(level).files;
    const counts = files.map((f) => f.count);
    const parts = [c.link('level', level), ` — ${c.t.atLeast(Math.min(...counts))}`];
    if (files.length < all.length) parts.push(`, ${c.t.inVariants(files.map((f) => variantName(c, all, f.index)).join(', '))}`);
    return parts;
  });
  return section(c.t.sec.where, { list, note: list.length ? undefined : c.t.nothingAlways });
}

export function variantName(c, files, index) {
  const { role } = files[index];
  return role ? c.t.forRole(c.word('role', role)) : c.t.variant(index + 1, files.length);
}
