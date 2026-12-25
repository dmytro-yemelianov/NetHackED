//! The hero's bare hands (C uhitm.c `double_punch`,
//! `hmon_hitmon_barehands`).

use nethacked_core::ac::ArmorSlot;
use nethacked_data::WornMask;
use nethacked_types::Skill;

use super::HitData;
use crate::weapon::Target;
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

    /// Bare hands, not on a shade, and the blessed gloves or the silver rings
    /// on them: each of two hits has only its own hand's ring.
    // C: uhitm.c hmon_hitmon_barehands
    pub(super) fn hmon_hitmon_barehands(&mut self, hmd: &mut HitData, mon: &Target) {
        if !mon.shade {
            hmd.dmg = self.rnd(if self.martial_bonus() { 4 } else { 2 }) as i32;
            hmd.use_weapon_skill = true;
            hmd.train_weapon_skill = hmd.dmg > 1;
        }
        let armask = match (self.worn.uarmg.is_some(), hmd.twohits) {
            (true, _) => WornMask::W_ARMG,
            (_, 0) => WornMask::W_RINGR | WornMask::W_RINGL,
            (_, 1) => WornMask::W_RINGR,
            _ => WornMask::W_RINGL,
        };
        let (bonus, silverhit) = self.special_dmgval(self.player_id, mon.id, armask);
        hmd.dmg += bonus;
        hmd.barehand_silver_rings = silverhit.intersects(WornMask::W_RINGR | WornMask::W_RINGL);
        hmd.silvermsg |= hmd.barehand_silver_rings;
    }
}
