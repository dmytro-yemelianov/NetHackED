// The models as DOM. Text goes in as text nodes only: no markup is built from data.

export function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v !== undefined && v !== null) node.setAttribute(k, v);
  }
  node.append(...children.filter((c) => c !== null && c !== undefined));
  return node;
}

const partNode = (p) => (typeof p === 'string' ? p : el('a', { href: p.href }, p.text));
const partNodes = (parts) => parts.map(partNode);

function sectionNode(s, depth) {
  const node = el('section', {}, el(`h${depth}`, {}, s.title));
  if (s.note) node.append(el('p', { class: 'note' }, s.note));
  if (s.rows?.length) {
    node.append(el('dl', {}, ...s.rows.map((r) => (
      el('div', {}, el('dt', {}, r.label), el('dd', {}, ...partNodes(r.parts)))
    ))));
  }
  if (s.list?.length) node.append(el('ul', {}, ...s.list.map((parts) => el('li', {}, ...partNodes(parts)))));
  for (const inner of s.sections ?? []) node.append(sectionNode(inner, Math.min(depth + 1, 6)));
  return node;
}

export function entryNode(model, t, backHref) {
  const glyph = model.glyph
    ? el('span', { class: `glyph col-${model.color}`, 'aria-hidden': 'true' }, model.glyph) : null;
  return el('article', {},
    el('p', {}, el('a', { href: backHref, class: 'back' }, `← ${t.back}`)),
    el('h2', { tabindex: '-1' }, glyph, model.title),
    el('p', { class: 'other', lang: model.other.lang }, model.other.text),
    el('p', { class: 'kind' }, t.kind[model.kind]),
    ...model.sections.map((s) => sectionNode(s, 3)));
}

function resultNode(e, lang, t, href) {
  const other = e.name[lang === 'en' ? 'uk' : 'en'];
  const sub = [t.kind[e.kind], e.sub?.[lang]].filter(Boolean).join(' · ');
  return el('li', {}, el('a', { href },
    el('span', { class: 'name' }, e.name[lang]),
    el('span', { class: 'sub' }, `${sub} — ${other}`)));
}

// `shown` of `found`, with a button for the rest.
export function listNode(found, shown, lang, t, hrefOf, onMore) {
  const list = el('ul', { class: 'results' },
    ...found.slice(0, shown).map((e) => resultNode(e, lang, t, hrefOf(e.kind, e.id))));
  const node = el('div', {}, list);
  if (found.length > shown) {
    const more = el('button', { type: 'button' }, t.more(Math.min(100, found.length - shown)));
    more.addEventListener('click', () => onMore(shown));
    node.append(more);
  }
  return node;
}
