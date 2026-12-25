//! Weapon skills (C `weapon.c`): the starting skills, practice, the
//! level-up slots, `#enhance` and the skill bonuses of a hit.

use nethacked_core::skills::{
    can_advance, next_level, practice_needed_to_advance, prev_level, slots_required,
    weapon_dam_bonus, weapon_hit_bonus, BonusContext,
};
use nethacked_data::{role_skill_max, RoleId};
use nethacked_i18n::Messages;
use nethacked_types::{Skill, SkillLevel};

use crate::events::GameEvent;
use crate::weapon::{is_ammo, weapon_type, WeaponObj};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The hero's starting skills over her starting inventory: Basic in each
    /// carried weapon but ammunition, the role's spell schools, then every
    /// skill of the role's table at least Unskilled with its maximum, and at
    /// least Basic to be had in the school of the role's special spell.
    // C: weapon.c skill_init, u_init.c skills_for_role
    pub(crate) fn skill_init(&mut self) {
        let Some(role) = self.role_id else {
            return;
        };
        // initialize skill array; by default, everything is restricted
        let tree = &mut self.hero.skills;
        tree.skills.clear();
        tree.max.clear();
        tree.advance.clear();
        // Set skill for all weapons in inventory to be basic
        for id in self.invent() {
            let Some(obj) = self.weapon_obj(id) else {
                continue;
            };
            // don't give skill just because of carried ammo
            if is_ammo(obj.class, obj.skill) {
                continue;
            }
            if let Some(skill) = weapon_type(Some(&obj)) {
                self.hero.skills.skills.insert(skill, SkillLevel::Basic);
            }
        }
        self.skill_init_role(role);
        self.skill_init_advance();
        // each role has a special spell; allow at least basic for its type
        let special = self
            .role_spells()
            .spelspec
            .and_then(|s| self.spell_skilltype(s));
        if let Some(school) = special {
            self.unrestrict_weapon_skill(school as i32, &mut Vec::new());
        }
        self.skill_based_spellbook_id();
    }

    /// C `unrestrict_weapon_skill(skill)`: a restricted skill can be learned to Basic; 0 is
    /// `P_NONE`.
    // C: weapon.c unrestrict_weapon_skill
    #[allow(clippy::ptr_arg)] // the signature of its callers' cards
    pub(crate) fn unrestrict_weapon_skill(&mut self, skill: i32, _events: &mut Vec<GameEvent>) {
        let Some(skill) = Skill::ALL.into_iter().find(|s| *s as i32 == skill) else {
            return;
        };
        let tree = &mut self.hero.skills;
        if tree.restricted(skill) {
            tree.skills.insert(skill, SkillLevel::Unskilled);
            tree.max.insert(skill, SkillLevel::Basic);
            tree.advance.insert(skill, 0);
        }
    }

    /// `skill_init`'s spell schools, the role's maximums and its riders.
    fn skill_init_role(&mut self, role: RoleId) {
        let tree = &mut self.hero.skills;
        // set skills for magic
        match role {
            RoleId::Healer | RoleId::Monk => {
                tree.skills.insert(Skill::HealingSpell, SkillLevel::Basic);
            }
            RoleId::Priest => {
                tree.skills.insert(Skill::ClericSpell, SkillLevel::Basic);
            }
            RoleId::Wizard => {
                tree.skills.insert(Skill::AttackSpell, SkillLevel::Basic);
                tree.skills
                    .insert(Skill::EnchantmentSpell, SkillLevel::Basic);
            }
            _ => {}
        }
        // walk through array to set skill maximums
        for skill in Skill::ALL {
            let skmax = role_skill_max(role, skill);
            if skmax == SkillLevel::Restricted {
                continue;
            }
            tree.max.insert(skill, skmax);
            if tree.restricted(skill) {
                tree.skills.insert(skill, SkillLevel::Unskilled);
            }
        }
        // High potential fighters already know how to use their hands.
        if tree.max_level(Skill::BareHanded) > SkillLevel::Expert {
            tree.skills.insert(Skill::BareHanded, SkillLevel::Basic);
        }
        // Roles that start with a horse know how to ride it: C's
        // `urole.petnum == PM_PONY` is the Knight's alone (role.c:209).
        if role == RoleId::Knight {
            tree.skills.insert(Skill::Riding, SkillLevel::Basic);
        }
    }

    /// `skill_init`'s last pass: no level above its maximum, and the
    /// practice of the level already reached. Not modelled: the
    /// `impossible()` line for a level above its maximum (none: a C sanity
    /// check; the maximum is still raised).
    fn skill_init_advance(&mut self) {
        let tree = &mut self.hero.skills;
        for skill in Skill::ALL {
            if tree.restricted(skill) {
                continue;
            }
            let level = tree.level(skill);
            if tree.max_level(skill) < level {
                tree.max.insert(skill, level);
            }
            let practice = practice_needed_to_advance(prev_level(level));
            tree.advance.insert(skill, practice);
        }
    }

    /// Practice `skill` by `degree` (`None` is C's `P_NONE`).
    // C: weapon.c use_skill
    pub(crate) fn use_skill(
        &mut self,
        skill: Option<Skill>,
        degree: u16,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(skill) = skill.filter(|s| !self.hero.skills.restricted(*s)) else {
            return;
        };
        let advance_before = can_advance(&self.hero.skills, skill);
        let practice = self.hero.skills.advance.entry(skill).or_default();
        *practice = practice.saturating_add(degree);
        if !advance_before && can_advance(&self.hero.skills, skill) {
            self.give_may_advance_msg(Some(skill), events);
        }
    }

    // C: weapon.c give_may_advance_msg
    fn give_may_advance_msg(&mut self, skill: Option<Skill>, events: &mut Vec<GameEvent>) {
        say(events, &Messages::may_advance(skill, self.locale));
        self.handle_tip_enhance(events);
    }

    /// The `#enhance` tip, once (C's `tips` option is on).
    // C: hack.c handle_tip (TIP_ENHANCE)
    fn handle_tip_enhance(&mut self, events: &mut Vec<GameEvent>) {
        if !self.hero.skills.enhance_tip {
            self.hero.skills.enhance_tip = true;
            say(events, Messages::enhance_tip(self.locale));
        }
    }

    /// The weapon skill slots gained or lost between experience levels
    /// (C `adjabil`'s tail). Returns `add_weapon_skill`'s line, if any.
    pub(crate) fn adjust_weapon_slots(&mut self, old: u32, new: u32) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if old > 0 {
            if new > old {
                self.add_weapon_skill(new - old, &mut events);
            } else {
                self.lose_weapon_skill(old - new);
            }
        }
        events
    }

    /// Gain `n` skill slots; say so if a skill can now be advanced.
    // C: weapon.c add_weapon_skill
    pub(crate) fn add_weapon_skill(&mut self, n: u32, events: &mut Vec<GameEvent>) {
        let advanceable = |w: &Self| {
            let tree = &w.hero.skills;
            Skill::ALL.iter().filter(|&&s| can_advance(tree, s)).count()
        };
        let before = advanceable(self);
        let slots = &mut self.hero.skills.available_slots;
        *slots = slots.saturating_add(n.min(u32::from(u8::MAX)) as u8);
        if before < advanceable(self) {
            self.give_may_advance_msg(None, events);
        }
    }

    /// Lose `n` skill slots: first the unused ones, then the last advance.
    // C: weapon.c lose_weapon_skill
    pub(crate) fn lose_weapon_skill(&mut self, n: u32) {
        let tree = &mut self.hero.skills;
        for _ in 0..n {
            // deduct first from unused slots then from last placed one, if any
            if tree.available_slots > 0 {
                tree.available_slots -= 1;
            } else if let Some(skill) = tree.record.pop() {
                // not modelled: C's panic for a skill at or below Unskilled
                // (none: a C sanity check no record reaches)
                tree.skills.insert(skill, prev_level(tree.level(skill)));
                // Lost skill might have taken more than one slot; refund rest.
                tree.available_slots = slots_required(tree, skill).saturating_sub(1);
            }
        }
    }

    /// `#enhance`: advance `skill`, the row picked in C's menu, which offers
    /// only the skills `can_advance` allows. No time passes. The menu
    /// itself (its legend, rows and prompts) is the agent's. Not modelled:
    /// wizard mode's "Advance skills without practice?" (`speedy`; none:
    /// the engine has no wizard mode).
    // C: weapon.c enhance_weapon_skill
    pub(crate) fn enhance(&mut self, skill: Skill) -> Vec<GameEvent> {
        let mut events = Vec::new();
        // player knows about #enhance, don't show tip anymore
        self.hero.skills.enhance_tip = true;
        if !can_advance(&self.hero.skills, skill) {
            return events;
        }
        self.skill_advance(skill, &mut events);
        // check for more skills able to advance
        if Skill::ALL
            .iter()
            .any(|&s| can_advance(&self.hero.skills, s))
        {
            say(&mut events, Messages::could_be_more_dangerous(self.locale));
        }
        events
    }

    /// Spend the slots and raise `skill` one level.
    // C: weapon.c skill_advance
    fn skill_advance(&mut self, skill: Skill, events: &mut Vec<GameEvent>) {
        let tree = &mut self.hero.skills;
        tree.available_slots = tree
            .available_slots
            .saturating_sub(slots_required(tree, skill));
        let level = next_level(tree.level(skill));
        tree.skills.insert(skill, level);
        tree.record.push(skill);
        // subtly change the advance message to indicate no more advancement
        let most = level >= tree.max_level(skill);
        let name = Messages::skill_name(skill, self.martial_bonus(), self.locale);
        say(events, &Messages::skill_advanced(most, name, self.locale));
        if (Skill::AttackSpell..=Skill::MatterSpell).contains(&skill) {
            self.skill_based_spellbook_id();
        }
    }

    /// C `martial_bonus()`: a Samurai or a Monk.
    pub(crate) fn martial_bonus(&self) -> bool {
        matches!(self.role_id, Some(RoleId::Samurai | RoleId::Monk))
    }

    /// What the skill bonuses of `weapon` read besides the skills: C's
    /// `u.twoweap && (weapon == uwep || weapon == uswapwep)`.
    fn bonus_context(&self, weapon: Option<&WeaponObj>) -> BonusContext {
        let wielded = |w: &WeaponObj| [self.uwep(), self.uswapwep()].contains(&Some(w.id));
        BonusContext {
            twoweap: self.worn().twoweap(),
            wielded: weapon.is_some_and(wielded),
            martial: self.martial_bonus(),
            riding: self.hero.mount.is_some(),
        }
    }

    /// The skill's to-hit bonus with `weapon` (`None`: bare hands).
    // C: weapon.c weapon_hit_bonus
    pub(crate) fn weapon_hit_bonus(&self, weapon: Option<&WeaponObj>) -> i32 {
        let ctx = self.bonus_context(weapon);
        weapon_hit_bonus(&self.hero.skills, weapon_type(weapon), ctx)
    }

    /// The skill's damage bonus with `weapon` (`None`: bare hands).
    // C: weapon.c weapon_dam_bonus
    pub(crate) fn weapon_dam_bonus(&self, weapon: Option<&WeaponObj>) -> i32 {
        let ctx = self.bonus_context(weapon);
        weapon_dam_bonus(&self.hero.skills, weapon_type(weapon), ctx)
    }

    /// The skill of the wielded weapon, or bare hands; two-weapon combat
    /// while two-weaponing.
    // C: weapon.c uwep_skill_type
    pub(crate) fn uwep_skill_type(&self) -> Option<Skill> {
        if self.worn().twoweap() {
            return Some(Skill::TwoWeaponCombat);
        }
        let uwep = self.uwep().and_then(|id| self.weapon_obj(id));
        weapon_type(uwep.as_ref())
    }
}
