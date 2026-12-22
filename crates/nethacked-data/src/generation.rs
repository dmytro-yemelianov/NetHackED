//! Which monster may come (C `makemon.c` `rndmonst_adj`, `mkclass_aligned`),
//! over the ruleset's data, so pack-added species with a `frequency` take part
//! like C ones. The simulation draws among them.
//!
//! Not modelled: the quest's `qt_montype()` (makemon.c:1673, M7) and the rogue
//! level's uppercase-only rule (1679, M6b).
//!
//! Corpse species live in `corpses`; the objects themselves are made by the sim's `mkobj`.

use crate::items::{ItemKindId, BOXIPROBS, HELLPROBS, ITEM_CATALOG, MKOBJPROBS, ROGUEPROBS};
use crate::mondata;
use crate::monsters::MonsterSpeciesId;
use crate::ruleset::{MonsterDef, Ruleset};
use nethacked_types::{EndgamePlane, ItemClass, MResist};
#[allow(unused_imports)]
use rand::Rng;

/// C `SPECIAL_PM`: from here on no species comes by chance.
const SPECIAL_PM: MonsterSpeciesId = MonsterSpeciesId::LONG_WORM_TAIL;

/// C `ALIGNWEIGHT` (global.h:411).
const ALIGNWEIGHT: i32 = 4;

/// A level's or dungeon's alignment (C `AM_*`, from `dat/dungeon.lua`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DungeonAlign {
    /// `AM_NONE`: the Dungeons of Doom ("unaligned") and Gehennom ("noalign").
    None,
    /// `AM_LAWFUL`: the Gnomish Mines.
    Lawful,
    /// `AM_NEUTRAL`: the Oracle level.
    Neutral,
    /// `AM_CHAOTIC`: the Medusa level.
    Chaotic,
}

/// What `rndmonst()` reads from the game state.
#[derive(Debug, Clone, Copy)]
pub struct MonsterGenContext {
    /// C `level_difficulty()` (dungeon.c:2027): usually the depth.
    pub level_difficulty: i32,
    /// Hero experience level (`u.ulevel`).
    pub hero_level: i32,
    /// `Inhell`.
    pub in_hell: bool,
    /// Alignment of the special level, else of the dungeon.
    pub align: DungeonAlign,
    /// Level temperature: > 0 hot, < 0 cold, 0 neither.
    pub temperature: i32,
}

fn has(def: &MonsterDef, flag: &str) -> bool {
    def.gen_flags.iter().any(|f| f == flag)
}

/// C `align_shift()` (makemon.c:1611-1637), 0..=5.
fn align_shift(def: &MonsterDef, align: DungeonAlign) -> i32 {
    let mal = i32::from(def.maligntyp);
    match align {
        DungeonAlign::None => 0,
        DungeonAlign::Lawful => (mal + 20) / (2 * ALIGNWEIGHT),
        DungeonAlign::Neutral => (20 - mal.abs()) / ALIGNWEIGHT,
        DungeonAlign::Chaotic => (-(mal - 20)) / (2 * ALIGNWEIGHT),
    }
}

/// C `temperature_shift()` (makemon.c:1641-1648).
fn temperature_shift(def: &MonsterDef, temperature: i32) -> i32 {
    let resists = match temperature.signum() {
        1 => def.resists.intersects(MResist::FIRE),
        -1 => def.resists.intersects(MResist::COLD),
        _ => false,
    };
    if resists {
        3
    } else {
        0
    }
}

/// C `uncommon()` (makemon.c:1593-1604); `gone` is `mvitals[].mvflags & G_GONE`.
fn uncommon(def: &MonsterDef, in_hell: bool, gone: bool) -> bool {
    if has(def, "nogen") || has(def, "uniq") || gone {
        return true;
    }
    if in_hell {
        def.maligntyp > 0
    } else {
        has(def, "hell")
    }
}

/// C `is_home_elemental(ptr)`: an elemental on the plane it comes from.
// C: makemon.c is_home_elemental
pub fn is_home_elemental(def: &MonsterDef, plane: Option<EndgamePlane>) -> bool {
    let home = match def.id {
        Some(MonsterSpeciesId::AIR_ELEMENTAL) => EndgamePlane::Air,
        Some(MonsterSpeciesId::FIRE_ELEMENTAL) => EndgamePlane::Fire,
        Some(MonsterSpeciesId::EARTH_ELEMENTAL) => EndgamePlane::Earth,
        Some(MonsterSpeciesId::WATER_ELEMENTAL) => EndgamePlane::Water,
        _ => return false,
    };
    plane == Some(home)
}

/// C `wrong_elem_type(ptr)`: whether the species cannot live on this plane.
// C: makemon.c wrong_elem_type
pub fn wrong_elem_type(def: &MonsterDef, plane: Option<EndgamePlane>) -> bool {
    if def.glyph == 'E' {
        return !is_home_elemental(def, plane);
    }
    match plane {
        // just monsters that can swim
        Some(EndgamePlane::Water) => !mondata::is_swimmer(def),
        Some(EndgamePlane::Fire) => !def.resists.intersects(MResist::FIRE),
        Some(EndgamePlane::Air) => {
            let flies = mondata::is_flyer(def) && def.glyph != 't';
            let wafts = mondata::is_floater(def) || mondata::amorphous(def);
            !(flies || wafts || mondata::noncorporeal(def) || mondata::is_whirly(def))
        }
        // no restrictions on the Plane of Earth
        _ => false,
    }
}

/// The species C `rndmonst_adj(minadj, maxadj)` chooses among, each with its
/// index in `ruleset.monsters` and its weight, in C's order: from `LOW_PM` up
/// to `SPECIAL_PM` (the long worm tail; player and quest monsters after it
/// are never random), then a pack's own. `gone` reports those that are
/// genocided or extinct, or cannot live here.
// C: makemon.c rndmonst_adj
pub fn rndmonst_candidates(
    ruleset: &Ruleset,
    ctx: &MonsterGenContext,
    minadj: i32,
    maxadj: i32,
    gone: impl Fn(usize, &MonsterDef) -> bool,
) -> Vec<(usize, u32)> {
    let zlevel = ctx.level_difficulty;
    // monst.h:259-260 monmin_difficulty / monmax_difficulty
    let minmlev = zlevel / 6 + minadj;
    let maxmlev = (zlevel + ctx.hero_level) / 2 + maxadj;
    let mut out = Vec::new();
    for (m, def) in ruleset.monsters.iter().enumerate() {
        let difficulty = def.difficulty as i32;
        if def.id.is_some_and(|id| id >= SPECIAL_PM)
            || difficulty < minmlev
            || difficulty > maxmlev
            || uncommon(def, ctx.in_hell, gone(m, def))
            || (ctx.in_hell && has(def, "nohell"))
        {
            continue;
        }
        let weight = def.frequency as i32
            + align_shift(def, ctx.align)
            + temperature_shift(def, ctx.temperature);
        // C: impossible() and a weight of 0 outside of 0 to 127
        if (1..=127).contains(&weight) {
            out.push((m, weight as u32));
        }
    }
    out
}

/// C's weighted reservoir sampling: each candidate takes the place of the
/// one before it with the chance its weight has among all weights so far.
/// A refused draw ends it.
// C: makemon.c rndmonst_adj
pub fn reservoir<E>(
    candidates: &[(usize, u32)],
    mut rn2: impl FnMut(u32) -> Result<u32, E>,
) -> Result<Option<usize>, E> {
    let (mut total, mut selected) = (0, None);
    for &(m, weight) in candidates {
        total += weight;
        if rn2(total)? < weight {
            selected = Some(m);
        }
    }
    Ok(selected)
}

/// The species of `class` from the weakest to the strongest (C
/// `mongen_order[]`): C's species before `SPECIAL_PM`, all classes at once,
/// by `difficulty | mlet << 8`, those equal where the oracle's `qsort` puts
/// them. A pack's own come after C's of no greater difficulty.
// C: makemon.c init_mongen_order, cmp_init_mongen_order
pub fn mongen_order(ruleset: &Ruleset, class: char) -> Vec<usize> {
    let defs = &ruleset.monsters;
    let key = |m: &usize| defs[*m].difficulty | mlet(defs[*m].glyph) << 8;
    let mut order: Vec<usize> = (0..defs.len())
        .filter(|&m| defs[m].id.is_some_and(|id| id < SPECIAL_PM))
        .collect();
    crate::qsort::qsort(&mut order, &mut |a, b| key(a).cmp(&key(b)));
    order.retain(|&m| defs[m].glyph == class);
    for m in (0..defs.len()).filter(|&m| defs[m].id.is_none() && defs[m].glyph == class) {
        let at = order.partition_point(|&o| defs[o].difficulty <= defs[m].difficulty);
        order.insert(at, m);
    }
    order
}

/// C `mons[].mlet`: the class's number, its place in `def_monsyms[]`.
fn mlet(glyph: char) -> u32 {
    let mut syms = crate::symbols::MONSTER_CLASS_SYMS.iter();
    syms.position(|c| c.symbol == glyph)
        .map_or(0, |i| i as u32 + 1)
}

/// C `mclass_maxf[class]`: the greatest frequency in the class; 0 when none
/// of it is ever made at random.
// C: makemon.c init_mongen_order
pub fn mclass_maxf(ruleset: &Ruleset, class: char) -> u32 {
    let of_class = ruleset.monsters.iter().filter(|d| d.glyph == class);
    of_class.map(|d| d.frequency).max().unwrap_or(0)
}

/// C `mk_gen_ok(mndx, mvflagsmask, genomask)` but for the genocided and the
/// extinct: whether `mkclass` may give the species, which has none of the
/// generation flags `genomask`.
// C: makemon.c mk_gen_ok
pub fn mk_gen_ok<'a>(
    def: &MonsterDef,
    genomask: impl IntoIterator<Item = Option<&'a str>>,
) -> bool {
    !genomask.into_iter().flatten().any(|flag| has(def, flag))
        && !mondata::is_placeholder(def)
        && def.id != Some(MonsterSpeciesId::MAIL_DAEMON)
}

/// Which C class table `mkobj(RANDOM_CLASS)` rolls (mkobj.c:275-278).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectTable {
    /// `mkobjprobs[]`: the ordinary dungeon.
    Dungeon,
    /// `hellprobs[]`: Gehennom.
    Hell,
    /// `rogueprobs[]`: the rogue level.
    Rogue,
    /// `boxiprobs[]`: container contents (`mkbox_cnts`).
    Box,
}

/// C `mkobj(oclass, ...)` kind selection (mkobj.c:270-300): a class from the
/// table by `rnd(100)` when `class` is `None`, then a kind weighted by `oc_prob`
/// over that class (`rnd(oclass_prob_totals[oclass])`). Artifacts never come
/// out of this roll. `rn2(n)` must return `0..n`.
pub fn mkobj_kind(
    class: Option<ItemClass>,
    table: ObjectTable,
    mut rn2: impl FnMut(u32) -> u32,
) -> Option<ItemKindId> {
    let class = match class {
        Some(c) => c,
        None => {
            let probs = match table {
                ObjectTable::Dungeon => MKOBJPROBS,
                ObjectTable::Hell => HELLPROBS,
                ObjectTable::Rogue => ROGUEPROBS,
                ObjectTable::Box => BOXIPROBS,
            };
            let mut tprob = rn2(100) as i32 + 1;
            let mut pick = probs[probs.len() - 1].1;
            for &(p, c) in probs {
                tprob -= p as i32;
                if tprob <= 0 {
                    pick = c;
                    break;
                }
            }
            pick
        }
    };
    let kinds = || {
        ITEM_CATALOG
            .iter()
            .filter(move |a| a.class == class && !a.artifact)
    };
    let total: u32 = kinds().map(|a| a.prob).sum();
    if total == 0 {
        return None;
    }
    let mut prob = rn2(total) as i64 + 1;
    for a in kinds() {
        prob -= i64::from(a.prob);
        if prob <= 0 {
            return Some(a.id);
        }
    }
    None
}

impl Ruleset {
    /// Room selection uses owned classes and weights, canonical C ID order,
    /// followed by stable custom definition (pack Vec) order. Empty/overflowing
    /// class pools consume no kind draw and never retry a different class.
    /// Omitted legacy weights inherit extracted C probabilities by ID; custom
    /// definitions have no fallback. Explicit zero always disables a definition.
    pub fn room_item_definition(
        &self,
        class: Option<ItemClass>,
        table: ObjectTable,
        mut rn2: impl FnMut(u32) -> u32,
    ) -> Option<&crate::ItemDef> {
        let class = match class {
            Some(class) => class,
            None => {
                let probs = match table {
                    ObjectTable::Dungeon => MKOBJPROBS,
                    ObjectTable::Hell => HELLPROBS,
                    ObjectTable::Rogue => ROGUEPROBS,
                    ObjectTable::Box => BOXIPROBS,
                };
                let mut value = rn2(100).min(99);
                let mut class = probs.last()?.1;
                for &(weight, candidate) in probs {
                    if value < weight {
                        class = candidate;
                        break;
                    }
                    value -= weight;
                }
                class
            }
        };
        self.weighted_item_by(
            |d| {
                d.class == class
                    && !d.id.is_some_and(|id| {
                        crate::artifacts::canonical_artifact_id(id).is_some()
                            || self.artifacts.iter().any(|a| a.item == id)
                    })
            },
            |d| {
                if d.generation_weight_missing && d.generation_weight == 0 {
                    d.id.map(|id| crate::items::get_item_archetype(id).prob)
                        .unwrap_or(0)
                } else {
                    d.generation_weight
                }
            },
            &mut rn2,
        )
    }
}

impl Ruleset {
    /// Owned definitions in C id order, then custom definitions in pack order.
    /// Checked accumulation also makes direct, unvalidated Rulesets safe.
    pub(crate) fn weighted_item_by(
        &self,
        eligible: impl Fn(&crate::ItemDef) -> bool,
        weight: impl Fn(&crate::ItemDef) -> u32,
        rn2: &mut impl FnMut(u32) -> u32,
    ) -> Option<&crate::ItemDef> {
        let mut defs: Vec<_> = self.items.iter().filter(|d| eligible(d)).collect();
        defs.sort_by_key(|d| d.id.map(|id| id.index()).unwrap_or(usize::MAX));
        let total = defs
            .iter()
            .try_fold(0u32, |sum, d| sum.checked_add(weight(d)))?;
        if total == 0 {
            return None;
        }
        let mut value = rn2(total).min(total - 1);
        for def in defs {
            if value < weight(def) {
                return Some(def);
            }
            value -= weight(def);
        }
        None
    }
}

#[cfg(test)]
mod tests;
