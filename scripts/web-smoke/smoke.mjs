// node smoke.mjs <url> [screenshot.png] : a headless run of the built page (see scripts/web-smoke.sh).
// Chrome comes from $CHROME or the usual places; it runs with --headless=new and its own profile folder.
// No npm packages: Chrome's DevTools protocol over the WebSocket of Node 22.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';

const [url, shot] = process.argv.slice(2);
if (!url) { console.error('usage: node smoke.mjs <url> [screenshot.png]'); process.exit(2); }
const candidates = [process.env.CHROME, '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/Applications/Chromium.app/Contents/MacOS/Chromium', '/usr/bin/google-chrome', '/usr/bin/google-chrome-stable',
  '/usr/bin/chromium', '/usr/bin/chromium-browser'].filter(Boolean);
const exe = candidates.find((p) => fs.existsSync(p));
if (!exe) { console.error('web-smoke: no Chrome found (set CHROME=<path to the binary>)'); process.exit(3); }
const freePort = () => new Promise((res, rej) => {
  const s = net.createServer().listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => res(p)); });
  s.on('error', rej);
});
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'nethacked-smoke-'));
const port = await freePort();
const gl = process.env.GL === '1';
const chrome = spawn(exe,
  ['--headless=new', '--mute-audio', `--user-data-dir=${dir}`, `--remote-debugging-port=${port}`, '--no-first-run', '--window-size=1280,800',
    ...(gl ? ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : ['--disable-gpu', '--disable-3d-apis']), 'about:blank'], { stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let code = 0;
try {
  let page;
  for (let i = 0; i < 60 && !page; i++) {
    await sleep(250);
    page = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json()).then((l) => l.find((t) => t.type === 'page')).catch(() => null);
  }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => (ws.onopen = r));
  let id = 0; const wait = new Map(); const errors = [];
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.id) { wait.get(d.id)?.(d); wait.delete(d.id); }
    if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description || d.params.exceptionDetails.text);
    // a panic of the engine reaches the page as console.error
    if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error') { const text = d.params.args.map((x) => x.value ?? x.description).join(' '); errors.push(text); console.log('FAIL', 'console.error:', text); }
    if (d.method === 'Log.entryAdded' && d.params.entry.level === 'error') errors.push(`${d.params.entry.text} ${d.params.entry.url || ''}`);
  };
  const send = (method, params = {}) => new Promise((r, no) => {
    const n = ++id, late = setTimeout(() => { wait.delete(n); no(new Error(`no answer to ${method} in 30 s`)); }, 30000);
    wait.set(n, (d) => { clearTimeout(late); r(d); }); ws.send(JSON.stringify({ id, method, params })); });
  const js = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails.exception?.description));
    return r.result.result.value;
  };
  await send('Runtime.enable'); await send('Log.enable'); await send('Page.enable');
  // the game asks the clock for the moon, Friday the 13th and the night: the walk runs at noon of a plain day,
  // else a full moon adds a line with --More-- that takes the first key
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `{ const Real = Date, shift = new Real(2026, 11, 17, 12).getTime() - Real.now();
    window.Date = class extends Real { constructor(...a) { a.length ? super(...a) : super(Real.now() + shift); } static now() { return Real.now() + shift; } }; }` });
  await send('Page.navigate', { url });
  for (let i = 0; i < 80; i++) { await sleep(250); if (await js(`document.getElementById('term')?.textContent.length > 50`).catch(() => false)) break; }
  const key = async (k) => {
    const text = k.length === 1 ? k : k === 'Enter' ? '\r' : undefined;
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, text, code: k.length > 1 ? k : undefined, windowsVirtualKeyCode: { Enter: 13, Escape: 27 }[k] });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: k });
    await sleep(120);
  };
  const screen = async (what) => {
    const t = await js(`document.getElementById('term').textContent`);
    const lines = t.includes('\n') ? t.split('\n') : t.match(/.{1,80}/gs) || [];
    console.log(`--- ${what}`); console.log(lines.map((l) => l.trimEnd()).filter(Boolean).join('\n'));
    return t;
  };
  const type = async (s) => { for (const c of s) await key(c); };
  console.log('build', await js(`document.querySelector('meta[name="nethacked-build"]')?.content`), 'webgl', await js(`!!document.createElement('canvas').getContext('webgl2')`));
  const { steps } = await import('./steps.mjs');
  await steps({ key, type, screen, js, sleep, send });
  if (shot) { const r = await send('Page.captureScreenshot', { format: 'png' }); fs.writeFileSync(shot, Buffer.from(r.result.data, 'base64')); }
  console.log('page errors:', errors.length, errors.join(' | '));
  if (errors.length) code = 1;
  ws.close();
} catch (e) { console.error(e); code = 1; } finally {
  chrome.kill(); await sleep(500); fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
}
process.exit(process.exitCode || code);
