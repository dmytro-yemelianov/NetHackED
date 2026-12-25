import { term, pixel } from './env.js';
import { state, loadScreen } from './state.js';
import { COLS, ROWS, STR, ROLES, ROLE, PETS } from './strings.js';
import { esc, pad } from './util.js';
import { menuLines, menuHeadings } from './prompt.js';
import { saves } from './saves.js';
import { panelDraw, touchSync } from './touch.js';
import { fitTerm } from './fit-math.js';
import { windowLeft } from './pick-list.js';
import { helpWindow } from './help.js';
import { fpSync } from './fp.js';
import { splashDraw, splashOpen } from './splash.js';

// C colour index (include/color.h CLR_*) to the CSS class .k<n>; remembered
// cells are dimmed, the hero is bold, the getpos cursor is reversed.
function cellClass(cell, x, y) {
  const cur = state.cursor;
  if (state.mode === 'prompt' && cur && cur.x === x && cur.y === y) return 'c-cur';
  if (cell[1] === 'Remembered') return 'c-dim';
  if (cell[3]) return 'c-pet'; // C hilite_pet: wintty.c term_start_attr(petattr), ATR_INVERSE
  if (cell[1] === 'Blank') return '';
  return cell[1] === 'Hero' ? `k${cell[2]} c-hero` : `k${cell[2]}`;
}

function cellLine(row, y) {
  let out = '';
  let run = '';
  let runCls = '';
  const flush = () => {
    if (!run) return;
    out += runCls ? `<span class="${runCls}">${esc(run)}</span>` : esc(run);
    run = '';
  };
  row.forEach((cell, x) => {
    const cls = cellClass(cell, x, y);
    if (cls !== runCls) {
      flush();
      runCls = cls;
    }
    run += cell[0];
  });
  flush();
  return out;
}

// The pixel renderer's role for a map cell: by kind, and for terrain by its
// C map symbol (drawing, not a rule). Remembered cells are dimmed.
function cellRole(cell) {
  const [ch, kind, color] = cell;
  if (kind === 'Hero') return ROLE.hero;
  if (cell[3]) return ROLE.accent; // the pet: the pixel palettes have no inverse
  if (kind === 'Monster' || kind === 'Warning') return ROLE.monster;
  if (kind === 'Remembered') return ROLE.dim;
  if (kind === 'Object') return ch === '$' ? ROLE.gold : ROLE.item;
  if (kind === 'Trap' || kind === 'Zap') return ROLE.accent;
  if (kind !== 'Terrain') return ROLE.text;
  if (ch === '<' || ch === '>') return ROLE.stairs;
  if (ch === '+' || ((ch === '|' || ch === '-') && color === 3)) return ROLE.door;
  if (ch === '|' || ch === '-') return ROLE.wall;
  // C defsym.h:138-139: lava is CLR_RED, a wall of lava CLR_ORANGE, both `}` as
  // water is; the palettes' red is the monsters' role
  if (ch === '}' && (color === 1 || color === 9)) return ROLE.monster;
  if (ch === '}' || ch === '~') return ROLE.water;
  return ROLE.text;
}

// C's two status lines, fitted and localized by the engine.
export function statusLines() {
  const [l1, l2] = JSON.parse(state.session.statusJson(state.showTime, state.showExp)).lines;
  return [state.packLabel ? `${l1}  [${state.packLabel}]` : l1, l2];
}

// Menu rows drawn as headings: row index -> first column of the window.
let headings = new Map();

// Lays a window over the screen's lines, right-aligned like NetHack's menus.
function overlay(lines, win, heads) {
  const left = windowLeft(win, COLS), width = COLS - left;
  heads.forEach((i) => headings.set(i + 1, left));
  win.slice(0, 22).forEach((l, i) => {
    const row = i + 1;
    lines[row] = (lines[row] ?? pad('')).slice(0, left) + pad(' ' + l).slice(0, width);
  });
}

export function draw() {
  if (splashOpen()) {
    splashDraw();
    fit();
    return;
  }
  const lines = [];
  headings = new Map();
  const help = helpWindow(21);
  if (state.mode === 'pick') {
    lines.push(...pickScreen());
    if (help) overlay(lines, help.lines, help.heads);
  } else {
    const msg = state.messages.length ? state.messages[0] : state.message;
    lines.push(pad(msg));
    loadScreen();
    for (const row of state.screen) lines.push(pad(row.map((c) => c[0]).join('')));
    lines.push(...statusLines().map(pad));
    // a window waits for the --More-- of the lines before it (C tty_display_nhwindow)
    const win = help?.lines ?? (state.messages.length ? null : state.overlay || menuLines());
    if (win) overlay(lines, win, help?.heads ?? menuHeadings());
  }
  while (lines.length < ROWS) lines.push(pad(''));
  const mapShown = !help && state.mode !== 'pick' && (state.messages.length > 0 || (!state.overlay && !menuLines()));
  if (pixel) drawPixel(lines.slice(0, ROWS), mapShown);
  term.innerHTML = lines
    .slice(0, ROWS)
    .map((l, i) => {
      if (mapShown && i >= 1 && i <= 21) return cellLine(state.screen[i - 1], i - 1);
      const at = headings.get(i);
      return at === undefined ? esc(l) : `${esc(l.slice(0, at))}<span class="c-head">${esc(l.slice(at))}</span>`;
    })
    .join('\n');
  touchSync(); // the bar's class first: fit() needs the room it leaves
  fit();
  fpSync(lines[0], (y, from, to) => cellLine(state.screen[y].slice(from, to), y));
  panelDraw();
}

export function pickScreen() {
  const out = [
    '',
    `  ${STR.tagline}`,
    '  from Yemelianov (Emelyanov Dmytro)',
    '',
    `  ${STR.pick}`,
    '',
  ];
  // Two roles a line, so that the thirteen leave room for the saved games.
  const roles = ROLES.map(([, , label, raceLabel], i) => `${String.fromCharCode(97 + i)} - ${label} (${raceLabel})`);
  for (let i = 0; i < roles.length; i += 2) out.push(`    ${roles[i].padEnd(36)}${roles[i + 1] ?? ''}`);
  out.push('', `    * - ${STR.random}`, `    p - ${STR.pet}: ${STR.pets[PETS[state.pet]]}`);
  saves().forEach((name, i) => out.push(`    ${i + 1} - ${STR.cont}: ${name}`));
  out.push('', `  ${STR.pickHint}`);
  if (state.pickMessage) out.push('', `  ${state.pickMessage}`);
  if (pixel) out.push(`  ${STR.displayKeys}`);
  if (state.packLabel) out.push('', `  ${STR.pack}: ${state.packLabel}`);
  return out.map(pad);
}

// Color role per cell for the pixel renderer.
export function drawPixel(lines, mapShown) {
  const roles = new Uint8Array(COLS * ROWS);
  const cur = state.mode === 'prompt' ? state.cursor : null;
  lines.forEach((line, row) => {
    for (let col = 0; col < Math.min(COLS, line.length); col++) {
      let r = ROLE.text;
      if (headings.has(row) && col >= headings.get(row)) {
        r = ROLE.accent;
      } else if (state.mode === 'pick') {
        r = row === 1 ? ROLE.message : row === 2 ? ROLE.accent : ROLE.text;
      } else if (row === 0) {
        r = ROLE.message;
      } else if (row <= 21 && mapShown) {
        r = cellRole(state.screen[row - 1][col]);
      } else if (row === 22 && state.packLabel && line.indexOf(`[${state.packLabel}]`) >= 0 && col >= line.indexOf(`[${state.packLabel}]`)) {
        r = ROLE.accent;
      }
      roles[row * COLS + col] = r;
    }
  });
  if (cur && mapShown) {
    // The cursor shows as the hero's colour; an empty cell as an underscore.
    roles[(cur.y + 1) * COLS + cur.x] = ROLE.hero;
    if (lines[cur.y + 1][cur.x] === ' ') {
      const l = lines[cur.y + 1];
      lines[cur.y + 1] = l.slice(0, cur.x) + '_' + l.slice(cur.x + 1);
    }
  }
  pixel.draw(lines.join('\n'), roles);
}

export function fit() {
  if (pixel) return; // the canvas is sized by CSS
  // Scale the 80x24 grid to the room the touch bar leaves, keeping crisp text.
  term.style.transform = 'none';
  term.style.margin = '0';
  const r = term.getBoundingClientRect();
  const bar = document.getElementById('touch');
  const shown = document.body.classList.contains('touch') && bar && !bar.hidden && bar.offsetParent !== null;
  const beside = shown && getComputedStyle(document.body).flexDirection === 'row';
  const f = fitTerm({
    winW: window.innerWidth, winH: window.innerHeight, w: r.width, h: r.height,
    barW: beside ? bar.offsetWidth : 0, barH: shown && !beside ? bar.offsetHeight : 0,
  });
  term.style.margin = `${f.my}px ${f.mx}px`;
  term.style.transform = `scale(${f.scale})`;
}
window.addEventListener('resize', fit);
