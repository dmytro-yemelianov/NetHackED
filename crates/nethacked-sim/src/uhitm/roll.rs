//! What C `find_roll_to_hit` adds for the target and the hero's state
//! (C uhitm.c).

use nethacked_arena::ActorId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::{is_elf, is_orc};
use nethacked_data::{RaceId, RoleId};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `find_roll_to_hit`'s `role_roll_penalty`: a Monk is worse at hitting in a suit.
    // C: part of uhitm.c find_roll_to_hit
    pub(super) fn role_roll_penalty(&self) -> i32 {
        let monk = self.role_is(RoleId::Monk) && !self.hero.upolyd();
        match monk && self.worn().worn_in(ArmorSlot::Suit).is_some() {
            true => self.role_spells().spelarmr,
            false => 0,
        }
    }

    /// C `find_roll_to_hit`'s terms after the luck and the level: a stunned,
    /// fleeing, sleeping or immobile target, a Monk in a suit or without armor,
    /// weapon and shield, an elf at an orc, her burden and her trap.
    // C: uhitm.c find_roll_to_hit
    pub(super) fn roll_to_hit_state(&self, mdef: ActorId) -> i32 {
        let m = &self.arena.actors[mdef];
        let mut tmp = 2 * i32::from(m.mon.mstun) + 2 * i32::from(m.is_fleeing);
        tmp += 2 * i32::from(m.mon.msleeping) + 4 * i32::from(!m.mon.mcanmove);
        let upolyd = self.hero.upolyd();
        let penalty = self.role_roll_penalty();
        if self.role_is(RoleId::Monk) && !upolyd {
            let uarms = self.worn().worn_in(ArmorSlot::Shield).is_some();
            if penalty != 0 {
                tmp -= penalty;
            } else if self.uwep().is_none() && !uarms {
                tmp += self.arena.actors[self.player_id].level as i32 / 3 + 2;
            }
        }
        if self.hero_is_elf() && self.mdat(mdef).is_some_and(is_orc) {
            tmp += 1;
        }
        let tmp2 = self.hero_encumbrance() as i32;
        if tmp2 != 0 {
            tmp -= tmp2 * 2 - 1;
        }
        if self.plight.utrap != 0 {
            tmp -= 3;
        }
        tmp
    }

    /// C `maybe_polyd(is_elf(gy.youmonst.data), Race_if(PM_ELF))`: her form
    /// is an elf's, or she is one and has her own form.
    // C: youprop.h maybe_polyd
    pub(crate) fn hero_is_elf(&self) -> bool {
        match self.hero.upolyd() {
            true => self.youmonst_data().is_some_and(is_elf),
            false => self.hero_race == RaceId::Elf,
        }
    }
}
