import { levelScenes } from './level-steps.mjs';
import { shopScenes } from './shop-steps.mjs';

export async function steps({ key, type, screen, js, sleep, send }) {
  const t = () => js(`document.getElementById('term').textContent`);
  const must = async (what, re) => { const s = await t(); console.log(re.test(s) ? 'ok  ' : 'FAIL', what); if (!re.test(s)) { console.log(s.match(/.{1,80}/gs).map((l) => l.trimEnd()).filter(Boolean).join('\n')); process.exitCode = 1; } };
  // C's own questions (role.c genl_player_setup): not picked for her, a valkyrie, human, neutral
  await must('the first question', /Shall I pick character's race, role, gender and alignment for you\?[\s\S]*Pet: by the role/);
  await key('='); await must('pet row', /Pet: little dog/); await key('n'); await must('role menu', /Pick a role[\s\S]*v - a Valkyrie/);
  await key('v'); await must('race menu', /human[\s\S]*dwar/i); await key('h'); await must('alignment menu', /neutral/i); await key('n');
  await must('the hero is confirmed', /Is this ok\?[\s\S]*Valkyrie/); await key('y'); await must('start', /Dlvl:1/);
  // the pet is the one cell the page marks (C hilite_pet), a `d` next to the hero
  const pet = () => js(`(() => { const h = document.getElementById('term').innerHTML.replace(/<span class="c-pet">(.)<\\/span>/, '\\u0001$1').replace(/<[^>]*>/g, '').split('\\n').slice(1, 22);
    const at = (c) => { const y = h.findIndex((l) => l.includes(c)); return y < 0 ? null : [h[y].indexOf(c), y]; };
    const [p, m] = [at('\\u0001'), at('@')]; return p && m ? [h[p[1]][p[0] + 1], p[0] - m[0], p[1] - m[1]] : null; })()`);
  const [glyph, dx, dy] = (await pet()) || [];
  console.log(glyph === 'd' && Math.abs(dx) <= 1 && Math.abs(dy) <= 1 ? 'ok  ' : 'FAIL', 'the pet is marked next to the hero', glyph, dx, dy);
  if (glyph !== 'd') process.exitCode = 1;
  const dir = { '-1,0': 'h', '1,0': 'l', '0,-1': 'k', '0,1': 'j', '-1,-1': 'y', '1,-1': 'u', '-1,1': 'b', '1,1': 'n' }[`${dx},${dy}`];
  await key('C'); await must('C asks what to name', /What do you want to name\?[\s\S]*a monster/); await key('m');
  await must('C m moves the cursor', /Move cursor to the monster you want to name/); await key(dir); await key('.');
  await must('C m asks the name', /What do you want to call the little dog\?/); await type('Rex'); await key('Enter');
  await key(';'); await key(dir); await key('.'); await must('the pet has its name', /tame little dog called Rex/);
  await key('C'); await key('m'); await key('.'); await must('the hero cannot be renamed', /cannot be renamed/);
  // a closed door (a mimic posing as one: the page has no way to stage terrain) and a sleeping newt, staged
  // in dev mode (?dev=1) on the first free squares east and west of the hero
  const staged = await js(`(async () => { const { state } = await import('./state.js'); const tried = [];
    // only over floor the page shows: a door in the dark is not seen by a farlook
    const row = document.getElementById('term').textContent.split('\\n').find((l, y) => y > 0 && y < 22 && l.includes('@')); const x = row.indexOf('@');
    const seen = (d) => { for (let i = Math.sign(d); i !== d + Math.sign(d); i += Math.sign(d)) if (row[x + i] !== '.') return false; return true; };
    for (const [a, b] of [[-3, 1], [-2, 1], [3, -3], [2, -2], [4, -4], [3, -2], [2, -3], [5, -5], [3, 1], [4, 2], [5, 1], [-4, -2]]) {
      if (!seen(a) || !seen(b)) continue;
      const r = state.session.step('stage', JSON.stringify({ monsters: [{ name: 'giant mimic', dx: a, dy: 0, disguise: 'closed door' }, { name: 'newt', dx: b, dy: 0, sleeping: true, peaceful: true }] }));
      tried.push(r); if (!/error/.test(r)) return [a, b]; } return tried; })()`);
  console.log(Array.isArray(staged) && typeof staged[0] === 'number' ? 'ok  ' : 'FAIL', 'staged a door and a sleeper', JSON.stringify(staged));
  if (!(Array.isArray(staged) && typeof staged[0] === 'number')) { process.exitCode = 1; return; }
  const [door, sleeper] = staged;
  const farlook = async (n) => { await key(';'); for (let i = 0; i < Math.abs(n); i++) await key(n > 0 ? 'l' : 'h'); await key('.'); };
  await farlook(door); await must('the door is closed', /closed door/);
  await farlook(sleeper); await must('the newt sleeps', /peaceful newt/);
  await screen('the door and the sleeper');
  await key('i'); await must('inventory', /Weapons[\s\S]*a \+1 spear/); await key('Escape');
  await key('d'); await must('drop asks', /What do you want to drop\?/); await key('a'); await must('dropped', /You drop/);
  await key(','); await must('picked up', /a - a \+1 spear/);
  for (let i = 0; i < 5 && /--More--/.test(await t()); i++) await key('Escape');
  await key('\\'); await must('discoveries', /Discoveries, by order/); await key('Escape'); await must('Escape closes the list', /^(?![\s\S]*Discoveries)[\s\S]*Dlvl:1/);
  await key('#'); await type('name'); await key('Enter'); await must('#name', /What do you want to name\?/);
  await key('o'); await must('#name type asks', /What do you want to call\?/); await key('Escape'); await key('Escape');
  await attackScenes({ key, js, must, t, screen });
  await levelScenes({ key, js, must, t, screen, send });
  // the fog cloud of the last scene may still hold her: C's "You are engulfed, and cannot go up." (do.c doup)
  await key('<'); await must('< on level 1', /climb|stairs|can't go up|cannot go up/i); await key('Escape');
  await key('#'); await type('quit'); await key('Enter'); await must('#quit', /Really quit/); await key('y'); await must('end', /possessions identified/);
  await shopScenes({ key, js, must, t, sleep, send });
}

// M5b B1: the page draws what the engine gives of an attack: a ray's squares over the map,
// a nymph's theft, the inside of an engulfer. Staged in dev mode; the map is read back from the
// page's own state and from the text it drew.
async function attackScenes({ key, js, must, t, screen }) {
  const stage = (spec) => js(`(async () => { const { state } = await import('./state.js'); return state.session.step('stage', ${JSON.stringify(JSON.stringify(spec))}); })()`);
  const stageNear = async (monsters, extra = {}) => {
    for (const dy of [0, 1, -1, 2, -2, 3, -3]) {
      const r = await stage({ monsters: monsters.map((m) => ({ ...m, dy })), ...extra });
      if (!/error/.test(r)) return true;
    }
    return false;
  };
  // A spot from `spots` ([dx, dy] from the hero) where the stage takes the monsters.
  const stageAt = async (monsters, spots, extra = {}) => {
    for (const [dx, dy] of spots) {
      const r = await stage({ monsters: monsters.map((m) => ({ ...m, dx, dy })), ...extra });
      if (!/error/.test(r)) return true;
    }
    return false;
  };
  // A turn passes: a counted search, which C's safety lets through next to a hostile
  // (cmd_safety_prevention refuses a bare `s` or `.` there, do.c:2325).
  const pass = async () => { await key('2'); await key('s'); };
  const check = (what, ok) => { console.log(ok ? 'ok  ' : 'FAIL', what); if (!ok) process.exitCode = 1; };
  // The ray's squares on the page's screen: the page takes the engine's effects once, when it draws
  // after the key (effects_json is given once, F185), so the screen is where the ray is looked for.
  const zapCells = () => js(`(async () => { const { state } = await import('./state.js'); const t = document.getElementById('term').textContent.split('\\n');
    return state.screen.flatMap((row, y) => row.flatMap((c, x) => (c[1] === 'Zap' ? [[x, y, c[0], t[y + 1]?.[x]]] : []))); })()`);
  // 1. a red dragon breathes: turns pass until the page draws the ray's squares
  // The squares at `dist` in the eight directions with nothing but floor or corridor on the page up to
  // them: a monster staged in the dark or behind the mimic's door reaches nobody.
  const openAt = async (...dist) => {
    await key('Escape'); // the last effect is drawn over the map until a key
    const map = (await t()).split('\n');
    const { x: hx, y } = await js(`(async () => { const { state } = await import('./state.js'); return JSON.parse(state.session.get_observation_json()).player_coord; })()`);
    const hy = y + 1; // the map's first line is the screen's second
    const ways = [[-1, 0], [0, 1], [0, -1], [1, 1], [-1, 1], [1, -1], [-1, -1], [1, 0]];
    return dist.flatMap((d) => ways.filter(([dx, dy]) => Array.from({ length: d }, (_, i) => map[hy + dy * (i + 1)]?.[hx + dx * (i + 1)]).every((c) => '.#$'.includes(c || '?'))).map(([dx, dy]) => [dx * d, dy * d]));
  };
  // a small room or a sleeper beside her leaves no line: she steps to a free square and looks again
  let lines = await openAt(4, 3, 5, 2);
  for (let i = 0; i < 4 && !lines.length; i++) {
    const [step] = await openAt(1);
    if (!step) break;
    await key({ '-1,0': 'h', '1,0': 'l', '0,1': 'j', '0,-1': 'k', '1,1': 'n', '-1,1': 'b', '1,-1': 'u', '-1,-1': 'y' }[step.join()]);
    lines = await openAt(4, 3, 5, 2);
  }
  check('staged a red dragon', await stageAt([{ name: 'red dragon' }], lines, { hp: 500 }));
  let zaps = [];
  for (let i = 0; i < 30 && !zaps.length; i++) { await pass(); zaps = await zapCells(); }
  check('the dragon breathed', zaps.length > 0);
  check(`the page drew the ray's squares (${zaps.length})`, zaps.length > 0 && zaps.every(([, , ch, drawn]) => ch === drawn));
  // 2. a nymph with a mirror: she steals and the page says so
  check('staged a water nymph', await stageAt([{ name: 'water nymph', carries: [{ name: 'mirror' }] }], await openAt(2, 1, 3), { hp: 500 }));
  for (let i = 0; i < 12 && !/nymph/.test(await t()); i++) await pass();
  await must('the nymph is on the page', /nymph|stole|charms/);
  // 3. a fog cloud holds the hero: the map cell of the inside is drawn like any other
  check('staged an engulfing fog cloud', await stageNear([{ name: 'fog cloud', dx: 2 }], { hero: { engulfed_by: 0 } }));
  await key('s');
  const inside = await js(`(async () => { const { state } = await import('./state.js'); return state.screen.flat().filter((c) => c[1] === 'Swallow').length; })()`);
  check(`the page draws the stomach (${inside} cells)`, inside > 0);
  // the scenes' last lines wait on --More--: read them all, as a player does before the next command
  for (let i = 0; i < 20 && /--More--/.test(await t()); i++) await key('Escape');
}
