//! What C `find_roll_to_hit` adds for the target and the hero's state
//! (C uhitm.c).

use nethacked_arena::ActorId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::{is_elf, is_orc};
use nethacked_data::{RaceId, RoleId};
use nethacked_types::{Skill, SkillLevel};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// Bare hands at Skilled or better strike twice, sometimes.
    // C: uhitm.c double_punch
    pub(super) fn double_punch(&mut self) -> bool {
        let skl_lvl = self.hero.skills.level(Skill::BareHanded);
        if self.uwep().is_none()
            && self.worn_in(ArmorSlot::Shield).is_none()
            && skl_lvl > SkillLevel::Basic
        {
            let over = skl_lvl as i32 - SkillLevel::Basic as i32;
            return over > self.rn2(5) as i32;
        }
        false
    }

    /// C `find_roll_to_hit`'s terms after the luck and the level: a stunned,
    /// fleeing, sleeping or immobile target, a Monk without armor, weapon
    /// or shield, an elf at an orc, her burden and her trap.
    // not modelled: urole.spelarmr, a Monk's penalty in body armor (M7)
    // C: uhitm.c find_roll_to_hit
    pub(super) fn roll_to_hit_state(&self, mdef: ActorId) -> i32 {
        let m = &self.arena.actors[mdef];
        let mut tmp = 2 * i32::from(m.mon.mstun) + 2 * i32::from(m.is_fleeing);
        tmp += 2 * i32::from(m.mon.msleeping) + 4 * i32::from(!m.mon.mcanmove);
        let upolyd = self.hero.polymorph.is_some();
        if self.role_is(RoleId::Monk) && !upolyd {
            let uarm = self.worn().worn_in(ArmorSlot::Suit).is_some();
            let uarms = self.worn().worn_in(ArmorSlot::Shield).is_some();
            if !uarm && self.uwep().is_none() && !uarms {
                tmp += self.arena.actors[self.player_id].level as i32 / 3 + 2;
            }
        }
        let elf = match upolyd {
            true => self.youmonst_data().is_some_and(is_elf),
            false => self.hero_race == RaceId::Elf,
        };
        if elf && self.mdat(mdef).is_some_and(is_orc) {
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
}
