//! C's skill rules (`weapon.c`) over the hero's [`SkillTree`].

use nethacked_types::{Skill, SkillClass, SkillLevel, SkillTree};

/// C `enum skill_levels` by value.
const LEVELS: [SkillLevel; 7] = [
    SkillLevel::Restricted,
    SkillLevel::Unskilled,
    SkillLevel::Basic,
    SkillLevel::Skilled,
    SkillLevel::Expert,
    SkillLevel::Master,
    SkillLevel::GrandMaster,
];

/// C `practice_needed_to_advance(level)` (skills.h:106): `level * level * 20`.
pub const fn practice_needed_to_advance(level: SkillLevel) -> u16 {
    let l = level as u16;
    l * l * 20
}

/// The level after `level` (C `P_SKILL(skill)++`); Grand Master stays.
pub fn next_level(level: SkillLevel) -> SkillLevel {
    LEVELS[(level as usize + 1).min(LEVELS.len() - 1)]
}

/// The level before `level` (C `P_SKILL(skill) - 1`); Restricted stays.
pub fn prev_level(level: SkillLevel) -> SkillLevel {
    LEVELS[(level as usize).saturating_sub(1)]
}

/// The number of slots advancing `skill` takes.
// C: weapon.c slots_required
pub fn slots_required(tree: &SkillTree, skill: Skill) -> u8 {
    let tmp = tree.level(skill) as u8;
    if skill <= Skill::LAST_WEAPON || skill == Skill::TwoWeaponCombat {
        return tmp;
    }
    // C `(tmp + 1) / 2`
    tmp.div_ceil(2)
}

/// Whether `skill` is below its maximum and the hero has not advanced
/// `P_SKILL_LIMIT` times.
fn below_limits(tree: &SkillTree, skill: Skill) -> bool {
    !(tree.restricted(skill)
        || tree.level(skill) >= tree.max_level(skill)
        || tree.record.len() >= Skill::SKILL_LIMIT as usize)
}

/// Whether `skill` has had the practice its next level needs.
fn practised(tree: &SkillTree, skill: Skill) -> bool {
    tree.practice(skill) >= practice_needed_to_advance(tree.level(skill))
}

/// Whether `skill` can be advanced now (C `can_advance(skill, FALSE)`; the
/// `speedy` advance is wizard mode's, which the engine does not have).
// C: weapon.c can_advance
pub fn can_advance(tree: &SkillTree, skill: Skill) -> bool {
    below_limits(tree, skill)
        && practised(tree, skill)
        && tree.available_slots >= slots_required(tree, skill)
}

/// Whether `skill` could be advanced with more slots.
// C: weapon.c could_advance
pub fn could_advance(tree: &SkillTree, skill: Skill) -> bool {
    below_limits(tree, skill) && practised(tree, skill)
}

/// Whether `skill` is at its maximum with the practice for one more level.
// C: weapon.c peaked_skill
pub fn peaked_skill(tree: &SkillTree, skill: Skill) -> bool {
    !tree.restricted(skill) && tree.level(skill) >= tree.max_level(skill) && practised(tree, skill)
}

/// What `weapon_hit_bonus` and `weapon_dam_bonus` read besides the skills.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BonusContext {
    /// C `u.twoweap`.
    pub twoweap: bool,
    /// The weapon is `uwep` or `uswapwep`.
    pub wielded: bool,
    /// C `martial_bonus()`: a Samurai or a Monk.
    pub martial: bool,
    /// C `u.usteed`.
    pub riding: bool,
}

/// C's `type`: two-weapon combat for a wielded weapon while two-weaponing.
fn bonus_type(wep_type: Option<Skill>, ctx: BonusContext) -> Option<Skill> {
    if ctx.twoweap && ctx.wielded {
        Some(Skill::TwoWeaponCombat)
    } else {
        wep_type
    }
}

/// C `P_SKILL(type)`, with `P_NONE` restricted.
fn level_of(tree: &SkillTree, skill: Option<Skill>) -> SkillLevel {
    skill.map_or(SkillLevel::Restricted, |s| tree.level(s))
}

/// The two-weapon level: the lower of two-weapon combat and the weapon's skill.
fn two_weapon_level(tree: &SkillTree, wep_type: Option<Skill>) -> SkillLevel {
    tree.level(Skill::TwoWeaponCombat)
        .min(level_of(tree, wep_type))
}

/// The to-hit bonus of the hero's skill with `wep_type` (C `weapon_type`;
/// `Some(BareHanded)` for bare hands, `None` for `P_NONE`). Not modelled:
/// `impossible()` for a level above Expert in a weapon skill (none: a C
/// sanity check no state reaches).
// C: weapon.c weapon_hit_bonus
pub fn weapon_hit_bonus(tree: &SkillTree, wep_type: Option<Skill>, ctx: BonusContext) -> i32 {
    use SkillLevel::*;
    let ty = bonus_type(wep_type, ctx);
    let mut bonus = match ty {
        None => 0,
        Some(t) if t <= Skill::LAST_WEAPON => match tree.level(t) {
            Basic => 0,
            Skilled => 2,
            Expert => 3,
            _ => -4,
        },
        Some(Skill::TwoWeaponCombat) => match two_weapon_level(tree, wep_type) {
            Basic => -7,
            Skilled => -5,
            Expert => -3,
            _ => -9,
        },
        Some(Skill::BareHanded) => {
            let b = (tree.level(Skill::BareHanded) as i32).max(Unskilled as i32) - 1;
            ((b + 2) * if ctx.martial { 2 } else { 1 }) / 2
        }
        Some(_) => 0,
    };
    if ctx.riding {
        bonus += match tree.level(Skill::Riding) {
            Restricted | Unskilled => -2,
            Basic => -1,
            _ => 0,
        };
        if ctx.twoweap {
            bonus -= 2;
        }
    }
    bonus
}

/// The damage bonus of the hero's skill with `wep_type` (as
/// [`weapon_hit_bonus`]).
// C: weapon.c weapon_dam_bonus
pub fn weapon_dam_bonus(tree: &SkillTree, wep_type: Option<Skill>, ctx: BonusContext) -> i32 {
    use SkillLevel::*;
    let ty = bonus_type(wep_type, ctx);
    let mut bonus = match ty {
        None => 0,
        Some(t) if t <= Skill::LAST_WEAPON => match tree.level(t) {
            Basic => 0,
            Skilled => 1,
            Expert => 2,
            _ => -2,
        },
        Some(Skill::TwoWeaponCombat) => match two_weapon_level(tree, wep_type) {
            Basic => -1,
            Skilled => 0,
            Expert => 1,
            _ => -3,
        },
        Some(Skill::BareHanded) => {
            let b = (tree.level(Skill::BareHanded) as i32).max(Unskilled as i32) - 1;
            ((b + 1) * if ctx.martial { 3 } else { 1 }) / 2
        }
        Some(_) => 0,
    };
    if ctx.riding && ty != Some(Skill::TwoWeaponCombat) {
        bonus += match tree.level(Skill::Riding) {
            Skilled => 1,
            Expert => 2,
            _ => 0,
        };
    }
    bonus
}

pub fn skill_to_hit_bonus(level: SkillLevel) -> i32 {
    match level {
        SkillLevel::Restricted | SkillLevel::Unskilled => -4,
        SkillLevel::Basic => 0,
        SkillLevel::Skilled => 2,
        SkillLevel::Expert | SkillLevel::Master | SkillLevel::GrandMaster => 3,
    }
}

pub fn skill_damage_bonus(level: SkillLevel) -> i32 {
    match level {
        SkillLevel::Restricted | SkillLevel::Unskilled => -2,
        SkillLevel::Basic => 0,
        SkillLevel::Skilled => 1,
        SkillLevel::Expert | SkillLevel::Master | SkillLevel::GrandMaster => 2,
    }
}

pub fn enhance_skill(tree: &mut SkillTree, skill: SkillClass) -> Result<(), &'static str> {
    let current = tree
        .skills
        .get(&skill)
        .copied()
        .unwrap_or(SkillLevel::Unskilled);

    if tree.available_slots == 0 {
        return Err("No skill slots available");
    }

    let next = match current {
        SkillLevel::Restricted | SkillLevel::Unskilled => SkillLevel::Basic,
        SkillLevel::Basic => SkillLevel::Skilled,
        SkillLevel::Skilled => SkillLevel::Expert,
        SkillLevel::Expert | SkillLevel::Master | SkillLevel::GrandMaster => {
            return Err("Skill is already at maximum level")
        }
    };

    tree.available_slots -= 1;
    tree.skills.insert(skill, next);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_hands_follow_c_tables() {
        // weapon.c:1603-1610 and :1698-1705: the b.h. and m.a. columns.
        let hit = [(1, 0), (1, 3), (2, 4), (2, 5), (3, 6), (3, 7)];
        let dam = [(0, 0), (1, 3), (1, 4), (2, 6), (2, 7), (3, 9)];
        for (i, level) in LEVELS[1..].iter().enumerate() {
            let mut tree = SkillTree::default();
            tree.skills.insert(Skill::BareHanded, *level);
            let at = |martial| BonusContext {
                martial,
                ..Default::default()
            };
            let hands = Some(Skill::BareHanded);
            assert_eq!(weapon_hit_bonus(&tree, hands, at(false)), hit[i].0);
            assert_eq!(weapon_dam_bonus(&tree, hands, at(false)), dam[i].0);
            if i > 0 {
                assert_eq!(weapon_hit_bonus(&tree, hands, at(true)), hit[i].1);
                assert_eq!(weapon_dam_bonus(&tree, hands, at(true)), dam[i].1);
            }
        }
    }
}
