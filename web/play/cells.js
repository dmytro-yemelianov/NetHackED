// Where the 80 by 24 squares lie on the shown screen: the display systems have more rows or
// columns than the game, which stands in their middle.
import { pixel } from './env.js';
import { COLS, ROWS } from './strings.js';

// The first square and a square's size, in the units of `r` (a box `width` by `height`).
export function cellBox({ width, height }) {
  if (!pixel) return { x: 0, y: 0, w: width / COLS, h: height / ROWS };
  const [x, y, w, h, fw, fh] = pixel.cells();
  return { x: (x / fw) * width, y: (y / fh) * height, w: (w / fw) * width, h: (h / fh) * height };
}
