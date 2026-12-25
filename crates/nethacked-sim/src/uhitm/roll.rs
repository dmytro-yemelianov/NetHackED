//! How easy it is for the hero to hit (C uhitm.c `find_roll_to_hit`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::ac::ArmorSlot;
use nethacked_core::combat::to_hit_value;
use nethacked_data::mondata::{is_elf, is_orc};
use nethacked_data::{RaceId, RoleId};
use nethacked_types::AttackType as At;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `find_roll_to_hit`: what a roll of 20 must stay under for the
    /// hero's `aatyp` at `mdef` (usually a weapon's or a kick), and what a
    /// Monk's suit takes off it. The first of her blows (`attk_count`) may
    /// be a caitiff's.
    // C: uhitm.c find_roll_to_hit
    pub(crate) fn find_roll_to_hit(
        &mut self,
        mdef: ActorId,
        aatyp: At,
        weapon: Option<ItemId>,
        attk_count: &mut u32,
        events: &mut Vec<GameEvent>,
    ) -> (i32, i32) {
        let ulevel = self.hero_level();
        let form = self.youmonst_data().filter(|_| self.hero.upolyd());
        let level = form.map_or(ulevel, |d| d.level);
        let mut tmp = to_hit_value(level as i32, self.luck(), 0, 0, self.find_mac(mdef))
            .saturating_add(self.hero_attribute_hit_bonus(ulevel))
            .saturating_add(self.progress.uhitinc);
        // some actions should occur only once during multiple attacks:
        // knight's chivalry or samurai's giri
        *attk_count += 1;
        if *attk_count == 1 {
            self.check_caitiff(mdef, events);
        }
        tmp = tmp.saturating_add(self.roll_to_hit_state(mdef));
        // hitval applies if making a weapon attack while wielding a weapon;
        // weapon_hit_bonus applies if doing a weapon attack even bare-handed
        // or if kicking as martial artist
        if matches!(aatyp, At::Weapon | At::Claw) {
            let weapon = weapon.and_then(|id| self.weapon_obj(id));
            if let Some(w) = &weapon {
                let target = self.weapon_target(mdef);
                tmp += self.hitval(w, &target);
            }
            tmp += self.weapon_hit_bonus(weapon.as_ref());
        } else if aatyp == At::Kick && self.martial_bonus() {
            tmp += self.weapon_hit_bonus(None);
        }
        (tmp, self.role_roll_penalty())
    }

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
