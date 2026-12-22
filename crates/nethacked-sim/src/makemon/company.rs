//! Monsters that come together (C makemon.c `m_initgrp`, `create_critters`).

use std::sync::Arc;

use nethacked_arena::{ActorId, MApType};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId;

use super::Birth;
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// C `m_initsgrp`: the most of a small group.
const SMALL: u32 = 3;
/// C `m_initlgrp`: the most of a large group.
const LARGE: u32 = 10;

impl SimulationWorld {
    /// The group a random monster brings (makemon.c:1430-1438): a kind that
    /// comes in small ones every other time, one that comes in large ones
    /// always, two times in three a large one.
    // C: makemon.c makemon
    pub(super) fn bring_company(
        &mut self,
        birth: &Birth,
        def: &MonsterDef,
        events: &mut Vec<GameEvent>,
    ) {
        if !birth.anymon || birth.mmflags.contains(MmFlags::NOGRP) {
            return;
        }
        let has = |flag: &str| def.gen_flags.iter().any(|f| f == flag);
        if has("sgroup") && self.rn2(2) != 0 {
            self.m_initgrp(birth.mon, SMALL, birth.mmflags, events);
        } else if has("lgroup") {
            let n = if self.rn2(3) != 0 { LARGE } else { SMALL };
            self.m_initgrp(birth.mon, n, birth.mmflags, events);
        }
    }

    /// C `m_initgrp(mtmp, x, y, n, mmflags)`: up to `n` more like `mon`, each
    /// next to the one before, fewer for a beginner. One that would be
    /// peaceful stays away.
    // C: makemon.c m_initgrp
    fn m_initgrp(&mut self, mon: ActorId, n: u32, mmflags: MmFlags, events: &mut Vec<GameEvent>) {
        let rules = Arc::clone(&self.ruleset);
        let Some(mndx) = self.mnum(mon) else {
            return;
        };
        let def = &rules.monsters[mndx];
        let divisor = match self.hero_level() {
            0..=2 => 4,
            3..=4 => 2,
            _ => 1,
        };
        let cnt = (self.rnd(n) / divisor).max(1);
        let mut mm = self.arena.actors[mon].coord;
        for _ in 0..cnt {
            if self.peace_minded(def) {
                continue;
            }
            let Some(next) = self.enexto_gpflags(mm, def, mmflags) else {
                continue;
            };
            mm = next;
            let alone = mmflags | MmFlags::NOGRP;
            if let Some(member) = self.makemon(Some(mndx), Some(mm), alone, events) {
                let m = &mut self.arena.actors[member];
                (m.is_peaceful, m.mon.mavenge) = (false, false);
                self.set_malign(member);
            }
        }
    }

    /// C `create_critters(cnt, mptr, neverask)`: `cnt` monsters next to the
    /// hero, of `species` or at random. True when she knows that monsters
    /// were made.
    // not modelled: the wizard's question (`create_particular`, M8)
    // C: makemon.c create_critters
    pub fn create_critters(
        &mut self,
        cnt: u32,
        species: Option<Mndx>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut known = false;
        for _ in 0..cnt {
            let mut at = self.hero_coord();
            // in the water, a wet place encourages an aquatic monster
            if species.is_none() && self.plight.uinwater {
                let rules = Arc::clone(&self.ruleset);
                let eel = self.species_index(MonsterSpeciesId::GIANT_EEL);
                let eel = eel.map(|m| &rules.monsters[m]);
                at = self.enexto_maybe(at, eel).unwrap_or(at);
            }
            let Some(mon) = self.makemon(species, Some(at), MmFlags::NONE, events) else {
                continue;
            };
            let m = &self.arena.actors[mon];
            let itself = matches!(m.mon.m_ap_type, MApType::Nothing | MApType::Monster);
            known |= (itself && self.canseemon(m)) || self.sensemon(m);
        }
        known
    }
}
