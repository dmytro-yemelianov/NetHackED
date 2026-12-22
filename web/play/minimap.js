// The game's own map, small, over the first-person picture: a part of the pixel screen as it
// is, with its glyphs, palette and effects; without the pixel screen, the terminal's text.
import { canvas, pixel } from './env.js';
import { cellBox } from './cells.js';
import { mapPart } from './mini.js';

const box = document.getElementById('fp-map');
const text = document.getElementById('fp-map-text');
const stage = document.getElementById('fp');
let whole = false, part = null, facing = null;
try { whole = localStorage.getItem('nethacked.map') === '1'; } catch { /* storage unavailable */ }

const size = () => stage.classList.toggle('whole', whole);
size();

export function mapWhole() {
  whole = !whole;
  size();
  try { localStorage.setItem('nethacked.map', whole ? '1' : '0'); } catch { /* storage unavailable */ }
}

// The unit way of a command key, x to the east and y to the south.
const WAY = { h: [-1, 0], y: [-1, -1], k: [0, -1], u: [1, -1], l: [1, 0], n: [1, 1], j: [0, 1], b: [-1, 1] };

// Sets what the map shows: the hero's square and the way of the view.
export function mapDraw(hero, key, rowHtml) {
  part = mapPart(hero, whole);
  facing = hero && { x: hero.x - part.x, y: hero.y - part.y, way: WAY[key] };
  if (pixel) {
    // The browser empties a WebGL canvas after its frame: the copy is made in the next one.
    pixel.redraw();
  } else if (rowHtml) {
    text.innerHTML = Array.from({ length: part.rows }, (_, i) => rowHtml(part.y + i, part.x, part.x + part.cols)).join('\n');
    text.style.fontSize = `${(whole ? 0.5 : 0.24) * stage.clientWidth / part.cols / 0.6}px`;
    stage.classList.add('mapped');
  }
}

// Right after the pixel screen drew a frame: copies the map's part.
export function mapFrame() {
  if (!part || !document.body.classList.contains('fp')) return;
  const c = cellBox({ width: canvas.width, height: canvas.height });
  // The terminal is shown 4:3 whatever its pixels are: so are the map's squares.
  const look = cellBox({ width: 4, height: 3 }), ratio = look.w / look.h;
  const h = Math.min((whole ? 0.55 : 0.34) * stage.clientHeight / part.rows, 0.5 * stage.clientWidth / part.cols / ratio);
  const dpr = window.devicePixelRatio || 1, w = h * ratio;
  const W = Math.round(w * part.cols * dpr), H = Math.round(h * part.rows * dpr);
  if (box.width !== W || box.height !== H) Object.assign(box, { width: W, height: H });
  Object.assign(box.style, { width: `${W / dpr}px`, height: `${H / dpr}px` });
  const g = box.getContext('2d');
  g.imageSmoothingQuality = 'high';
  // Row 0 of the screen is the message line.
  g.drawImage(canvas, c.x + part.x * c.w, c.y + (part.y + 1) * c.h, part.cols * c.w, part.rows * c.h, 0, 0, W, H);
  stage.classList.add('mapped');
  if (facing?.way) mark(g, W / part.cols, H / part.rows);
}

// A small arrowhead beside the hero, the way the view looks.
function mark(g, w, h) {
  const [dx, dy] = facing.way, n = Math.hypot(dx, dy), s = h * 0.17;
  const x = (facing.x + 0.5) * w + dx * w * 0.85, y = (facing.y + 0.5) * h + dy * h * 0.6;
  const [ux, uy] = [dx / n, dy / n];
  g.fillStyle = '#ffd75f';
  g.beginPath();
  g.moveTo(x + ux * s, y + uy * s);
  g.lineTo(x - ux * s * 0.6 - uy * s * 0.8, y - uy * s * 0.6 + ux * s * 0.8);
  g.lineTo(x - ux * s * 0.6 + uy * s * 0.8, y - uy * s * 0.6 - ux * s * 0.8);
  g.fill();
}
