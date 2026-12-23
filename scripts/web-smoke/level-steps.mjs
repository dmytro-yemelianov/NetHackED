// M6b B1: the overview and a level's name by the browser's own key events, and
// a level of another branch drawn by the page. The level is staged (?dev=1).

const CTRL = 2, ALT = 1, SHIFT = 8; // DevTools modifier bits

export async function levelScenes({ key, js, must, t, screen, send }) {
  const chord = async (k, code, modifiers) => {
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code, modifiers });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code, modifiers });
  };
  const clear = async () => {
    for (let i = 0; i < 8 && /--More--/.test(await t()); i++) await key(' ');
  };
  await clear();
  await chord('A', 'KeyA', ALT | SHIFT);
  await must('M-A asks the level\'s name', /What do you want to call this dungeon level\?/);
  for (const c of 'lair') await key(c);
  await key('Enter');
  await clear();
  await chord('o', 'KeyO', CTRL);
  await must('^O tells the levels and the name', /The Dungeons of Doom[\s\S]*"lair"/);
  await screen('the overview');
  for (let i = 0; i < 4 && /\(press any key\)/.test(await t()); i++) await key(' ');
  // a plane: its own name on the status line, its own tiles on the map
  const out = await js(`(async () => { const { state } = await import('./state.js'); return state.session.step('stage', JSON.stringify({ goto: 'air', items: [{ name: 'Amulet of Yendor' }] })); })()`);
  if (/"error"/.test(out)) { console.log('FAIL staged the Plane of Air', out); process.exitCode = 1; return; }
  await key('Escape'); // a redraw
  await clear();
  await must('the status line names the plane', /Air +\$:/);
  const sky = await js(`document.querySelectorAll('#term .k6').length > 0`);
  console.log(sky ? 'ok  ' : 'FAIL', 'the air is drawn in cyan');
  if (!sky) process.exitCode = 1;
  await screen('the Plane of Air');
}
