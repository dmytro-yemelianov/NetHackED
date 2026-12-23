// Shared page environment: wasm module, DOM handles, language, UI strings.
// Other modules import from here so the top-level await runs once, first.

const BASE = document.querySelector('meta[name="nethacked-base"]')?.content ?? '../';
// Build id from the deploy: versioned URLs so a browser never pairs a cached
// old wasm module with new page code.
const BUILD = document.querySelector('meta[name="nethacked-build"]')?.content ?? 'dev';
const wasm = await import(`${BASE}pkg/nethacked_wasm.js?v=${BUILD}`);
await wasm.default({ module_or_path: `${BASE}pkg/nethacked_wasm_bg.wasm?v=${BUILD}` });
export { wasm, BASE, BUILD };

export const term = document.getElementById('term');
export const canvas = document.getElementById('screen');

// Pixel renderer (pixel-ssh: bitmap fonts, palettes, CRT effects over WebGL2).
// Without WebGL2 the page keeps the plain text terminal.
export let pixel = null;
try {
  pixel = new wasm.PixelScreen(canvas);
  const saved = JSON.parse(localStorage.getItem('nethacked.pixel') || 'null');
  if (Array.isArray(saved) && saved.length === 3) pixel.restore(...saved);
  document.body.classList.add('pixel');
} catch (e) {
  console.warn('Pixel renderer unavailable, using text terminal:', e?.message || e);
  pixel = null;
}
// A mouse and a keyboard: the page has no touch bar (the same query is in index.html).
export const MOUSE = window.matchMedia?.('(hover: hover) and (pointer: fine) and (min-width: 701px)') ?? { matches: true };
export const params = new URLSearchParams(location.search);
export const LANG = params.get('lang') === 'uk' ? 'uk' : 'en';
document.documentElement.lang = LANG;
// Role, race and status-label names come from the engine's i18n tables.
export const UI = JSON.parse(wasm.uiStringsJson(LANG));
