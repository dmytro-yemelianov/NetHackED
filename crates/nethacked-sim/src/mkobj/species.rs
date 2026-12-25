//! The species of a corpse, statue, figurine, egg or tin (C `corpsenm`): the
//! random choice, its timers and a tin's variety.
//!
//! A species is an index into the ruleset's monsters, C's `mons[]` first;
//! `None` is C's `NON_PM`. A corpse keeps it in `corpse_species`, every other
//! object in `obj.corpsenm`.

use std::sync::Arc;

use nethacked_arena::{CorpseSpecies, ItemId, ItemRecord};
use nethacked_core::genocide::is_genocided;
use nethacked_data::corpses::{undead_to_corpse, CorpseTimeoutRecipe, CorpseTimerOperation};
use nethacked_data::mondata::vegetarian;
use nethacked_data::monsters::CorpseTimeoutPolicy;
use nethacked_data::object_tables::GROWNUPS;
use nethacked_data::ruleset::role_monster;
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSize, MonsterSpeciesId as M};
use nethacked_types::generated::grammar::TINTXTS;
use nethacked_types::{Buc, HOMEMADE_TIN, ROTTEN_TIN};

use super::Birthplace;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::world::SimulationWorld;

/// An index into the ruleset's monsters (C `mons[]`).
pub(crate) type Mndx = usize;

/// C `MAX_EGG_HATCH_TIME` (timeout.c).
pub(crate) const MAX_EGG_HATCH_TIME: u32 = 200;
/// C `ROT_AGE` (hack.h): a corpse rots away after this many turns.
const ROT_AGE: i64 = 250;
/// C `INEDIBLE_AGE` (hack.h): the age when corpses go bad.
pub(crate) const INEDIBLE_AGE: i64 = 50;
/// C `TAINT_AGE` (hack.h).
pub(crate) const TAINT_AGE: i64 = 100;
/// C `TROLL_REVIVE_CHANCE` (hack.h).
const TROLL_REVIVE_CHANCE: u32 = 37;
/// C `SPINACH_TIN` (hack.h).
const SPINACH_TIN: i8 = -1;

/// C `set_tin_variety`'s `forcetype`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TinForce {
    /// `SPINACH_TIN`.
    Spinach,
    /// `RANDOM_TIN`.
    Random,
    /// An index of `tintxts[]`.
    Variety(i8),
    /// `HEALTHY_TIN`: a health food shop's tin.
    Healthy,
}

/// C `little_to_big(m)`: what `m` grows up to, one step; itself if it is
/// little of no row of `grownups[][2]`.
// C: mondata.c little_to_big
pub fn little_to_big(m: M) -> M {
    let row = GROWNUPS.iter().find(|(little, _)| *little == m);
    row.map_or(m, |(_, big)| *big)
}

/// C `big_to_little(m)`: what `m` grew up from, by the first row that ends
/// in it (an orc-captain's is the orc); itself if none does.
// C: mondata.c big_to_little
pub fn big_to_little(m: M) -> M {
    let row = GROWNUPS.iter().find(|(_, big)| *big == m);
    row.map_or(m, |(little, _)| *little)
}

impl SimulationWorld {
    /// C `obj->corpsenm`.
    pub(crate) fn corpsenm(&self, id: ItemId) -> Option<Mndx> {
        self.corpsenm_of(&self.arena.items[id])
    }

    /// `corpsenm` of a record that may not be in the arena.
    pub(crate) fn corpsenm_of(&self, item: &ItemRecord) -> Option<Mndx> {
        let species = item
            .corpse_species
            .as_ref()
            .or(item.obj.corpsenm.as_ref())?;
        let is = |d: &MonsterDef| match species {
            CorpseSpecies::Unspecified => false,
            CorpseSpecies::Vanilla(key) => d.id.is_some_and(|i| i.c_name() == key),
            CorpseSpecies::Custom(key) => d.id.is_none() && d.name.eq_ignore_ascii_case(key),
        };
        self.ruleset.monsters.iter().position(is)
    }

    /// Writes C `obj->corpsenm` and nothing else: a corpse's record also
    /// keeps its race and weight.
    pub(crate) fn put_corpsenm(&mut self, id: ItemId, m: Option<Mndx>) {
        let rules = Arc::clone(&self.ruleset);
        let def = m.map(|m| &rules.monsters[m]);
        let item = &mut self.arena.items[id];
        match def {
            Some(def) if item.is_corpse() => rules.set_corpse_species(item, def),
            None if item.is_corpse() => item.corpse_species = Some(CorpseSpecies::Unspecified),
            def => {
                item.obj.corpsenm = def.map(|d| match d.id {
                    Some(i) => CorpseSpecies::Vanilla(i.c_name().to_owned()),
                    None => CorpseSpecies::Custom(d.name.clone()),
                });
            }
        }
    }

    /// The ruleset's monster with C id `pm`.
    pub(crate) fn species_index(&self, pm: M) -> Option<Mndx> {
        let of = |d: &MonsterDef| d.id == Some(pm);
        self.ruleset.monsters.iter().position(of)
    }

    /// C `PM_HUMAN`.
    pub(super) fn human_species(&self) -> Option<Mndx> {
        self.species_index(M::HUMAN)
    }

    /// The species of a glob: C `PM_GRAY_OOZE + (otyp - GLOB_OF_GRAY_OOZE)`.
    // C: mkobj.c mksobj_init
    pub(super) fn pudding_of(&self, otyp: K) -> Option<Mndx> {
        let nth = otyp.obj_index().0 - K::GLOB_OF_GRAY_OOZE.obj_index().0;
        self.species_index(M(M::GRAY_OOZE.0 + nth))
    }

    /// C `gu.urole.mnum`: the hero's own species.
    pub(crate) fn role_monster(&self) -> Option<Mndx> {
        self.species_index(role_monster(self.role_id?))
    }

    /// C `mons[m].geno & G_NOCORPSE`.
    pub(crate) fn no_corpse(&self, m: Mndx) -> bool {
        let flags = &self.ruleset.monsters[m].gen_flags;
        flags.iter().any(|f| f == "nocorpse")
    }

    /// C `mvitals[m].mvflags & G_NOCORPSE`: the species' own flag (allmain.c
    /// copies it in) or a genocide, which sets it.
    pub(crate) fn mv_no_corpse(&self, m: Mndx) -> bool {
        self.no_corpse(m) || self.is_genod(m)
    }

    /// C `mvitals[m].mvflags & G_GONE`: genocided or extinct.
    pub(crate) fn is_gone(&self, m: Mndx) -> bool {
        let id = self.ruleset.monsters[m].id;
        self.is_genod(m) || id.is_some_and(|i| self.extinct.contains(&i))
    }

    /// C `mvitals[m].mvflags & G_GENOD`.
    pub(crate) fn is_genod(&self, m: Mndx) -> bool {
        let d = &self.ruleset.monsters[m];
        // the registry keeps names in lower case
        is_genocided(&self.genocide_registry, &d.name.to_lowercase(), d.glyph)
    }

    /// C `verysmall(&mons[m])`.
    // C: mondata.h verysmall
    pub(crate) fn verysmall(&self, m: Mndx) -> bool {
        self.ruleset.monsters[m].size == MonsterSize::Tiny
    }

    /// C `undead_to_corpse(m)`: a zombie's, mummy's or vampire's living kind.
    // C: mon.c undead_to_corpse
    pub(super) fn undead_to_corpse(&self, m: Mndx) -> Mndx {
        let id = self.ruleset.monsters[m].id;
        id.and_then(|i| self.species_index(undead_to_corpse(i)))
            .unwrap_or(m)
    }

    /// C `rndmonnum()`: a random common species for the level.
    // C: mkobj.c rndmonnum
    pub(crate) fn rndmonnum(&mut self, place: Birthplace) -> Mndx {
        self.rndmonnum_adj(place, 0, 0)
    }

    /// C `rndmonnum_adj(minadj, maxadj)`: the same with an adjusted
    /// difficulty; any common species when the level has none.
    ///
    /// # Panics
    ///
    /// Panics if the ruleset has no common species at all.
    // C: mkobj.c rndmonnum_adj
    pub(crate) fn rndmonnum_adj(&mut self, place: Birthplace, minadj: i32, maxadj: i32) -> Mndx {
        if let Some(m) = self.rndmonst_adj(place, minadj, maxadj) {
            return m;
        }
        let rules = Arc::clone(&self.ruleset);
        let in_hell = self.in_hell(crate::dungeon::d_level((place.branch, place.depth)));
        let excluded = ["uniq", "nogen", if in_hell { "nohell" } else { "hell" }];
        let common = |d: &MonsterDef| {
            let canonical = d.id.is_some_and(|i| i < M::LONG_WORM_TAIL);
            canonical && !d.gen_flags.iter().any(|f| excluded.contains(&f.as_str()))
        };
        assert!(rules.monsters.iter().any(common), "no common monster");
        loop {
            let i = self.rn2(u32::from(M::LONG_WORM_TAIL.0)); // SPECIAL_PM - LOW_PM
            if let Some(m) = self.species_index(M(i as u16)) {
                if common(&rules.monsters[m]) {
                    return m;
                }
            }
        }
    }

    /// `m` under `form` ([`little_to_big`] or [`big_to_little`]); a pack's
    /// own species, or one whose form the ruleset lacks, stays itself.
    fn other_form(&self, m: Mndx, form: fn(M) -> M) -> Mndx {
        let id = self.ruleset.monsters[m].id.map(form);
        id.and_then(|i| self.species_index(i)).unwrap_or(m)
    }

    /// C `can_be_hatched(m)`: the species of an egg of `m`, if it lays any.
    // C: mon.c can_be_hatched
    pub(crate) fn can_be_hatched(&mut self, m: Mndx) -> Option<Mndx> {
        let pm = |w: &Self, m: Mndx| w.ruleset.monsters[m].id;
        // the ranger's nemesis lays a scorpion's eggs
        let m = match pm(self, m) {
            Some(M::SCORPIUS) => self.species_index(M::SCORPION).unwrap_or(m),
            _ => m,
        };
        let m = self.other_form(m, little_to_big);
        let id = pm(self, m);
        if matches!(id, Some(M::KILLER_BEE | M::GARGOYLE)) {
            return Some(m);
        }
        if !nethacked_data::mondata::lays_eggs(&self.ruleset.monsters[m]) {
            return None;
        }
        // C BREEDER_EGG: a queen's or a winged gargoyle's own kind, 1 in 77
        let breeder = self.rn2(77) == 0;
        let adult = matches!(id, Some(M::QUEEN_BEE | M::WINGED_GARGOYLE));
        (breeder || !adult).then_some(m)
    }

    /// C `dead_species(m, egg)`: genocided, or for an egg its little form is.
    /// Extinction does not kill eggs.
    // C: mon.c dead_species
    pub(crate) fn dead_species(&self, m: Mndx, egg: bool) -> bool {
        let alt = if egg {
            self.other_form(m, big_to_little)
        } else {
            m
        };
        self.is_genod(m) || self.is_genod(alt)
    }

    /// The gender C `mksobj` keeps in a corpse's, statue's or figurine's
    /// `spe` (`CORPSTAT_*`): the species' only one, or an even draw.
    // C: mkobj.c mksobj
    pub(super) fn corpstat_gender(&mut self, m: Mndx) -> i8 {
        let (female, male, neuter) = (1, 2, 3);
        let def = &self.ruleset.monsters[m];
        if nethacked_data::mondata::is_neuter(def) {
            neuter
        } else if nethacked_data::mondata::is_female(def) {
            female
        } else if nethacked_data::mondata::is_male(def) {
            male
        } else if self.rn2(2) != 0 {
            female
        } else {
            male
        }
    }

    /// C `set_corpsenm(obj, id)`: the species, the weight it gives, and the
    /// timer of a corpse, an egg or a carried figurine.
    // C: mkobj.c set_corpsenm
    pub(crate) fn set_corpsenm(&mut self, id: ItemId, m: Option<Mndx>, place: Birthplace) {
        let body = ObjectTimerTarget::Active(id);
        // an egg keeps the time it had left
        let when = self.stop_object_timer(body, ObjectTimerKind::HatchEgg);
        let when = when.unwrap_or(0);
        self.cancel_object_timers(body);
        let otyp = self.otyp(id);
        let cnutrit = |w: &Self, m: Option<Mndx>| m.map(|m| w.ruleset.monsters[m].corpse_nutrition);
        let old = cnutrit(self, self.corpsenm(id));
        let new = cnutrit(self, m);
        let item = &mut self.arena.items[id];
        if let (Some(K::CORPSE), Some(old @ 1..), Some(new)) = (otyp, old, new) {
            let eaten = u64::from(item.obj.oeaten) * u64::from(new) / u64::from(old);
            item.obj.oeaten = eaten as u32;
        }
        self.put_corpsenm(id, m);
        match (otyp, m) {
            (Some(K::CORPSE), Some(m)) => self.start_corpse_timeout(id, m, place),
            (Some(K::EGG), Some(m)) if !self.dead_species(m, true) => {
                self.attach_egg_hatch_timeout(id, when);
            }
            (Some(K::FIGURINE), Some(_)) => self.held_figurine_transforms(id),
            _ => {}
        }
        if otyp != Some(K::EGG) {
            self.set_own_weight(id);
        }
    }

    /// C `start_corpse_timeout(body)`: when the corpse rots away, or a
    /// troll's revives. A zombie's victim rises. Not modelled: the revival
    /// of a Rider (M7); its delay is drawn.
    // C: mkobj.c start_corpse_timeout
    pub(crate) fn start_corpse_timeout(&mut self, id: ItemId, m: Mndx, place: Birthplace) {
        let def = &self.ruleset.monsters[m];
        let (policy, troll) = (def.corpse_timeout_policy, def.glyph == 'T');
        let zombie = crate::monmove::aggress::zombie_form(def).is_some();
        if policy == CorpseTimeoutPolicy::Never {
            return; // a lizard or a lichen
        }
        let death = def.id == Some(M::DEATH);
        let sampled_at = self.scheduler.turn;
        let rot_adjust = if place.in_mklev { 25 } else { 10 };
        let age = i64::from(self.arena.items[id].corpse_age);
        let when = if age > ROT_AGE {
            i64::from(rot_adjust)
        } else {
            ROT_AGE - age
        };
        let delay = when + i64::from(self.rnz(rot_adjust) - rot_adjust);
        let mut recipe = CorpseTimeoutRecipe::Rot { sampled_at, delay };
        if policy == CorpseTimeoutPolicy::Rider {
            self.rider_revival_time(death, false);
            recipe = CorpseTimeoutRecipe::UnsupportedRider;
        } else if troll {
            let revives = (2..=TAINT_AGE).find(|_| self.rn2(TROLL_REVIVE_CHANCE) == 0);
            if let Some(delay) = revives {
                recipe = CorpseTimeoutRecipe::Revive { sampled_at, delay };
            }
        } else if self.attack.zombify && zombie && !self.arena.items[id].corpse_no_revive {
            let when = u64::from(self.rn2(15) + 5); // rn1(15, 5), 5..19
            let body = ObjectTimerTarget::Active(id);
            self.start_object_timer(body, ObjectTimerKind::ZombifyMon, when)
                .expect("a new corpse's deadline fits the world clock");
            return;
        }
        self.install_corpse_timers(id, vec![CorpseTimerOperation::Start(recipe)])
            .expect("a new corpse's deadline fits the world clock");
    }

    /// C `rider_revival_time(body, retry)`: 1 chance in 3 each turn from the
    /// 12th (Death's 6th; a retry's 3rd), and at the latest on the 67th.
    // C: mkobj.c rider_revival_time
    fn rider_revival_time(&mut self, death: bool, retry: bool) -> i64 {
        let minturn = match (retry, death) {
            (true, _) => 3,
            (false, true) => 6,
            (false, false) => 12,
        };
        (minturn..67).find(|_| self.rn2(3) == 0).unwrap_or(67)
    }

    /// C `attach_egg_hatch_timeout(egg, when)`: the egg hatches in `when`
    /// turns, drawn when that is 0. It may never hatch.
    // C: timeout.c attach_egg_hatch_timeout
    pub(crate) fn attach_egg_hatch_timeout(&mut self, egg: ItemId, when: u64) {
        let body = ObjectTimerTarget::Active(egg);
        self.stop_object_timer(body, ObjectTimerKind::HatchEgg);
        let first = MAX_EGG_HATCH_TIME - 50 + 1;
        let drawn = (when == 0)
            .then(|| (first..=MAX_EGG_HATCH_TIME).find(|&i| self.rnd(i) > 150))
            .flatten();
        let when = drawn.map_or(when, u64::from);
        if when != 0 {
            self.start_object_timer(body, ObjectTimerKind::HatchEgg, when)
                .expect("an egg's deadline fits the world clock");
        }
    }

    /// C `nonrotting_corpse(m)`: a lizard, a lichen, a Rider or an acid blob.
    // C: eat.c nonrotting_corpse
    pub(super) fn nonrotting_corpse(&self, m: Mndx) -> bool {
        let def = &self.ruleset.monsters[m];
        def.corpse_timeout_policy != CorpseTimeoutPolicy::Ordinary || def.id == Some(M::ACID_BLOB)
    }

    /// C `set_tin_variety(obj, forcetype)`: how the tin was made, in `spe`.
    // C: eat.c set_tin_variety
    pub fn set_tin_variety(&mut self, id: ItemId, forcetype: TinForce) {
        let last = TINTXTS.len() as u32 - 1;
        let mnum = self.corpsenm(id);
        let meat = |w: &Self, m: Mndx| !vegetarian(&w.ruleset.monsters[m]);
        let forcetype = match forcetype {
            TinForce::Healthy if mnum.is_none_or(|m| meat(self, m)) => TinForce::Spinach,
            other => other,
        };
        let r = match forcetype {
            TinForce::Spinach => {
                self.put_corpsenm(id, None);
                self.arena.items[id].enchantment = 1;
                return;
            }
            TinForce::Healthy => self.healthy_variety(id),
            TinForce::Variety(r) if (0..last as i8).contains(&r) => r,
            TinForce::Variety(_) | TinForce::Random => match self.rn2(last) as i8 {
                // lizards don't rot
                ROTTEN_TIN if self.corpsenm(id).is_some_and(|m| self.nonrotting_corpse(m)) => {
                    HOMEMADE_TIN
                }
                r => r,
            },
        };
        self.arena.items[id].enchantment = -(r + 1); // index 0 is -1
    }

    /// `set_tin_variety`'s way of a healthy tin: its own, or while that is rotten or without
    /// nourishment another.
    // C: eat.c set_tin_variety
    fn healthy_variety(&mut self, id: ItemId) -> i8 {
        let last = TINTXTS.len() as u32 - 1;
        let mut r = self.tin_variety(id, false);
        if !(0..=last as i8).contains(&r) {
            r = ROTTEN_TIN; // shouldn't happen
        }
        let cursed = self.arena.items[id].buc == Buc::Cursed;
        while (r == ROTTEN_TIN && !cursed) || !TINTXTS[r as usize].fodder {
            r = self.rn2(last) as i8;
        }
        r
    }

    /// C `tin_variety(obj, displ)`: the variety the tin opens as, an index of
    /// `tintxts[]` or -1 for spinach; `displ` only looks and draws nothing
    /// for a homemade tin gone bad.
    // C: eat.c tin_variety
    pub fn tin_variety(&mut self, id: ItemId, displ: bool) -> i8 {
        let (spe, buc) = (self.arena.items[id].enchantment, self.arena.items[id].buc);
        let mut r = if spe == 1 {
            SPINACH_TIN
        } else if buc == Buc::Cursed {
            ROTTEN_TIN
        } else if spe < 0 {
            -spe - 1
        } else {
            self.rn2(TINTXTS.len() as u32 - 1) as i8
        };
        if !displ && r == HOMEMADE_TIN && buc != Buc::Blessed && self.rn2(7) == 0 {
            r = ROTTEN_TIN; // some homemade tins go bad
        }
        if r == ROTTEN_TIN && self.corpsenm(id).is_some_and(|m| self.nonrotting_corpse(m)) {
            r = HOMEMADE_TIN; // lizards don't rot
        }
        r
    }
}

#[cfg(all(test, feature = "oracle"))]
#[path = "species_tests.rs"]
mod tests;
