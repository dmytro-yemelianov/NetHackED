// The site served with its own headers, and one headless Chrome tab over the DevTools
// protocol (the WebSocket of Node 22; no npm packages).
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.css': 'text/css', '.js': 'text/javascript',
  '.mjs': 'text/javascript', '.json': 'application/json', '.wasm': 'application/wasm',
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// DIR/_headers is Cloudflare's: its policy goes on every answer.
export function serve(dir) {
  const headers = path.join(dir, '_headers');
  const csp = fs.existsSync(headers)
    ? fs.readFileSync(headers, 'utf8').match(/Content-Security-Policy: (.*)/)?.[1] : undefined;
  const server = http.createServer((req, res) => {
    let file = path.join(dir, path.normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)));
    if (file.endsWith(path.sep)) file += 'index.html';
    if (!fs.existsSync(file) || !fs.statSync(file).isFile()) {
      res.writeHead(404).end();
      return;
    }
    res.writeHead(200, {
      'Content-Type': TYPES[path.extname(file)] ?? 'application/octet-stream',
      ...(csp ? { 'Content-Security-Policy': csp } : {}),
    });
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((r) => server.listen(0, '127.0.0.1', () => r({
    server, csp, base: `http://127.0.0.1:${server.address().port}`,
  })));
}

const freePort = () => new Promise((res, rej) => {
  const s = net.createServer().listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => res(p)); });
  s.on('error', rej);
});

async function connect(port) {
  for (let i = 0; i < 60; i++) {
    await sleep(250);
    const page = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json())
      .then((l) => l.find((t) => t.type === 'page')).catch(() => null);
    if (page) {
      const ws = new WebSocket(page.webSocketDebuggerUrl);
      await new Promise((r) => (ws.onopen = r));
      return ws;
    }
  }
  throw new Error('Chrome did not answer');
}

// -> {send, js, errors, until, close}
export async function open(exe) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'nethacked-handbook-'));
  const port = await freePort();
  const chrome = spawn(exe, ['--headless=new', `--user-data-dir=${dir}`, `--remote-debugging-port=${port}`,
    '--no-first-run', '--window-size=1200,800', '--disable-gpu', 'about:blank'], { stdio: 'ignore' });
  const close = async () => {
    chrome.kill();
    await sleep(500);
    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
  };
  const ws = await connect(port).catch(async (e) => { await close(); throw e; });
  let id = 0;
  const wait = new Map();
  const errors = [];
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.id) { wait.get(d.id)?.(d); wait.delete(d.id); }
    if (d.method === 'Runtime.exceptionThrown') errors.push(d.params.exceptionDetails.exception?.description || d.params.exceptionDetails.text);
    if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error') errors.push(d.params.args.map((x) => x.value ?? x.description).join(' '));
    if (d.method === 'Log.entryAdded' && d.params.entry.level === 'error') errors.push(`${d.params.entry.text} ${d.params.entry.url || ''}`);
  };
  const send = (method, params = {}) => new Promise((r) => { wait.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  const js = async (expression) => {
    const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails.exception?.description));
    return r.result.result.value;
  };
  // Waits for `expression` to be truthy.
  const until = async (expression, what = expression) => {
    for (let i = 0; i < 160; i++) {
      if (await js(expression).catch(() => false)) return;
      await sleep(250);
    }
    throw new Error(`timed out: ${what}`);
  };
  await send('Runtime.enable');
  await send('Log.enable');
  await send('Page.enable');
  return { send, js, until, errors, close: async () => { ws.close(); await close(); } };
}
