export async function steps({ key, type, screen, js }) {
  const t = () => js(`document.getElementById('term').textContent`);
  const must = async (what, re) => { const s = await t(); console.log(re.test(s) ? 'ok  ' : 'FAIL', what); if (!re.test(s)) { console.log(s.match(/.{1,80}/gs).map((l) => l.trimEnd()).filter(Boolean).join('\n')); process.exitCode = 1; } };
  await must('role menu', /Valkyrie[\s\S]*Pet: by the role/); await key('p'); await must('pet row', /Pet: little dog/); await key('a'); await must('start', /Dlvl:1/);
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
    for (const [a, b] of [[3, -3], [2, -2], [4, -4], [3, -2], [2, -3], [5, -5]]) {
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
  await key('\\'); await must('discoveries', /Discoveries, by order/); await key('Escape'); await must('Escape closes the list', /^(?![\s\S]*Discoveries)[\s\S]*Dlvl:1/);
  await key('#'); await type('name'); await key('Enter'); await must('#name', /What do you want to name\?/);
  await key('o'); await must('#name type asks', /What do you want to call\?/); await key('Escape'); await key('Escape');
  await key('<'); await must('< on level 1', /climb|stairs|can't go up/i); await key('Escape');
  await key('#'); await type('quit'); await key('Enter'); await must('#quit', /Really quit/); await key('y'); await must('end', /possessions identified/);
}
