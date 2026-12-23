// The game's own map, small, over the first-person picture: a part of the pixel screen as it
// is, with its glyphs, palette and effects; without the pixel screen, the terminal's text.
import { canvas, pixel } from './env.js';
import { cellBox } from './cells.js';
import { mapPart, MAP_COLS, MAP_ROWS } from './mini.js';

const box = document.getElementById('fp-map');
const text = document.getElementById('fp-map-text');
const stage = document.getElementById('fp');
let whole = false, part = null, hero = null, eye = null;
try { whole = localStorage.getItem('nethacked.map') === '1'; } catch { /* storage unavailable */ }

const size = () => stage.classList.toggle('whole', whole);
size();

export function mapWhole() {
  whole = !whole;
  size();
  try { localStorage.setItem('nethacked.map', whole ? '1' : '0'); } catch { /* storage unavailable */ }
}

// Sets what the map shows round the hero's square.
export function mapDraw(at, rowHtml) {
  hero = at;
  part = mapPart(hero, whole);
  if (pixel) {
    // The browser empties a WebGL canvas after its frame: the copy is made in the next one.
    pixel.redraw();
  } else if (rowHtml) {
    text.innerHTML = Array.from({ length: part.rows }, (_, i) => rowHtml(part.y + i, part.x, part.x + part.cols)).join('\n');
    text.style.fontSize = `${(whole ? 0.5 : 0.24) * stage.clientWidth / part.cols / 0.6}px`;
    stage.classList.add('mapped');
  }
}

// The terminal's map as it last was: the small map moves over it with the eye, at the
// picture's own rate, whatever the terminal draws.
const level = document.createElement('canvas');

// Right after the pixel screen drew a frame: copies the level.
export function mapFrame() {
  if (!part || !document.body.classList.contains('fp')) return;
  const c = cellBox({ width: canvas.width, height: canvas.height });
  const W = Math.round(MAP_COLS * c.w), H = Math.round(MAP_ROWS * c.h);
  if (level.width !== W || level.height !== H) Object.assign(level, { width: W, height: H });
  // Row 0 of the screen is the message line.
  level.getContext('2d').drawImage(canvas, c.x, c.y + c.h, MAP_COLS * c.w, MAP_ROWS * c.h, 0, 0, W, H);
  stage.classList.add('mapped');
  paint();
}

// The square of the small map under a pointer event, `[x, y]`; null beside it.
export function mapSquare(e) {
  const map = e.target.closest?.('.fp-map');
  if (!map || !part) return null;
  const r = map.getBoundingClientRect();
  const x = Math.floor(((e.clientX - r.left) / r.width) * part.cols + part.x);
  return [x, Math.floor(((e.clientY - r.top) / r.height) * part.rows + part.y)];
}

// The first-person picture drew a frame, its eye at `[x, y, angle]`.
export function mapEye(now) {
  if (eye && now.every((v, i) => v === eye[i])) return;
  eye = now;
  if (pixel && part && stage.classList.contains('mapped')) paint();
}

function paint() {
  // The terminal is shown 4:3 whatever its pixels are: so are the map's squares.
  const look = cellBox({ width: 4, height: 3 }), ratio = look.w / look.h;
  const h = Math.min((whole ? 0.55 : 0.34) * stage.clientHeight / part.rows, 0.5 * stage.clientWidth / part.cols / ratio);
  const dpr = window.devicePixelRatio || 1, w = h * ratio;
  const W = Math.round(w * part.cols * dpr), H = Math.round(h * part.rows * dpr);
  if (box.width !== W || box.height !== H) {
    Object.assign(box, { width: W, height: H });
    Object.assign(box.style, { width: `${W / dpr}px`, height: `${H / dpr}px` });
  }
  const g = box.getContext('2d'), cw = level.width / MAP_COLS, ch = level.height / MAP_ROWS;
  // The eye is on its way to the hero's square: the map goes along with it.
  const at = eye && hero ? mapPart({ x: eye[0] - 0.5, y: eye[1] - 0.5 }, whole) : part;
  g.imageSmoothingQuality = 'high';
  g.drawImage(level, at.x * cw, at.y * ch, at.cols * cw, at.rows * ch, 0, 0, W, H);
  if (hero && eye) mark(g, W / part.cols, H / part.rows, hero.x - at.x, hero.y - at.y, eye[2]);
}

// A small arrowhead beside the hero, the way the view looks (east 0, clockwise).
function mark(g, w, h, hx, hy, angle) {
  const ux = Math.cos(angle), uy = Math.sin(angle), s = h * 0.17;
  const x = (hx + 0.5) * w + ux * w * 0.95, y = (hy + 0.5) * h + uy * h * 0.65;
  g.fillStyle = '#ffd75f';
  g.beginPath();
  g.moveTo(x + ux * s, y + uy * s);
  g.lineTo(x - ux * s * 0.6 - uy * s * 0.8, y - uy * s * 0.6 + ux * s * 0.8);
  g.lineTo(x - ux * s * 0.6 + uy * s * 0.8, y - uy * s * 0.6 - ux * s * 0.8);
  g.fill();
}
