// The page's addresses, all in the hash:
//   #/                      the list of everything
//   #/?q=bag&k=item         a search
//   #/item/ARROW            an entry (item, monster, artifact, level)
//   #/depth/5               what turns up at a depth (listed with the levels)
//   #/price?p=40&k=sells    the price calculator and what was asked of it

export const KINDS = ['item', 'monster', 'artifact', 'level', 'depth'];

export function priceHref(values = {}) {
  const s = new URLSearchParams(values).toString();
  return s ? `#/price?${s}` : '#/price';
}

export function entryHref(kind, id) {
  return `#/${kind}/${encodeURIComponent(id)}`;
}

export function listHref(q = '', kind = '') {
  const p = new URLSearchParams();
  if (q) p.set('q', q);
  if (kind) p.set('k', kind);
  const s = p.toString();
  return s ? `#/?${s}` : '#/';
}

export function parseHash(hash) {
  const text = hash.replace(/^#\/?/, '');
  const [path, query = ''] = text.split('?');
  const [kind, id] = path.split('/');
  if (path === 'price') return { view: 'price', values: Object.fromEntries(new URLSearchParams(query)) };
  if (KINDS.includes(kind) && id) {
    try {
      return { view: 'entry', kind, id: decodeURIComponent(id) };
    } catch {
      return { view: 'list', q: '', kind: '' };
    }
  }
  const p = new URLSearchParams(query);
  const k = p.get('k') ?? '';
  return { view: 'list', q: p.get('q') ?? '', kind: KINDS.includes(k) ? k : '' };
}
