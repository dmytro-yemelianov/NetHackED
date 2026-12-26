//! A lance from the saddle (C uhitm.c `joust`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::unsolid;
use nethacked_types::{Skill, SkillLevel};

use super::{HitData, Hmon};
use crate::weapon::{weapon_type, WeaponObj};
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `joust(mon, obj)`: 0 no joust, 1 a joust, -1 one that breaks the lance.
    // C: uhitm.c joust
    pub(crate) fn joust(&mut self, mon: ActorId, obj: &WeaponObj) -> i32 {
        if self.fumbling() || self.stunned() {
            return 0;
        }
        let twoweap = self.worn().twoweap();
        // lance must be wielded in order to joust
        let second = twoweap && self.worn.uswapwep == Some(obj.id);
        if self.uwep() != Some(obj.id) && !second {
            return 0;
        }
        if self.plight.utrap != 0 {
            return 0; // not enough room to maneuver
        }
        let lance = weapon_type(Some(obj)).map(|s| self.hero.skills.level(s));
        let mut rating = lance.map_or(0, skill_rating);
        if twoweap {
            // use worse of lance and two-weapon skills
            let two = self.hero.skills.level(Skill::TwoWeaponCombat);
            rating = rating.min(skill_rating(two));
        }
        // odds to joust are expert:80%, skilled:60%, basic:40%, unskilled:20%
        let joust_dieroll = self.rn2(5);
        if joust_dieroll >= rating.max(1) {
            return 0;
        }
        let breaks = joust_dieroll == 0
            && self.rnl(50) == 49
            && !self.mdat(mon).is_some_and(unsolid)
            && !self.obj_resists(obj.id, 0, 100);
        if breaks {
            -1
        } else {
            1
        }
    }

    /// The joust of `hmon_hitmon_weapon_melee`.
    // C: part of uhitm.c hmon_hitmon_weapon_melee
    pub(super) fn hmon_jousts(&mut self, hmd: &mut HitData, obj: &WeaponObj, mon: ActorId) {
        let lance = weapon_type(Some(obj)) == Some(Skill::Lance);
        if self.usteed().is_some()
            && hmd.thrown == Hmon::Melee
            && hmd.dmg > 0
            && lance
            && self.plight.ustuck != Some(mon)
        {
            hmd.jousting = self.joust(mon, obj);
            // exercise skill even for minimal damage hits
            hmd.train_weapon_skill |= hmd.jousting != 0;
        }
    }
}

/// C `P_SKILL` as its number.
fn skill_rating(level: SkillLevel) -> u32 {
    match level {
        SkillLevel::Restricted => 0,
        SkillLevel::Unskilled => 1,
        SkillLevel::Basic => 2,
        SkillLevel::Skilled => 3,
        _ => 4,
    }
}
