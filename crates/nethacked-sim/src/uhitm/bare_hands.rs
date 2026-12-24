//! The hero's bare hands (C uhitm.c `double_punch`,
//! `hmon_hitmon_barehands`).

use nethacked_core::ac::ArmorSlot;
use nethacked_types::Skill;

use super::HitData;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// Bare hands at Skilled or better strike twice, sometimes.
    // C: uhitm.c double_punch
    pub(super) fn double_punch(&mut self) -> bool {
        use nethacked_types::SkillLevel;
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

    /// Not modelled: a shade takes no damage (M7); `special_dmgval`,
    /// blessed gloves' and silver rings' extra damage (M3: K1's list
    /// leaves it out, and silver needs the material, an extraction).
    // C: uhitm.c hmon_hitmon_barehands
    pub(super) fn hmon_hitmon_barehands(&mut self, hmd: &mut HitData) {
        hmd.dmg = self.rnd(if self.martial_bonus() { 4 } else { 2 }) as i32;
        hmd.use_weapon_skill = true;
        hmd.train_weapon_skill = hmd.dmg > 1;
    }
}
