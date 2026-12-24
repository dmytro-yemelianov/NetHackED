// The entry of an item, a monster or an artifact.
import { noteSection, row, section, whereSection } from './model-base.js';

function itemRows(c, it) {
  const f = c.t.f;
  return [
    row(f.class, c.word('item_class', it.class)),
    row(f.glyph, it.glyph),
    row(f.color, c.word('color', it.color)),
    row(f.look, it.appearance && `${it.appearance[c.lang]} ${f.lookNote}`),
    row(f.material, c.word('material', it.material)),
    row(f.cost, f.zorkmids(it.cost)),
    row(f.weight, it.weight),
    row(f.prob, it.prob),
    // a spellbook's delay is multiplied by its level before it is a time
    row(f.spellLevel, it.spell_level),
    row(f.studyTurns, it.study_turns),
    row(f.delay, it.class === 'spbook' ? null : it.delay || null),
    row(f.nutrition, it.class === 'food' ? it.nutrition : null),
    row(it.skill_is_ammo ? f.ammo : f.skill, it.skill && c.word('skill', it.skill)),
    row(f.direction, c.words('direction', it.dir)),
    row(f.slot, it.armor_slot && c.word('armor_slot', it.armor_slot)),
    row(f.property, it.property && c.word('property', it.property)),
    row(f.flags, c.words('object_flag', it.flags)),
  ];
}

// The object's die and what C's dmgval adds to it: "d6+2d6", "d4+d4", "d6+1".
function damageDice(sides, extra) {
  const added = extra && (extra.plus ?? `${extra.n > 1 ? extra.n : ''}d${extra.d}`);
  return [sides && `d${sides}`, added].filter(Boolean).join('+');
}

function itemCombat(c, it) {
  const f = c.t.f;
  const small = damageDice(it.damage_small, it.damage_small_extra);
  const large = damageDice(it.damage_large, it.damage_large_extra);
  const dice = [small && f.vsSmall(small), large && f.vsLarge(large)];
  return [
    row(f.damage, dice.filter(Boolean).join(', ')),
    row(f.toHit, it.to_hit),
    row(f.ac, it.ac_bonus),
    row(f.mc, it.magic_cancellation),
  ];
}

export function itemSections(c, id) {
  const it = c.db.item.get(id);
  const artifacts = [...c.db.artifact.values()].filter((a) => a.base === id);
  return [
    noteSection(c, 'items', id),
    section(c.t.sec.numbers, { rows: itemRows(c, it) }),
    section(c.t.sec.combat, { rows: itemCombat(c, it) }),
    section(c.t.kinds.artifact, { list: artifacts.map((a) => [c.link('artifact', a.id)]) }),
    whereSection(c, 'item', id),
  ];
}

function dice(c, a) {
  if (!a.d) return '';
  return a.n ? `${a.n}d${a.d}` : c.t.f.byLevel(a.d);
}

function attackText(c, a) {
  return [c.word('attack_type', a.at), c.word('damage_type', a.ad), dice(c, a)].filter(Boolean).join(', ');
}

function alignmentText(c, n) {
  // C's A_NONE.
  return n === -128 ? c.t.f.unaligned : c.t.f.alignNote(n > 0 ? `+${n}` : String(n));
}

function monsterRows(c, m) {
  const f = c.t.f;
  return [
    row(f.class, c.word('monster_class', m.class)),
    row(f.glyph, m.glyph),
    row(f.color, c.word('color', m.color)),
    row(f.male, m.name_male?.[c.lang]),
    row(f.female, m.name_female?.[c.lang]),
    row(f.level, m.level),
    row(f.difficulty, m.difficulty),
    row(f.speed, m.speed),
    row(f.acMon, m.ac),
    row(f.mr, m.mr),
    row(f.alignment, alignmentText(c, m.alignment)),
    row(f.frequency, m.frequency),
    row(f.size, c.word('size', m.size)),
    row(f.weight, m.weight),
    row(f.nutrition, m.nutrition),
    row(f.sound, c.word('sound', m.sound)),
  ];
}

// G_NOCORPSE species whose glob is eaten instead, through cpostfx (eat.c).
const GLOBS = ['GRAY_OOZE', 'BROWN_PUDDING', 'GREEN_SLIME', 'BLACK_PUDDING'];

// C's mconveys stays in the data; the row is for what can be eaten.
function corpseGives(c, m) {
  if ((m.gen ?? []).includes('nocorpse') && !GLOBS.includes(m.id)) return null;
  return [c.words('resistance', m.conveys), c.words('property', m.corpse_gives)].filter(Boolean).join(', ');
}

export function monsterSections(c, id) {
  const m = c.db.monster.get(id);
  const f = c.t.f;
  const flags = [...(m.flags1 ?? []), ...(m.flags2 ?? []), ...(m.flags3 ?? [])];
  return [
    section(c.t.sec.numbers, { rows: monsterRows(c, m) }),
    section(c.t.sec.attacks, { list: (m.attacks ?? []).map((a) => [attackText(c, a)]) }),
    section(c.t.sec.traits, { rows: [
      row(f.resists, c.words('resistance', m.resists)),
      row(f.conveys, corpseGives(c, m)),
      row(f.gen, c.words('generation_flag', m.gen)),
      row(f.flags, c.words('monster_flag', flags)),
    ] }),
    whereSection(c, 'monster', id),
  ];
}

// An artifact's attack is C's {adtyp, damn, damd}: spec_abon rolls damn to hit,
// spec_dbon rolls damd for damage, or adds the damage again where damd is 0.
function artifactAttack(c, a) {
  if (!a || (a.ad === 'phys' && !a.n && !a.d)) return null;
  const f = c.t.f;
  const parts = [c.word('damage_type', a.ad), a.n ? f.toHitDie(a.n) : '', a.d ? f.dmgDie(a.d) : f.dmgAgain];
  return parts.filter(Boolean).join(', ');
}

const defence = (c, a) => (a && !(a.ad === 'phys' && !a.n && !a.d) ? c.word('damage_type', a.ad) : null);

export function artifactSections(c, id) {
  const a = c.db.artifact.get(id);
  const f = c.t.f;
  const targets = (a.targets ?? []).map((x) => c.word(x.group, x.code)).join(', ');
  return [
    noteSection(c, 'artifacts', id),
    section(c.t.sec.numbers, { rows: [
      row(f.base, c.link('item', a.base)),
      row(f.color, a.color && c.word('color', a.color)),
      row(f.alignment, c.word('alignment', a.alignment)),
      row(f.role, a.role && c.word('role', a.role)),
      row(f.race, a.race && c.word('race', a.race)),
      row(f.cost, f.zorkmids(a.cost)),
      row(f.gift, a.gift_value),
      row(f.enchant, a.gen_spe),
    ] }),
    section(c.t.sec.combat, { rows: [
      row(f.attack, artifactAttack(c, a.attack)),
      row(f.targets, targets),
      row(f.defense, defence(c, a.defense)),
      row(f.carried, a.carried && c.word('damage_type', a.carried.ad)),
    ] }),
    section(c.t.sec.traits, { rows: [
      row(f.powers, c.words('artifact_power', a.spfx)),
      row(f.cpowers, c.words('artifact_power', a.cspfx)),
      row(f.invoke, a.invoke && c.word('invoke', a.invoke)),
    ] }),
    whereSection(c, 'artifact', id),
  ];
}
