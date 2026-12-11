//! The hero's weapon skills (C `u.weapon_skills`, `include/skills.h`).

use serde::{Deserialize, Serialize};

use crate::{Skill, SkillLevel};

/// The old seven-skill enum, now C's skill list; its spellings are kept.
pub type SkillClass = Skill;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillTree {
    pub skills: std::collections::HashMap<SkillClass, SkillLevel>,
    pub available_slots: u8,
}
