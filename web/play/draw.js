import { term, pixel, LANG, UI } from './env.js';
import { state, loadScreen } from './state.js';
import { COLS, ROWS, STR, ROLES, ROLE } from './strings.js';
import { esc, pad } from './util.js';
import { menuLines } from './prompt.js';
import { saves } from './saves.js';

// C colour index (include/color.h CLR_*) to the CSS class .k<n>; remembered
// cells are dimmed, the hero is bold, the getpos cursor is reversed.
function cellClass(cell, x, y) {
  const cur = state.cursor;
  if (state.mode === 'prompt' && cur && cur.x === x && cur.y === y) return 'c-cur';
  if (cell[1] === 'Remembered') return 'c-dim';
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
  if (kind === 'Monster') return ROLE.monster;
  if (kind === 'Remembered') return ROLE.dim;
  if (kind === 'Object') return ch === '$' ? ROLE.gold : ROLE.item;
  if (kind === 'Trap') return ROLE.accent;
  if (kind !== 'Terrain') return ROLE.text;
  if (ch === '<' || ch === '>') return ROLE.stairs;
  if (ch === '+' || ((ch === '|' || ch === '-') && color === 3)) return ROLE.door;
  if (ch === '|' || ch === '-') return ROLE.wall;
  if (ch === '}' || ch === '~') return ROLE.water;
  return ROLE.text;
}

export function statusLines() {
  const name = state.session.get_player_name();
  const align = LANG === 'uk' ? state.session.get_localized_alignment() : state.session.get_player_alignment();
  // Show hunger only when it is not the normal state (canonical English name).
  const hungerState = state.session.get_hunger_state();
  const hunger = hungerState === 'Normal' ? '' : ' ' + (LANG === 'uk' ? state.session.get_localized_hunger_state() : hungerState);
  const l1 = `${state.roleLabel ? STR.title(name, state.roleLabel) : name}  ${align}${state.packLabel ? `  [${state.packLabel}]` : ''}`;
  const hp = `${state.session.get_player_hp()}(${state.session.get_player_max_hp()})`;
  const pw = `${state.session.get_player_pw()}(${state.session.get_player_max_pw()})`;
  const l2 =
    LANG === 'uk'
      ? `${UI.status.dlvl}:${state.session.get_depth()} ${UI.status.gold}:${state.session.get_player_gold()} ${UI.status.hp}:${hp} ${UI.status.pw}:${pw} ${UI.status.ac}:${state.session.get_player_ac()} ${UI.status.turn}:${state.session.get_turn()}${hunger}`
      : `Dlvl:${state.session.get_depth()} $:${state.session.get_player_gold()} HP:${hp} Pw:${pw} AC:${state.session.get_player_ac()} T:${state.session.get_turn()}${hunger}`;
  return [l1, l2];
}

export function draw() {
  const lines = [];
  if (state.mode === 'pick') {
    lines.push(...pickScreen());
  } else {
    const msg = state.messages.length ? state.messages[0] : state.message;
    lines.push(pad(msg));
    loadScreen();
    for (const row of state.screen) lines.push(pad(row.map((c) => c[0]).join('')));
    lines.push(...statusLines().map(pad));
    const win = state.overlay || menuLines();
    if (win) {
      // Right-aligned overlay window, like NetHack's menus.
      const width = Math.min(COLS, Math.max(...win.map((l) => l.length)) + 2);
      const left = COLS - width;
      win.slice(0, 22).forEach((l, i) => {
        const row = i + 1;
        lines[row] = lines[row].slice(0, left) + pad(' ' + l).slice(0, width);
      });
    }
  }
  while (lines.length < ROWS) lines.push(pad(''));
  const mapShown = state.mode !== 'pick' && !state.overlay && !menuLines();
  if (pixel) drawPixel(lines.slice(0, ROWS), mapShown);
  term.innerHTML = lines
    .slice(0, ROWS)
    .map((l, i) => (mapShown && i >= 1 && i <= 21 ? cellLine(state.screen[i - 1], i - 1) : esc(l)))
    .join('\n');
  fit();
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
  ROLES.forEach(([, , label, raceLabel], i) => out.push(`    ${String.fromCharCode(97 + i)} - ${label} (${raceLabel})`));
  out.push('', `    * - ${STR.random}`);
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
      if (state.mode === 'pick') {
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
  // Scale the 80x24 grid to the window while keeping crisp monospace text.
  term.style.transform = 'none';
  const r = term.getBoundingClientRect();
  const s = Math.min(window.innerWidth / r.width, window.innerHeight / r.height) * 0.96;
  term.style.transform = `scale(${s})`;
}
window.addEventListener('resize', fit);
