// The small windows' sums, apart from the page: which part of the level the map over the
// first-person picture shows, and which corner of the terminal the small picture takes.
export const MAP_COLS = 80, MAP_ROWS = 21;
const NEAR = { cols: 25, rows: 9 };

// The part of the level to show: near the hero, or all of it.
export function mapPart(hero, whole) {
  if (whole || !hero) return { x: 0, y: 0, cols: MAP_COLS, rows: MAP_ROWS };
  const from = (at, n, max) => Math.max(0, Math.min(at - (n - 1) / 2, max - n));
  return { x: from(hero.x, NEAR.cols, MAP_COLS), y: from(hero.y, NEAR.rows, MAP_ROWS), ...NEAR };
}

export function heroAt(screen) {
  for (let y = 0; y < screen.length; y++) {
    const x = screen[y].findIndex((c) => c[1] === 'Hero');
    if (x >= 0) return { x, y };
  }
  return null;
}

const CORNERS = ['right top', 'right bottom', 'left top', 'left bottom'];

// The corner where a window of `cols` by `rows` squares hides least of the level, and never the
// hero. The window stays in `last` until another corner is clearly better.
export function corner(screen, cols, rows, last) {
  const hero = heroAt(screen);
  const cost = (name) => {
    const x0 = name.startsWith('right') ? MAP_COLS - cols : 0;
    const y0 = name.endsWith('bottom') ? MAP_ROWS - rows : 0;
    let n = name === last ? -12 : 0;
    for (let y = y0; y < y0 + rows; y++) {
      for (let x = x0; x < x0 + cols; x++) if (screen[y]?.[x] && screen[y][x][0] !== ' ') n++;
    }
    const near = hero && hero.x >= x0 - 3 && hero.x < x0 + cols + 3 && hero.y >= y0 - 2 && hero.y < y0 + rows + 2;
    return near ? n + 10000 : n;
  };
  return CORNERS.reduce((best, name) => (cost(name) < cost(best) ? name : best));
}

// The command key of a step from one square to the next one; null for no step or a jump.
export function stepKey(from, to) {
  if (!from || !to) return null;
  const dx = to.x - from.x, dy = to.y - from.y;
  if (Math.max(Math.abs(dx), Math.abs(dy)) !== 1) return null;
  return ['yku', 'h l', 'bjn'][dy + 1][dx + 1];
}
