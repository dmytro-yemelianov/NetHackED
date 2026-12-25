//! What a monster may have to use: to attack, to save itself, to grow
//! stronger (C muse.c `rnd_offensive_item`, `rnd_defensive_item`,
//! `rnd_misc_item`). C's answer 0 is `None`.

use std::sync::Arc;

use nethacked_arena::{ActorId, ActorRecord, ActorSpecies};
use nethacked_data::ItemKindId as K;
use nethacked_data::{mondata, MonsterDef, MonsterSpeciesId as M, WornMask};

use super::outfit::uses_no_items;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `rnd_offensive_item(mon)`: a type to attack the hero with.
    // C: muse.c rnd_offensive_item
    pub fn rnd_offensive_item(&mut self, mon: ActorId) -> Option<K> {
        let rules = Arc::clone(&self.ruleset);
        let pm = rules.monster_for_actor(&self.arena.actors[mon])?;
        let difficulty = pm.difficulty;
        if uses_no_items(pm) {
            return None;
        }
        if difficulty > 7 && self.rn2(35) == 0 {
            return Some(K::WAN_DEATH);
        }
        let kinds = 9 - u32::from(difficulty < 4) + 4 * u32::from(difficulty > 6);
        Some(match self.rn2(kinds) {
            0 if self.stands_boulders(mon, pm) => K::SCR_EARTH,
            0 | 1 => K::WAN_STRIKING,
            2 => K::POT_ACID,
            3 => K::POT_CONFUSION,
            4 => K::POT_BLINDNESS,
            5 => K::POT_SLEEPING,
            6 => K::POT_PARALYSIS,
            7 | 8 => K::WAN_MAGIC_MISSILE,
            9 => K::WAN_SLEEP,
            10 => K::WAN_FIRE,
            11 => K::WAN_COLD,
            _ => K::WAN_LIGHTNING,
        })
    }

    /// Whether the boulders of a scroll of earth do not hurt it.
    // C: muse.c rnd_offensive_item
    fn stands_boulders(&self, mon: ActorId, pm: &MonsterDef) -> bool {
        let helmet = self.which_armor(mon, WornMask::W_ARMH);
        helmet.is_some_and(|h| self.hard_helmet(h))
            || mondata::amorphous(pm)
            || mondata::passes_walls(pm)
            || mondata::noncorporeal(pm)
            || mondata::unsolid(pm)
    }

    /// C `rnd_defensive_item(mon)`: a type to get away or to heal with.
    // C: muse.c rnd_defensive_item
    pub fn rnd_defensive_item(&mut self, mon: ActorId) -> Option<K> {
        let rules = Arc::clone(&self.ruleset);
        let pm = rules.monster_for_actor(&self.arena.actors[mon])?;
        let difficulty = pm.difficulty;
        if uses_no_items(pm) {
            return None;
        }
        let deeper = [3, 6, 8].iter().filter(|d| difficulty > **d).count();
        let mut trycnt = 0;
        loop {
            return Some(match self.rn2(8 + deeper as u32) {
                6 | 9 => {
                    if self.noteleport_level(mon) {
                        trycnt += 1;
                        if trycnt < 2 {
                            continue;
                        }
                    }
                    if self.rn2(3) == 0 {
                        K::WAN_TELEPORTATION
                    } else {
                        K::SCR_TELEPORTATION
                    }
                }
                0 | 1 => K::SCR_TELEPORTATION,
                8 | 10 if self.rn2(3) == 0 => K::WAN_CREATE_MONSTER,
                2 | 8 | 10 => K::SCR_CREATE_MONSTER,
                3 => K::POT_HEALING,
                4 => K::POT_EXTRA_HEALING,
                5 if pm.id == Some(M::PESTILENCE) => K::POT_SICKNESS,
                5 => K::POT_FULL_HEALING,
                _ => {
                    // usually avoid digging in Sokoban
                    if self.sokoban_rules() && self.rn2(4) != 0 {
                        continue;
                    }
                    // some creatures shouldn't dig down to another level when hurt
                    let m = &self.arena.actors[mon].mon;
                    if mondata::is_floater(pm) || m.isshk || m.isgd || m.ispriest {
                        return None;
                    }
                    K::WAN_DIGGING
                }
            });
        }
    }

    /// C `noteleport_level(mon)`: the demon court in Gehennom keeps others
    /// from teleporting; a no-teleport level keeps all but the covetous.
    // C: teleport.c noteleport_level
    pub(crate) fn noteleport_level(&self, mon: ActorId) -> bool {
        let _ = self.get_iter_mons(|_, _| false);
        let rules = Arc::clone(&self.ruleset);
        let ptr = rules.monster_for_actor(&self.arena.actors[mon]);
        if self.inhell() && !self.m_blocks_teleporting(mon) {
            // C get_iter_mons: the living on the map
            let blocks = self.fmon().into_iter().any(|m| {
                let r = &self.arena.actors[m];
                r.hp > 0 && r.mon.mstate == 0 && self.m_blocks_teleporting(m)
            });
            if blocks {
                return true;
            }
        }
        // a wand of stasis holds even the covetous
        (self.level.no_teleport && !ptr.is_some_and(mondata::is_covetous)) || self.stasis_holds()
    }

    /// C `svl.level.flags.stasis_until >= svm.moves`: a wand of stasis still
    /// works on this level.
    pub(crate) fn stasis_holds(&self) -> bool {
        self.level.flags.stasis_until >= self.scheduler.turn as i64
    }

    /// C `rnd_misc_item(mon)`: a type that makes it stronger; only weak
    /// monsters may change their shape.
    // C: muse.c rnd_misc_item
    pub fn rnd_misc_item(&mut self, mon: ActorId) -> Option<K> {
        let rules = Arc::clone(&self.ruleset);
        let pm = rules.monster_for_actor(&self.arena.actors[mon])?;
        if uses_no_items(pm) {
            return None;
        }
        let one_of = |w: &mut Self, a, b| Some(if w.rn2(6) != 0 { a } else { b });
        if pm.difficulty < 6 && self.rn2(30) == 0 {
            return one_of(self, K::POT_POLYMORPH, K::WAN_POLYMORPH);
        }
        if self.rn2(40) == 0 && !mondata::nonliving(pm) && !vampshifter(&self.arena.actors[mon]) {
            return Some(K::AMULET_OF_LIFE_SAVING);
        }
        match self.rn2(3) {
            0 if self.arena.actors[mon].mon.isgd => None,
            0 => one_of(self, K::POT_SPEED, K::WAN_SPEED_MONSTER),
            1 if self.arena.actors[mon].is_peaceful && !self.see_invisible() => None,
            1 => one_of(self, K::POT_INVISIBILITY, K::WAN_MAKE_INVISIBLE),
            _ => Some(K::POT_GAIN_LEVEL),
        }
    }
}

/// C `is_vampshifter(mon)` (monst.h): a vampire by birth, whatever its shape.
// C: monst.h is_vampshifter
fn vampshifter(mon: &ActorRecord) -> bool {
    let Some(ActorSpecies::Vanilla(cham)) = &mon.mon.cham else {
        return false;
    };
    let vampires = [M::VAMPIRE, M::VAMPIRE_LEADER, M::VLAD_THE_IMPALER];
    M::from_c_name(cham).is_some_and(|c| vampires.contains(&c))
}
