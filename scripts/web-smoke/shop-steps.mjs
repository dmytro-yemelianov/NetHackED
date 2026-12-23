// M5c W1: a shop, a temple and a vault at a phone's width, by finger: every
// answer is a touch on a button of the bar or on the screen. The rooms are
// staged in dev mode (?dev=1); only a search and a wait come from a keyboard.
export async function shopScenes({ key, js, must, t, sleep, send }) {
  const check = (what, ok, seen = '') => { console.log(ok ? 'ok  ' : 'FAIL', what, ok ? '' : seen); if (!ok) process.exitCode = 1; };
  const touch = async (at) => {
    for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x: at.x, y: at.y, button: 'left', clickCount: 1 });
    await sleep(150);
  };
  // the middle of a shown control, or null
  const spot = (sel) => js(`(() => { const r = document.querySelector(${JSON.stringify(sel)})?.getBoundingClientRect(); return r && r.width ? { x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width, h: r.height } : null; })()`);
  const tap = async (sel) => {
    const at = await spot(sel);
    check(`a finger can touch ${sel}`, Boolean(at) && at.h >= 40 && at.w >= 24, JSON.stringify(at));
    if (at) await touch(at);
  };
  // a touch on the screen's cell (column, line), 80 by 24
  const tapCell = async (col, line) => {
    const r = await js(`(() => { const r = document.getElementById('term').getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; })()`);
    await touch({ x: r.x + ((col + 0.5) * r.w) / 80, y: r.y + ((line + 0.5) * r.h) / 24 });
  };
  const stage = async (spec) => {
    const out = await js(`(async () => { const { state } = await import('./state.js'); const out = state.session.step('stage', ${JSON.stringify(JSON.stringify(spec))});
      state.message = ''; window.dispatchEvent(new CustomEvent('nh-redraw')); return out; })()`);
    check(`staged ${JSON.stringify(spec).slice(0, 60)}`, !JSON.parse(out).error, out.slice(0, 200));
  };
  const hero = () => js(`(async () => { const { state } = await import('./state.js'); const o = JSON.parse(state.session.get_observation_json()); return { ...o.player_coord, gold: o.player_gold }; })()`);
  // lines behind --More-- (its label follows the language)
  const more = () => js(`(async () => { const { state } = await import('./state.js'); return state.messages.length; })()`);
  const readAll = async () => { for (let i = 0; i < 10 && await more(); i++) await tap('#touch [data-key=" "]'); };

  // a game of its own: the one before has ended
  await send('Page.reload');
  for (let i = 0; i < 40 && !/Valkyrie/.test(await t().catch(() => '')); i++) await sleep(250);
  await key('a');
  await must('a new game', /Dlvl:1/);
  await send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  await send('Emulation.setTouchEmulationEnabled', { enabled: true });
  const gold = [{ name: 'gold piece', qty: 2000 }];
  await stage({ room: { shop: { type: 'general store', unpaid: 'food ration' } }, items: gold });
  await tap('#touch [data-cmd="pay"]');
  await must('the bill asks which items', /Pay for which items\?/);
  const row = await js(`document.getElementById('term').textContent.split('\\n').findIndex((l) => /a - \\d+ Zm/.test(l))`);
  const col = await js(`document.getElementById('term').textContent.split('\\n')[${row}].indexOf('a - ')`);
  await tapCell(col + 2, row);
  await must('the touched row is ticked', /a \* \d+ Zm/);
  await tap('#touch [data-key="Enter"]');
  await must('bought', /You bought|Thank you for shopping/);
  await readAll();
  check('the ration is paid for', (await hero()).gold < 2000);

  await tap('#touch [data-cmd="drop"]');
  await must('drop asks', /What do you want to drop\?/);
  await tap('#touch [data-key="a"]');
  await readAll(); // what the drop said comes before the question
  await must('the keeper offers', /Sell it\?/);
  await tap('#touch [data-key="y"]');
  await must('sold', /You sold/);
  await readAll();

  const from = await hero();
  // a square next to her (the map's first line is the screen's second), but no `]`: that is a mimic
  const map = (await t()).split('\n');
  const [dx, dy] = [[0, 1], [0, -1], [1, 0], [-1, 0]].find(([x, y]) => !/[\]@|+-]/.test(map[from.y + y + 1]?.[from.x + x] ?? '|'));
  await tapCell(from.x + dx, from.y + dy + 1);
  const to = await hero();
  check('a touch on the map travels there', to.x === from.x + dx && to.y === from.y + dy, JSON.stringify([from, to]));
  await tap('#touch [data-cmd="travel"]');
  await must('travel asks where', /Where do you want to travel to\?/);
  await tapCell(from.x, from.y + 1);
  const back = await hero();
  check('the touch names the goal', back.x === from.x && back.y === from.y, JSON.stringify([from, back]));
  await readAll();

  // the priest's offer and the guard's name, typed in the field, in both languages
  const question = () => js(`(async () => { const { state } = await import('./state.js'); return JSON.parse(state.session.pendingQuestionJson()); })()`);
  const priest = () => js(`(async () => { const { state } = await import('./state.js'); const rows = JSON.parse(state.session.screen_json());
    const o = JSON.parse(state.session.get_observation_json()).player_coord;
    for (let y = 0; y < rows.length; y++) for (let x = 0; x < rows[y].length; x++) if (rows[y][x][0] === '@' && (x !== o.x || y !== o.y)) return { x, y }; })()`);
  const line = async (text) => {
    await readAll(); // what was said before the question
    if (text) {
      await tap('#touch-line');
      await send('Input.insertText', { text });
      await sleep(150);
    }
    await tap('#touch [data-key="Enter"]');
  };
  const offer = async () => {
    await stage({ room: { temple: {} }, items: gold });
    // walk to the square under the priest, who may move, and chat northwards
    for (let i = 0; i < 20 && !(await question()); i++) {
      const at = await priest();
      await tapCell(at.x, at.y + 2); // the map's first line is the screen's second
      await readAll();
      // the bar has "chat" only while a peaceful one is next to the hero, and the priest moves
      if (!(await spot('#touch [data-cmd="chat"]'))) continue;
      await tap('#touch [data-cmd="chat"]');
      await tap('#touch [data-key="k"]');
      await readAll();
    }
    const q = await question();
    check('the priest asks the offer', q?.kind === 'Text', JSON.stringify(q));
    return Math.max(...(q?.text.match(/\d+/g) ?? ['0']).map(Number));
  };
  const answerBoth = async (lang) => {
    const high = await offer();
    const before = (await hero()).gold;
    await line(String(high));
    check(`${lang}: the donation is taken`, high > 0 && (await question()) === null && (await hero()).gold === before - high);
    await readAll();
    await offer();
    const kept = (await hero()).gold;
    await readAll();
    await tap('#touch [data-key="Escape"]');
    check(`${lang}: Escape gives nothing`, (await question()) === null && (await hero()).gold === kept);
    await readAll();
    await stage({ room: { vault: {} } });
    await key('s');
    const q = await question();
    check(`${lang}: the guard asks a name`, q?.kind === 'Text', JSON.stringify(q));
    await line('');
    check(`${lang}: an empty name is asked again`, JSON.stringify(await question()) === JSON.stringify(q));
    await line('Croesus');
    check(`${lang}: Croesus is let be`, (await question()) === null);
    await readAll();
  };
  await answerBoth('en');

  // the line of a question, typed in the field
  await stage({ question: { kind: 'wish', prompt: 'What do you want to name?' } });
  await key('s');
  await tap('#touch-line');
  await send('Input.insertText', { text: 'dagger' });
  await sleep(150);
  await must('the line is on the top line', /dagger/);
  await tap('#touch [data-key="Enter"]');
  check('the question is answered', await js(`(async () => { const { state } = await import('./state.js'); return state.session.pendingQuestionJson() === 'null'; })()`));
  await readAll();
  const url = await js('location.href');
  await send('Page.navigate', { url: `${url}&lang=uk` });
  await sleep(1000);
  for (let i = 0; i < 40 && !(await js(`document.getElementById('term')?.textContent.length > 0`).catch(() => false)); i++) await sleep(250);
  await key('a');
  await sleep(500);
  await answerBoth('uk');

  await send('Emulation.clearDeviceMetricsOverride');
  await send('Emulation.setTouchEmulationEnabled', { enabled: false });
}
