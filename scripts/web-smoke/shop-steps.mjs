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
  const readAll = async () => { for (let i = 0; i < 10 && /--More--/.test(await t()); i++) await tap('#touch [data-key=" "]'); };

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
  const row = await js(`document.getElementById('term').textContent.split('\\n').findIndex((l) => /a - 60 Zm/.test(l))`);
  const col = await js(`document.getElementById('term').textContent.split('\\n')[${row}].indexOf('a - ')`);
  await tapCell(col + 2, row);
  await must('the touched row is ticked', /a \* 60 Zm/);
  await tap('#touch [data-key="Enter"]');
  await must('bought', /You bought|Thank you for shopping/);
  await readAll();
  check('the ration is paid for', (await hero()).gold < 2000);

  await tap('#touch [data-cmd="drop"]');
  await must('drop asks', /What do you want to drop\?/);
  await tap('#touch [data-key="a"]');
  await must('the keeper offers', /Sell it\?/);
  await tap('#touch [data-key="y"]');
  await must('sold', /You sold/);
  await readAll();

  const from = await hero();
  await tapCell(from.x, from.y + 2); // one square south: the map's first line is the screen's second
  const to = await hero();
  check('a touch on the map travels there', to.x === from.x && to.y === from.y + 1, JSON.stringify([from, to]));
  await tap('#touch [data-cmd="travel"]');
  await must('travel asks where', /Where do you want to travel to\?/);
  await tapCell(from.x, from.y + 1);
  const back = await hero();
  check('the touch names the goal', back.x === from.x && back.y === from.y, JSON.stringify([from, back]));
  await readAll();

  await stage({ room: { temple: {} }, items: gold });
  await tapCell(13, 8); // towards the priest
  await readAll();
  await tap('#touch [data-cmd="chat"]');
  await must('chat asks the direction', /Talk to whom\?/);
  await tap('#touch [data-key="u"]');
  await readAll();

  await stage({ room: { vault: {} } });
  await key('s');
  await must('the guard speaks', /guards? (enters|appears)|Please follow me|I don't know you/);
  await readAll();

  // the line of a question, typed in the field (the guard's own name question is not asked yet)
  await stage({ question: { kind: 'wish', prompt: 'What do you want to name?' } });
  await key('s');
  await tap('#touch-line');
  await send('Input.insertText', { text: 'dagger' });
  await sleep(150);
  await must('the line is on the top line', /dagger/);
  await tap('#touch [data-key="Enter"]');
  check('the question is answered', await js(`(async () => { const { state } = await import('./state.js'); return state.session.pendingQuestionJson() === 'null'; })()`));
  await readAll();
  await send('Emulation.clearDeviceMetricsOverride');
  await send('Emulation.setTouchEmulationEnabled', { enabled: false });
}
