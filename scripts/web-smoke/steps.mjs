export async function steps({ key, type, screen, js }) {
  const t = () => js(`document.getElementById('term').textContent`);
  const must = async (what, re) => { const s = await t(); console.log(re.test(s) ? 'ok  ' : 'FAIL', what); if (!re.test(s)) { console.log(s.match(/.{1,80}/gs).map((l) => l.trimEnd()).filter(Boolean).join('\n')); process.exitCode = 1; } };
  await must('role menu', /Valkyrie/); await key('a'); await must('start', /Dlvl:1/);
  await key('i'); await must('inventory', /Weapons[\s\S]*a \+1 spear/); await key('Escape');
  await key('d'); await must('drop asks', /What do you want to drop\?/); await key('a'); await must('dropped', /You drop/);
  await key(','); await must('picked up', /a - a \+1 spear/);
  await key('\\'); await must('discoveries', /Discoveries, by order/); await key('Escape'); await must('Escape closes the list', /^(?![\s\S]*Discoveries)[\s\S]*Dlvl:1/);
  await key('#'); await type('name'); await key('Enter'); await must('#name', /What do you want to name\?/);
  await key('o'); await must('#name type asks', /What do you want to call\?/); await key('Escape'); await key('Escape');
  await key('<'); await must('< on level 1', /climb|stairs|can't go up/i); await key('Escape');
  await key('#'); await type('quit'); await key('Enter'); await must('#quit', /Really quit/); await key('y'); await must('end', /possessions identified/);
}
