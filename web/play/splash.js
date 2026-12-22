// The title screen, once at the page's start: ANSI art in the terminal (splash-art.js). Any key or
// a tap opens the game. `?splash=0` leaves it out.
import { term, pixel, params } from './env.js';
import { STR } from './strings.js';
import { esc } from './util.js';
import { COLS, ROWS, COME, picture } from './splash-art.js';

const still = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
const STEP = 1000 / 12;
let open = params.get('splash') !== '0', begun = null;

export const splashOpen = () => open;

const now = () => (still ? COME : (performance.now() - begun) / 1000);

function html({ chars, fg, bg }) {
  const lines = [];
  for (let y = 0; y < ROWS; y++) {
    let line = '';
    for (let x = 0; x < COLS;) {
      const i = y * COLS + x;
      let n = 1;
      while (x + n < COLS && fg[i + n] === fg[i] && bg[i + n] === bg[i]) n++;
      line += `<span class="a${fg[i]} b${bg[i]}">${esc(chars.slice(i, i + n).join(''))}</span>`;
      x += n;
    }
    lines.push(line);
  }
  return lines.join('\n');
}

export function splashDraw() {
  begun ??= performance.now();
  const t = now();
  const words = [[7, STR.tagline, 7], [22, 'Yemelianov (Emelyanov Dmytro)', 8]];
  if (t % 1.2 < 0.8 || still) words.push([23, STR.anyKey, 15]);
  const p = picture(t, words);
  if (pixel) pixel.drawAnsi(p.chars.join(''), p.fg, p.bg);
  else term.innerHTML = html(p);
}

function close(redraw) {
  open = false;
  redraw();
}

// A key while the title shows; true when it is done with. The display's keys go on to their own.
export function splashKey(e, redraw) {
  if (!open || /^F\d+$/.test(e.key)) return false;
  if (e.metaKey || e.ctrlKey || e.altKey || ['Shift', 'Control', 'Alt', 'Meta', 'CapsLock'].includes(e.key)) return true;
  e.preventDefault();
  if (!e.repeat) close(redraw);
  return true;
}

export function splashStart(redraw) {
  if (!open) return;
  // The tap must not also choose a hero under the title.
  window.addEventListener('click', (e) => {
    if (!open || e.target.closest?.('.project-links')) return;
    e.stopPropagation();
    close(redraw);
  }, { capture: true });
  if (still) return;
  const id = setInterval(() => (open ? redraw() : clearInterval(id)), STEP);
}
