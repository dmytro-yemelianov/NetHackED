import { term, pixel, LANG, UI } from './env.js';
import { state } from './state.js';
import { COLS, ROWS, STR, ROLES, ROLE, CLASS_ROLE } from './strings.js';
import { esc, pad } from './util.js';

export function glyphClass(ch) {
  if (ch === '@') return 'c-hero';
  if (/[a-zA-Z]/.test(ch)) return 'c-mon';
  if (ch === '$') return 'c-gold';
  if (ch === '<' || ch === '>') return 'c-stair';
  if (ch === '+') return 'c-door';
  if (ch === '|' || ch === '-') return 'c-wall';
  if (ch === '}' || ch === '~') return 'c-water';
  if (')[!?/="*%(`0_'.includes(ch)) return 'c-item';
  return '';
}

export function colorLine(line) {
  let out = '';
  let run = '';
  let runCls = '';
  const flush = () => {
    if (!run) return;
    out += runCls ? `<span class="${runCls}">${esc(run)}</span>` : esc(run);
    run = '';
  };
  for (const ch of line) {
    const cls = glyphClass(ch);
    if (cls !== runCls) {
      flush();
      runCls = cls;
    }
    run += ch;
  }
  flush();
  return out;
}

export function statusLines() {
  const name = state.session.get_player_name();
  const align = LANG === 'uk' ? state.session.get_localized_alignment() : state.session.get_player_alignment();
  // Show hunger only when it is not the normal state (canonical English name).
  const hungerState = state.session.get_hunger_state();
  const hunger = hungerState === 'Normal' ? '' : ' ' + (LANG === 'uk' ? state.session.get_localized_hunger_state() : hungerState);
  const l1 = `${STR.title(name, state.roleLabel)}  ${align}${state.packLabel ? `  [${state.packLabel}]` : ''}`;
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
    const msg = state.messages.length ? `${state.messages[0]}${state.messages.length > 1 ? STR.more : ''}` : state.message;
    lines.push(pad(msg));
    const map = state.session.render_ascii().split('\n');
    for (let y = 0; y < 21; y++) lines.push(pad(map[y] ?? ''));
    lines.push(...statusLines().map(pad));
    if (state.overlay) {
      // Right-aligned overlay window, like NetHack's menus.
      const width = Math.min(COLS, Math.max(...state.overlay.map((l) => l.length)) + 2);
      const left = COLS - width;
      state.overlay.slice(0, 22).forEach((l, i) => {
        const row = i + 1;
        lines[row] = lines[row].slice(0, left) + pad(' ' + l).slice(0, width);
      });
    }
  }
  while (lines.length < ROWS) lines.push(pad(''));
  if (pixel) drawPixel(lines.slice(0, ROWS));
  term.innerHTML = lines
    .slice(0, ROWS)
    .map((l, i) => (state.mode !== 'pick' && i >= 1 && i <= 21 && !state.overlay ? colorLine(l) : esc(l)))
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
  out.push('', `    * - ${STR.random}`, '', `  ${STR.pickHint}`);
  if (pixel) out.push(`  ${STR.displayKeys}`);
  if (state.packLabel) out.push('', `  ${STR.pack}: ${state.packLabel}`);
  return out.map(pad);
}

// Color role per cell for the pixel renderer.
export function drawPixel(lines) {
  const roles = new Uint8Array(COLS * ROWS);
  lines.forEach((line, row) => {
    for (let col = 0; col < Math.min(COLS, line.length); col++) {
      let r = ROLE.text;
      if (state.mode === 'pick') {
        r = row === 1 ? ROLE.message : row === 2 ? ROLE.accent : ROLE.text;
      } else if (row === 0) {
        r = ROLE.message;
      } else if (row <= 21 && !state.overlay) {
        r = CLASS_ROLE[glyphClass(line[col])] ?? ROLE.text;
      } else if (row === 22 && state.packLabel && line.indexOf(`[${state.packLabel}]`) >= 0 && col >= line.indexOf(`[${state.packLabel}]`)) {
        r = ROLE.accent;
      }
      roles[row * COLS + col] = r;
    }
  });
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
