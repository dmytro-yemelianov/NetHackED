//! Weapon skills (C `weapon.c`): the starting skills and the level-up slots.

use nethacked_data::starting_skills as default_skills;
use nethacked_types::Skill;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The hero's starting skills, once her starting inventory exists.
    // C: weapon.c skill_init
    pub(crate) fn skill_init(&mut self) {
        let Some(role) = self.role_id else {
            return;
        };
        self.hero.skills.skills = self
            .ruleset
            .role(role)
            .map(|r| r.skills.iter().copied().collect())
            .unwrap_or_else(|| default_skills(role).into_iter().collect());
    }

    /// The weapon skill slots gained or lost between experience levels.
    // C: weapon.c add_weapon_skill / lose_weapon_skill (slots only)
    pub(crate) fn adjust_weapon_slots(&mut self, old: u32, new: u32) {
        let slots = &mut self.hero.skills.available_slots;
        if old > 0 && new > old {
            *slots = slots.saturating_add((new - old) as u8);
        } else if new < old {
            *slots = slots.saturating_sub((old - new) as u8);
        }
    }

    /// `#enhance`: advance `skill`. Not yet: no time passes.
    // C: weapon.c enhance_weapon_skill
    pub(crate) fn enhance(&mut self, _skill: Skill) -> Vec<GameEvent> {
        self.not_yet()
    }
}
