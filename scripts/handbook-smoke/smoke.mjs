// node smoke.mjs <site dir> : the walk of the built handbook (see scripts/handbook-smoke.sh).
import { open, serve } from './browser.mjs';

const dir = process.argv[2];
if (!dir) { console.error('usage: node smoke.mjs <site dir>'); process.exit(2); }
const exe = process.env.CHROME;
if (!exe) { console.error('handbook-smoke: set CHROME=<path to the binary>'); process.exit(3); }

const $ = (s) => `document.querySelector(${JSON.stringify(s)})`;
const text = (s) => `(${$(s)}?.textContent ?? '')`;
const wasmLoaded = `performance.getEntriesByType('resource').some((r) => r.name.includes('/pkg/'))`;

let failed = 0;
function check(ok, what) {
  console.log(ok ? 'ok  ' : 'FAIL', what);
  if (!ok) failed += 1;
}

async function key(page, k) {
  const code = { Enter: 13, Tab: 9 }[k];
  await page.send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code: k, windowsVirtualKeyCode: code, text: k === 'Enter' ? '\r' : undefined });
  await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: k, windowsVirtualKeyCode: code });
}

async function type(page, selector, value) {
  await page.js(`(() => { const e = ${$(selector)}; e.focus(); e.value = ''; })()`);
  await page.send('Input.insertText', { text: value });
}

async function noSideScroll(page, where) {
  await page.send('Emulation.setDeviceMetricsOverride', { width: 360, height: 800, deviceScaleFactor: 1, mobile: true });
  const wide = await page.js('document.documentElement.scrollWidth');
  check(wide <= 360, `${where}: fits 360 px (${wide})`);
  await page.send('Emulation.clearDeviceMetricsOverride');
}

async function searchAndEntry(page) {
  await page.until(`!!${$('.results a')}`, 'the list');
  await type(page, '#q', 'long sword');
  await page.until(`${text('.results a .name')} === 'long sword'`, 'the search');
  await noSideScroll(page, 'search');
  await key(page, 'Enter');
  await key(page, 'Enter');
  await page.until(`${text('#view h2')}.includes('long sword')`, 'the entry');
  check(/depth \d+ — [\d.]+%\s±\s[\d.]+/.test(await page.js(text('#view'))), 'the entry says how often it turns up');
  await noSideScroll(page, 'entry');
  await page.js(`${$('#view a[href^="#/depth/"]')}.click()`);
  await page.until(`${text('#view h2')}.includes('Depth ')`, 'a depth');
  check(await page.js(`document.querySelectorAll('#view li a[href^="#/monster/"]').length > 0`), 'the depth lists monsters');
  await noSideScroll(page, 'depth');
}

// A stack of two at 40: D3's own example; the C-ration is among the answers.
async function price(page) {
  check(!(await page.js(wasmLoaded)), 'the wasm is not loaded before the calculator is opened');
  await page.js(`${$('#price-link')}.click()`);
  await page.until(`!!${$('#price-form button:enabled')}`, 'the calculator');
  check(await page.js(`${$('#p-charisma')}.min === '3' && ${$('#p-level')}.max === '30'`), 'the form has the engine’s limits');
  check(await page.js(`performance.getEntriesByType('resource').filter((r) => r.name.includes('/pkg/nethacked_wasm')).every((r) => /\\?v=(?!dev$)./.test(r.name))`), 'the wasm is loaded with the build’s id');
  check(await page.js(`${$('#p-per')}.hidden`), 'one thing has one price');
  await type(page, '#p-price', '40');
  await type(page, '#p-quantity', '2');
  check(!(await page.js(`${$('#p-per')}.hidden`)), 'a stack asks which price was told');
  await type(page, '#p-charisma', '11');
  await key(page, 'Enter');
  await page.until(`!!${$('.answers a[href="#/item/C_RATION"]')}`, 'the answers');
  check(await page.js(`location.hash.startsWith('#/price?price=40')`), 'the address keeps the question');
  await noSideScroll(page, 'price');
}

// A Wizard in plate mail; the page is opened by its address, as a shared link is, and the
// form is sent by the keyboard.
async function spell(page) {
  await page.js(`${$('#spell-link')}.focus()`);
  await key(page, 'Enter');
  await page.until(`!!${$('#spell-form button:enabled')}`, 'the spell calculator');
  await type(page, '#s-int', '18');
  await type(page, '#s-wis', '10');
  await page.js(`(() => { const s = ${$('#s-suit')}; s.value = 'PLATE_MAIL'; s.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await page.js(`${$('#s-int')}.focus()`);
  await key(page, 'Enter');
  await page.until(`!!${$('.spells a[href="#/item/SPE_FORCE_BOLT"]')}`, 'the spells');
  const row = `${$('.spells a[href="#/item/SPE_FORCE_BOLT"]')}.closest('tr').textContent`;
  check((await page.js(row)).endsWith('40%'), 'force bolt in plate mail fails 40% of the time');
  check(await page.js(`location.hash === '#/spell?int=18&wis=10&suit=PLATE_MAIL'`), 'the address keeps the hero');
  await noSideScroll(page, 'spell');
  await page.js('location.reload()');
  await page.until(`!!${$('.spells tbody tr')}`, 'the shared address answers');
  await page.js(`${$('#lang-uk')}.click()`);
  await page.until(`document.documentElement.lang === 'uk' && !!${$('.spells tbody tr')}`, 'the spells in Ukrainian');
  check((await page.js(text('#view h2'))).includes('закляття'), 'the spell calculator is in Ukrainian');
  await noSideScroll(page, 'spell, Ukrainian');
}

// A prayer: the defaults answer at once, and a shared address asks about an angry god.
async function pray(page) {
  await page.js(`${$('#pray-link')}.focus()`);
  await key(page, 'Enter');
  await page.until(`${text('#view')}.includes('Your god is pleased.')`, 'the prayer calculator');
  await type(page, '#r-anger', '3');
  await key(page, 'Enter');
  await page.until(`${text('#view')}.includes('What the anger does')`, 'an angry god');
  check((await page.js(text('#view .outcomes'))).includes('of 9'), 'the draws are counted');
  check(await page.js(`location.hash === '#/pray?anger=3'`), 'the address keeps the conditions');
  await noSideScroll(page, 'prayer');
  await page.js('location.reload()');
  await page.until(`${text('#view')}.includes('What the anger does')`, 'the shared address answers');
  await page.js(`${$('#lang-uk')}.click()`);
  await page.until(`document.documentElement.lang === 'uk' && !!${$('.outcomes li')}`, 'the prayer in Ukrainian');
  check((await page.js(text('#view h2'))).includes('молитва'), 'the prayer calculator is in Ukrainian');
  await noSideScroll(page, 'prayer, Ukrainian');
}

async function ukrainian(page) {
  await page.js(`${$('#lang-uk')}.click()`);
  await page.until(`document.documentElement.lang === 'uk' && !!${$('.answers a[href="#/item/C_RATION"]')}`, 'the same answers in Ukrainian');
  check((await page.js(text('#view h2'))).includes('Ціни'), 'the calculator is in Ukrainian');
  await noSideScroll(page, 'price, Ukrainian');
  await page.js(`${$('.answers a[href="#/item/C_RATION"]')}.click()`);
  await page.until(`!!${$('#view article h2')}`, 'an answer’s entry');
  check((await page.js(text('#view'))).includes('Як часто трапляється'), 'the entry has its rates in Ukrainian');
  await noSideScroll(page, 'entry, Ukrainian');
}

const site = await serve(dir);
check(!!site.csp, 'the site’s Content-Security-Policy is sent');
const link = await fetch(`${site.base}/index.html`).then((r) => r.text());
check(link.includes('href="../handbook/"'), 'the game page links to the handbook');
let page;
try {
  page = await open(exe);
  await page.send('Page.navigate', { url: `${site.base}/handbook/index.html` });
  await searchAndEntry(page);
  await price(page);
  await ukrainian(page);
  await page.send('Page.navigate', { url: `${site.base}/handbook/index.html` });
  await page.until(`!!${$('.results a')}`, 'the list again');
  await spell(page);
  await page.send('Page.navigate', { url: `${site.base}/handbook/index.html` });
  await page.until(`!!${$('.results a')}`, 'the list once more');
  await pray(page);
  check(page.errors.length === 0, `no console error ${page.errors.join(' | ')}`);
} catch (e) {
  console.error(e);
  failed += 1;
  if (page?.errors.length) console.error('page errors:', page.errors.join(' | '));
} finally {
  await page?.close();
  site.server.close();
}
console.log(failed ? `handbook-smoke: ${failed} step(s) failed` : 'handbook-smoke: all steps ok');
process.exit(failed ? 1 : 0);
