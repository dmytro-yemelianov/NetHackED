// The dialog of the engine's pending question on the developer page. It is
// shown while session.pendingQuestionJson() gives one; every way out of it
// (an answer, Escape, the cross, a close) answers. A position is picked on a
// map the dialog draws (the page's own map is behind the modal dialog). Decisions: question.js.
import { renderQuestion } from './question-view.js';
import { directionForKey } from '../pkg/nethacked_wasm.js';
import { keyAnswer, rowOfKey, botAnswer, QUIT } from './question.js';

const el = (id) => document.getElementById(id);

// The map of a position question: the screen and the engine's start square.
const mapOf = (session) => ({
  rows: JSON.parse(session.screen_json()),
  cursor: JSON.parse(session.cursorStartJson('question:answer')),
  dirOf: (key) => JSON.parse(directionForKey(key)),
});

// `getSession()`: the live session; `run(act, arg)`: the page's doAction;
// `getLocale()`: 'en' or 'uk'.
export function createQuestionDialog({ getSession, run, getLocale }) {
  const dialog = el('questionDialog');
  let shown = null;
  let bot = false;

  function pending() {
    try { return JSON.parse(getSession().pendingQuestionJson()); } catch { return null; }
  }

  function answer(a) {
    if (!shown) return;
    // a refused answer keeps the question: show it again
    if (run(a.act, a.arg) === null && pending()) sync();
  }

  // Show, refresh or close the dialog to match the engine.
  function sync() {
    const q = pending();
    if (!q) {
      shown = null;
      if (dialog.open) dialog.close();
      return;
    }
    const same = dialog.open && JSON.stringify(shown) === JSON.stringify(q);
    shown = q;
    if (same) return;
    const focus = renderQuestion(q, getLocale(), answer, () => mapOf(getSession()));
    if (!dialog.open) dialog.showModal();
    focus.focus();
  }

  // After each step: the arena answers by itself, a player is asked.
  function after() {
    if (!bot) return sync();
    const q = pending();
    if (q) { const a = botAnswer(q); run(a.act, a.arg); }
  }

  function asBot(fn) {
    bot = true;
    try { return fn(); } finally { bot = false; }
  }

  dialog.addEventListener('cancel', (e) => { e.preventDefault(); answer(QUIT); });
  el('btnCloseQuestion').addEventListener('click', () => answer(QUIT));
  dialog.addEventListener('close', () => { if (shown && pending()) answer(QUIT); });
  dialog.addEventListener('keydown', (e) => {
    if (!shown || e.target.id === 'questionLine' || e.ctrlKey || e.metaKey || e.altKey) return;
    const a = keyAnswer(shown, e.key);
    if (a && e.key !== 'Escape') { e.preventDefault(); answer(a); return; }
    const i = rowOfKey(shown, e.key);
    const box = i >= 0 && dialog.querySelector(`input[data-row="${i}"]`);
    if (box) { e.preventDefault(); box.checked = !box.checked; box.dispatchEvent(new Event('change')); }
  });
  // ?dev=1 only: lets a test stage a question on the live session
  if (new URLSearchParams(location.search).get('dev') === '1') window.nethackedSession = getSession;

  return { sync, after, asBot, isOpen: () => dialog.open };
}
