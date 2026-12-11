//! The hero's weapon skills (C `u.weapon_skills`, `include/skills.h`).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::{Skill, SkillLevel};

/// The old seven-skill enum, now C's skill list; its spellings are kept.
pub type SkillClass = Skill;

/// C's skill state: `P_SKILL`, `P_MAX_SKILL`, `P_ADVANCE` of each skill,
/// `u.weapon_slots` and `u.skill_record`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillTree {
    /// C `P_SKILL`: a skill not listed is restricted.
    pub skills: HashMap<SkillClass, SkillLevel>,
    /// C `u.weapon_slots`.
    pub available_slots: u8,
    /// C `P_MAX_SKILL`: a skill not listed is restricted.
    #[serde(default)]
    pub max: BTreeMap<Skill, SkillLevel>,
    /// C `P_ADVANCE`: the practice of each skill.
    #[serde(default)]
    pub advance: BTreeMap<Skill, u16>,
    /// C `u.skill_record[0 .. u.skills_advanced]`: each advance, in order.
    #[serde(default)]
    pub record: Vec<Skill>,
    /// C `svc.context.tips & (1 << TIP_ENHANCE)`: the `#enhance` tip was
    /// shown, or the hero used `#enhance`.
    #[serde(default)]
    pub enhance_tip: bool,
}

impl SkillTree {
    /// C `P_SKILL(skill)`.
    pub fn level(&self, skill: Skill) -> SkillLevel {
        let level = self.skills.get(&skill).copied();
        level.unwrap_or(SkillLevel::Restricted)
    }

    /// C `P_MAX_SKILL(skill)`.
    pub fn max_level(&self, skill: Skill) -> SkillLevel {
        let max = self.max.get(&skill).copied();
        max.unwrap_or(SkillLevel::Restricted)
    }

    /// C `P_ADVANCE(skill)`.
    pub fn practice(&self, skill: Skill) -> u16 {
        self.advance.get(&skill).copied().unwrap_or(0)
    }

    /// C `P_RESTRICTED(skill)`.
    pub fn restricted(&self, skill: Skill) -> bool {
        self.level(skill) == SkillLevel::Restricted
    }
}
