// The question dialog's contents: the engine's text and the controls of its
// kind. Everything the engine says goes in as text, never as HTML.
import {
  menuAnswer, menuEntries, lineAnswer, positionAnswer, cellAt, cursorKey, words,
} from './question.js';

const el = (id) => document.getElementById(id);

function button(label, fn) {
  const b = document.createElement('button');
  b.className = 'start-btn';
  b.textContent = label;
  b.style.minHeight = '2.75rem';
  b.addEventListener('click', fn);
  el('questionFooter').append(b);
  return b;
}

function yesNo(q, w, answer) {
  const yes = button(`${w.yes} (y)`, () => answer({ act: 'answer', arg: 'y' }));
  button(`${w.no} (n)`, () => answer({ act: 'answer', arg: 'n' }));
  if (q.kind === 'YesNoQuit') button(`${w.quit} (q)`, () => answer({ act: 'answer', arg: 'q' }));
  return yes;
}

function textLine(w, answer) {
  const input = document.createElement('input');
  input.type = 'text';
  input.id = 'questionLine';
  input.style.cssText = 'width:100%; min-height:2.75rem; font-size:16px; padding:0.4rem; background:#000; color:#fff; border:1px solid var(--border-color); font-family:var(--font-mono); border-radius:4px;';
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { e.preventDefault(); answer(lineAnswer(input.value)); }
  });
  el('questionBody').append(input);
  button(w.ok, () => answer(lineAnswer(input.value)));
  return input;
}

function menu(q, w, answer) {
  const ticked = new Set();
  menuEntries(q).forEach(({ title, row, i }) => {
    if (title !== undefined) {
      const head = document.createElement('div');
      head.style.cssText = 'font-family:var(--font-mono); font-weight:700; padding-top:0.5rem;';
      head.textContent = title;
      el('questionBody').append(head);
      return;
    }
    const label = document.createElement('label');
    // a finger's height for the row
    label.style.cssText = 'display:block; font-family:var(--font-mono); cursor:pointer; min-height:2.75rem; padding:0.6rem 0;';
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.dataset.row = String(i);
    box.addEventListener('change', () => { if (box.checked) ticked.add(i); else ticked.delete(i); });
    label.append(box, ` ${row.letter} - ${row.text}`);
    el('questionBody').append(label);
  });
  return button(w.ok, () => answer(menuAnswer([...ticked])));
}

// The map of a position question: a click or a tap picks a square; the keys
// move a marked cursor from the engine's start square and . picks it.
// `map`: `{ rows, cursor, dirOf }`, `rows` as the engine's screen_json.
function positionMap(map, answer) {
  const lines = map.rows.map((row) => row.map(([ch]) => ch).join(''));
  let at = { ...map.cursor };
  const pre = document.createElement('pre');
  pre.id = 'questionMap';
  pre.tabIndex = 0;
  pre.style.cssText = 'display:inline-block; margin:0; padding:0; line-height:1.3; font-size:min(10px, 1.4vw); font-family:var(--font-mono); cursor:crosshair;';
  const draw = () => {
    const mark = document.createElement('span');
    mark.style.cssText = 'background:#fff; color:#000;';
    mark.textContent = lines[at.y][at.x];
    const before = [...lines.slice(0, at.y), lines[at.y].slice(0, at.x)].join('\n');
    const after = [lines[at.y].slice(at.x + 1), ...lines.slice(at.y + 1)].join('\n');
    pre.replaceChildren(before, mark, after);
  };
  pre.addEventListener('click', (e) => answer(positionAnswer(cellAt(e, pre.getBoundingClientRect()))));
  pre.addEventListener('keydown', (e) => {
    const step = e.ctrlKey || e.metaKey || e.altKey ? null : cursorKey(at, e.key, map.dirOf);
    if (!step) return;
    e.preventDefault();
    if (step.pick) answer(positionAnswer(step.pick));
    else { at = step.at; draw(); }
  });
  draw();
  el('questionBody').append(pre);
  return pre;
}

// Fill the dialog for `q`; returns the element to focus.
// `map` is read for a position question only.
export function renderQuestion(q, locale, answer, map) {
  const w = words(locale);
  el('lblQuestionHeader').textContent = w.header;
  el('btnCloseQuestion').setAttribute('aria-label', w.close);
  el('questionText').textContent = q.text;
  el('questionBody').replaceChildren();
  el('questionFooter').replaceChildren();
  if (q.kind === 'YesNo' || q.kind === 'YesNoQuit') return yesNo(q, w, answer);
  if (q.kind === 'Position') return positionMap(map(), answer);
  return q.kind === 'Text' ? textLine(w, answer) : menu(q, w, answer);
}
