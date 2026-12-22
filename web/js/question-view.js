// The question dialog's contents: the engine's text and the controls of its
// kind. Everything the engine says goes in as text, never as HTML.
import { menuAnswer, menuEntries, lineAnswer, words } from './question.js';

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

// Fill the dialog for `q`; returns the element to focus.
export function renderQuestion(q, locale, answer) {
  const w = words(locale);
  el('lblQuestionHeader').textContent = w.header;
  el('btnCloseQuestion').setAttribute('aria-label', w.close);
  el('questionText').textContent = q.text;
  el('questionBody').replaceChildren();
  el('questionFooter').replaceChildren();
  if (q.kind === 'YesNo' || q.kind === 'YesNoQuit') return yesNo(q, w, answer);
  return q.kind === 'Text' ? textLine(w, answer) : menu(q, w, answer);
}
