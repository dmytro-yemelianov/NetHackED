// The page's addresses, all in the hash:
//   #/                      the list of everything
//   #/?q=bag&k=item         a search
//   #/item/ARROW            an entry (item, monster, artifact, level)
// A view that is not an entry kind (P2's price calculator) gets its own branch here.

export const KINDS = ['item', 'monster', 'artifact', 'level'];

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
