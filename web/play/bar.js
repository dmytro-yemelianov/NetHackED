// What the touch bar holds for the state the page is in. Pure decisions only:
// a button sends a key that the page already takes, or a command by the name
// the engine knows it by; no rule and no key binding is kept here.

const key = (k, label) => ({ key: k, label: label ?? k });
const cmd = (name, label) => ({ cmd: name, label });

// The keys a direction is answered with (C getdir: what `directionForKey` reads).
const DIRS = [['y', '↖'], ['k', '↑'], ['u', '↗'], ['h', '←'], ['.', '•'], ['l', '→'], ['b', '↙'], ['j', '↓'], ['n', '↘'], ['<', '<'], ['>', '>']];
const PAD = [...'1234567890'];

const bar = (kind, keys, pad = []) => ({ kind, keys, pad });

function menuBar(p, w) {
  const paged = Boolean(p.view.label);
  const { mode } = p.prompt.kind.Menu;
  const turns = paged ? [['^', '⇤'], ['<', '‹'], ['>', '›'], ['|', '⇥']].map(([k, l]) => key(k, l)) : [];
  const keys = [
    ...turns,
    ...(mode === 'Any' ? [key(',', w.page)] : []),
    ...(mode === 'None' ? [] : [key('Enter', w.ok)]),
    key('Escape', w.esc),
  ];
  // (Esc while a count is typed only drops the count, as in C)
  return bar('menu', keys, mode === 'None' ? [] : PAD.map((k) => key(k)));
}

function promptBar(p, w) {
  const esc = key('Escape', w.esc);
  if (p.kind === 'Menu') return p.view ? menuBar(p, w) : null;
  if (p.kind === 'Text') return bar('text', [key('Enter', w.ok), esc]);
  if (p.kind === 'Direction') return bar('direction', [esc], DIRS.map(([k, l]) => key(k, l)));
  if (p.kind === 'Position') return bar('position', [key('.', w.here), esc]);
  if (p.kind === 'Page') return bar('page', [key(' ', w.more), esc]);
  if (p.kind === 'Item') {
    const letters = p.prompt.kind.Item.candidates.map((it) => key(it.letter));
    return bar('item', [key('?', '?'), esc], letters);
  }
  const choices = p.prompt.kind.YesNo.choices;
  const names = { y: w.yes, n: w.no, q: w.quit, a: w.all };
  return bar('yesno', [...[...choices].map((c) => key(c, names[c] ?? c)), esc]);
}

// `words` is the page's STR.bar; null where the bar is not shown.
export function barFor(state, words) {
  const w = words;
  if (state.mode === 'pick' || state.mode === 'ended' || state.mode === 'saved') return null;
  const more = state.messages.length || state.mode === 'over' || state.mode === 'overlay';
  if (more || (state.mode === 'prompt' && state.overlay)) return bar('page', [key(' ', w.more), key('Escape', w.esc)]);
  if (state.mode === 'prompt') return promptBar(state.pending, w);
  return bar(
    'play',
    ['chat', 'run', 'travel', 'retravel', 'inventorybill'].map((n) => cmd(n, w[n])),
    [...['inventory', 'pickup', 'drop', 'pay'].map((n) => cmd(n, w[n])), key('#')],
  );
}
