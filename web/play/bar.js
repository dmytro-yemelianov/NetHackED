// What the touch bar and the panel hold for the state the page is in. Pure decisions only:
// a button sends a key that the page already takes, or a command by the name
// the engine knows it by; no rule and no key binding is kept here.

import { pickRows } from './pick-list.js';

const key = (k, label) => ({ key: k, label: label ?? k });
const cmd = (name, label) => ({ cmd: name, label });

// The keys a direction is answered with (C getdir: what `directionForKey` reads).
const DIRS = [['y', '↖'], ['k', '↑'], ['u', '↗'], ['h', '←'], ['.', '•'], ['l', '→'], ['b', '↙'], ['j', '↓'], ['n', '↘'], ['<', '<'], ['>', '>']];
// The same by the hero's facing (fp-keys.js), for the first-person view.
const AHEAD = [7, 8, 9, 4, null, 6, 1, 2, 3];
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

function promptBar(p, w, fp) {
  const esc = key('Escape', w.esc);
  if (p.kind === 'Menu') return p.view ? menuBar(p, w) : null;
  if (p.kind === 'Text') return bar('text', [key('Enter', w.ok), esc]);
  if (p.kind === 'Direction') {
    return bar('direction', [esc], DIRS.map(([k, l], i) => ({ ...key(k, l), ...(fp && AHEAD[i] ? { code: `Numpad${AHEAD[i]}` } : {}) })));
  }
  if (p.kind === 'Position') return bar('position', [key('.', w.here), esc]);
  if (p.kind === 'Page') return bar('page', [key(' ', w.more), esc]);
  if (p.kind === 'Item') {
    // a button for each row of the list; the way to the other list stands by Esc
    const rows = pickRows(p.prompt.kind.Item, p.prompt.text ?? '', Boolean(p.pick?.whole), {}).map((r) => key(r.key));
    const turns = (b) => b.key === '*' || b.key === '?';
    return bar('item', [...rows.filter(turns), esc], rows.filter((b) => !turns(b)));
  }
  const choices = p.prompt.kind.YesNo.choices;
  const names = { y: w.yes, n: w.no, q: w.quit, a: w.all };
  return bar('yesno', [...[...choices].map((c) => key(c, names[c] ?? c)), esc]);
}

// Before the hall's portraits: `hall` is { pet, saved }, what the pet's button says and the saves.
function hallBar({ pet, saved }, w) {
  return bar('hall', [key('ArrowLeft', '←'), key('Enter', w.begin), key('ArrowRight', '→')],
    [key('p', pet), key('*', w.any), ...saved.map((name, i) => key(String(i + 1), name))]);
}

// The choice of a character: `choice` is what choice.js says it waits for.
function choiceBar({ yesno, paged, rows, pet, saved }, w) {
  const answers = yesno ? [['y', w.yes], ['n', w.no], ['a', w.all], ['q', w.quit]] : [['Enter', w.ok], ['Escape', w.esc]];
  const turns = paged ? [key('<', '‹'), key('>', '›')] : [];
  return bar(
    'choice',
    [...turns, ...answers.map(([k, l]) => key(k, l)), key('=', pet), ...saved.map((name, i) => key(String(i + 1), name))],
    rows.map((k) => key(k)),
  );
}

// Walking by the facing, where no key is at hand.
const WALK = [key('ArrowLeft', '←'), key('ArrowUp', '↑'), key('ArrowDown', '↓'), key('ArrowRight', '→')];

// `words` is the page's STR.bar; null where the bar is not shown. `hall`: the hall of heroes is
// open; `fp`: the first-person view is; `help`: the window of the keys.
export function barFor(state, words, { hall = null, fp = false, help = false, choice = null } = {}) {
  const w = words;
  if (help) return bar('page', [key(' ', w.more), key('Escape', w.esc)]);
  if (hall) return hallBar(hall, w);
  if (choice) return choiceBar(choice, w);
  if (state.mode === 'pick' || state.mode === 'ended' || state.mode === 'saved') return null;
  const more = state.messages.length || state.mode === 'over' || state.mode === 'overlay';
  if (more || (state.mode === 'prompt' && state.overlay)) return bar('page', [key(' ', w.more), key('Escape', w.esc)]);
  if (state.mode === 'prompt') return promptBar(state.pending, w, fp);
  // What fits now comes first; the rest fits always. Where something is underfoot one can look.
  const now = (state.actions ?? []).filter((n) => w[n]);
  const here = now.some((n) => ['pickup', 'up', 'down', 'offer'].includes(n));
  const looks = ['look', 'glance'].filter((n) => w[n] && (here || n === 'glance'));
  return bar(
    'play',
    [...(fp ? WALK : ['travel', 'retravel', 'run'].map((n) => cmd(n, w[n]))), cmd('inventory', w.inventory), key('#')],
    [...now, 'search', 'drop', ...looks].map((n) => cmd(n, w[n])),
  );
}
