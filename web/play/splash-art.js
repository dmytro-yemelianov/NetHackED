// The title picture, as BBS artists drew them: 80 by 24 cells of CP437 in the 16 ANSI colours, a
// half block for two square pixels. A pure function of the time in seconds: no page, no engine.

export const COLS = 80, ROWS = 24;
const H = ROWS * 2; // pixels

const LETTERS = {
  N: ['##...##', '###..##', '####.##', '#######', '##.####', '##..###', '##...##', '##...##', '##...##'],
  E: ['#######', '#######', '##.....', '#####..', '#####..', '##.....', '##.....', '#######', '#######'],
  T: ['#######', '#######', '..###..', '..###..', '..###..', '..###..', '..###..', '..###..', '..###..'],
  H: ['##...##', '##...##', '##...##', '#######', '#######', '##...##', '##...##', '##...##', '##...##'],
  A: ['..###..', '.#####.', '##...##', '##...##', '#######', '#######', '##...##', '##...##', '##...##'],
  C: ['.#####.', '#######', '##...##', '##.....', '##.....', '##.....', '##...##', '#######', '.#####.'],
  K: ['##...##', '##..##.', '##.##..', '####...', '####...', '##.##..', '##..##.', '##...##', '##...##'],
  D: ['#####..', '######.', '##..###', '##...##', '##...##', '##...##', '##..###', '######.', '#####..'],
};
const FIRE = [15, 15, 11, 11, 11, 9, 9, 1, 1]; // the letters' rows, white-hot to red

// The gate: its middle, the half of its width, the row its arch springs from, its foot.
const GATE = { x: 39.5, half: 10, spring: 27, foot: 42 };
const WALL = 16; // the wall's first row of pixels
const TORCHES = [17, 62];

function rnd(x, y, seed) {
  let h = (x * 374761393 + y * 668265263 + seed * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 2 ** 32;
}

// How far outside the gate's opening a pixel is; below 0 inside.
function outside(x, y) {
  const dx = Math.abs(x - GATE.x);
  return y >= GATE.spring ? dx - GATE.half : Math.hypot(dx, (GATE.spring - y) * 1.15) - GATE.half;
}

function stone(x, y, light) {
  const row = Math.floor(y / 4), at = (x + (row % 2) * 5) % 10;
  if (y % 4 === 3 || at === 9) return light > 0.75 ? 8 : 0;
  const grain = rnd(x, y, 3) * 0.3 + rnd(Math.floor((x + (row % 2) * 5) / 10), row, 5) * 0.2;
  const v = light + grain;
  if (v > 1.15) return 11;
  if (v > 0.85) return 3;
  if (v > 0.6) return 7;
  return v > 0.3 ? 8 : 0;
}

function gate(x, y) {
  const d = outside(x, y);
  if (d < 0) {
    // Steps go down into the dark, each narrower than the one before it.
    const step = GATE.foot - 1 - y;
    if (step < 0 || step > 8 || step % 2 || Math.abs(x - GATE.x) > GATE.half - step * 0.7) return 0;
    return step < 4 ? 7 : 8;
  }
  if (d >= 3) return null;
  const joint = y >= GATE.spring ? y % 4 === 1 : Math.floor(Math.atan2(GATE.spring - y, x - GATE.x) * 8) % 3 === 0;
  return joint ? 8 : d < 1 ? 15 : 7;
}

function flame(px, tx, t) {
  const frame = Math.floor(t * 9);
  for (let y = 0; y < 9; y++) {
    for (let x = -3; x <= 3; x++) {
      const lean = y < 4 ? Math.round((rnd(y >> 1, frame, tx) - 0.5) * 2) : 0;
      const wide = [0.4, 0.9, 1.2, 1.9, 2.4, 2.9, 2.6, 2.1, 1.2][y] - rnd(y, frame, tx + 1) * 0.7;
      const d = Math.abs(x - lean) / Math.max(wide, 0.1);
      if (d <= 1) px(tx + x, 21 + y, y > 4 && d < 0.45 ? 15 : d < 0.75 && y > 2 ? 11 : y < 2 ? 1 : 9);
    }
  }
  for (let x = -2; x <= 2; x++) px(tx + x, 30, 3);
  for (let y = 31; y < 36; y++) px(tx, y, y % 2 ? 3 : 8);
}

function pixels(t) {
  const grid = new Uint8Array(COLS * H);
  const px = (x, y, c) => { if (x >= 0 && x < COLS && y >= 0 && y < H) grid[y * COLS + x] = c; };
  const sway = 1 + 0.06 * Math.sin(t * 7) + 0.05 * Math.sin(t * 17);
  for (let y = WALL; y < GATE.foot; y++) {
    for (let x = 0; x < COLS; x++) {
      const far = Math.min(...TORCHES.map((tx) => Math.hypot(x - tx, (y - 25) * 1.1)));
      px(x, y, gate(x, y) ?? stone(x, y, Math.max(0, 1.02 * sway - far / 19)));
    }
  }
  for (const tx of TORCHES) flame(px, tx, t);
  // Someone waits below; now and then they blink.
  if (t % 5.3 > 0.25) for (const x of [36, 42]) { px(x, 29, 9); px(x + 1, 29, 11); px(x, 30, 1); px(x + 1, 30, 9); }
  [...'NETHACKED'].forEach((ch, i) => {
    const x0 = 4 + i * 8;
    for (const [dx, dy, lit] of [[1, 1, false], [0, 0, true]]) {
      LETTERS[ch].forEach((row, y) => [...row].forEach((c, x) => {
        if (c === '#') px(x0 + x + dx, 2 + y + dy, lit ? FIRE[y] : 8);
      }));
    }
  });
  return grid;
}

// The map's own signs lie on the floor before the gate.
const FLOOR = [[5, '$', 11], [11, ')', 6], [23, '!', 13], [29, '?', 15], [37, '@', 15], [41, 'd', 15], [51, '%', 10], [57, '"', 14], [68, '[', 6], [74, '*', 12]];

// The picture `t` seconds after the page began: `chars`, `fg` and `bg`, a value for each cell.
// `words` are `[row, text, colour]`, in the middle of their rows. The picture comes in line by
// line, as from a modem.
export const COME = 1.5;
export function picture(t, words) {
  const grid = pixels(t), n = COLS * ROWS;
  const chars = new Array(n).fill(' '), fg = new Uint8Array(n).fill(7), bg = new Uint8Array(n);
  const put = (x, y, ch, c) => { if (x >= 0 && x < COLS) { chars[y * COLS + x] = ch; fg[y * COLS + x] = c; bg[y * COLS + x] = 0; } };
  for (let i = 0; i < n; i++) {
    const y = Math.floor(i / COLS), x = i % COLS, a = grid[2 * y * COLS + x], b = grid[(2 * y + 1) * COLS + x];
    if (a === b) {
      chars[i] = a ? '█' : ' ';
      fg[i] = a;
    } else [chars[i], fg[i], bg[i]] = a ? ['▀', a, b] : ['▄', b, a];
  }
  for (let x = 0; x < COLS; x++) if (rnd(x, 1, 9) < 0.7) put(x, 21, '.', x > 12 && x < 67 ? 7 : 8);
  for (const [x, ch, c] of FLOOR) put(x, 21, ch, c);
  for (const [row, text, c] of words) [...text].forEach((ch, i) => put(Math.floor((COLS - text.length) / 2) + i, row, ch, c));
  const came = Math.floor(t / COME * n);
  for (let i = came; i < n; i++) [chars[i], bg[i]] = [i === came ? '█' : ' ', 0];
  if (came < n) fg[came] = 15;
  return { chars, fg, bg };
}
