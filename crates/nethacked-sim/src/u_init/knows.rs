//! The hero's starting knowledge (C `u_init.c` `knows_object`, `knows_class`,
//! their calls in `u_init_role` and `u_init_race`, `spell.c`
//! `skill_based_spellbook_id`) and the kit's discoveries.
//!
//! Not modelled: the pauper option (`u.uroleplay.pauper`, M8).

use nethacked_arena::ItemId;
use nethacked_data::{
    item_skill_id, objclass, ItemKindId as K, ObjIdx, RaceId, RoleId, NUM_OBJECTS,
};
use nethacked_types::{ItemClass, Skill, SkillLevel};

use crate::o_init::{class_range, japanese_item_name};
use crate::spell::spell_skilltype;
use crate::weapon::{is_ammo, is_launcher};
use crate::world::SimulationWorld;

/// The elvish objects `u_init_race` lists (u_init.c:816-826).
const ELVISH: [K; 11] = [
    K::ELVEN_SHORT_SWORD,
    K::ELVEN_ARROW,
    K::ELVEN_BOW,
    K::ELVEN_SPEAR,
    K::ELVEN_DAGGER,
    K::ELVEN_BROADSWORD,
    K::ELVEN_MITHRIL_COAT,
    K::ELVEN_LEATHER_HELM,
    K::ELVEN_SHIELD,
    K::ELVEN_BOOTS,
    K::ELVEN_CLOAK,
];

/// The dwarvish objects `u_init_race` lists (u_init.c:831-837).
const DWARVISH: [K; 7] = [
    K::DWARVISH_SPEAR,
    K::DWARVISH_SHORT_SWORD,
    K::DWARVISH_MATTOCK,
    K::DWARVISH_IRON_HELM,
    K::DWARVISH_MITHRIL_COAT,
    K::DWARVISH_CLOAK,
    K::DWARVISH_ROUNDSHIELD,
];

/// The orcish objects `u_init_race` lists (u_init.c:848-858).
const ORCISH: [K; 11] = [
    K::ORCISH_SHORT_SWORD,
    K::ORCISH_ARROW,
    K::ORCISH_BOW,
    K::ORCISH_SPEAR,
    K::ORCISH_DAGGER,
    K::ORCISH_CHAIN_MAIL,
    K::ORCISH_RING_MAIL,
    K::ORCISH_HELM,
    K::ORCISH_SHIELD,
    K::URUK_HAI_SHIELD,
    K::ORCISH_CLOAK,
];

/// `oc_skill` of the object at `idx`; `None` is `P_NONE`.
fn oc_skill(idx: ObjIdx) -> Option<Skill> {
    let (skill, _) = idx.kind().and_then(item_skill_id)?;
    Some(skill)
}

/// C `is_launcher || is_ammo || is_spear` of a weapon.
fn ranger_knows(idx: ObjIdx) -> bool {
    let skill = idx.kind().and_then(item_skill_id);
    is_launcher(ItemClass::Weapon, skill)
        || is_ammo(ItemClass::Weapon, skill)
        || matches!(skill, Some((Skill::Spear, _)))
}

impl SimulationWorld {
    /// Marks a type as known, but not yet encountered.
    // C: u_init.c knows_object
    fn knows_object(&mut self, kind: K) {
        self.discover_object(kind, true, false, false);
    }

    /// Know ordinary (non-magical) objects of a class. The exceptions can be
    /// bypassed by [`Self::knows_object`].
    // C: u_init.c knows_class
    fn knows_class(&mut self, class: ItemClass) {
        let Some((first, last)) = class_range(class) else {
            return;
        };
        for idx in (first.0..=last.0).map(ObjIdx) {
            // not flagged as magic but shouldn't be pre-discovered
            let looks_alike = [K::CORNUTHAUM, K::DUNCE_CAP, K::SMALL_SHIELD];
            if looks_alike.iter().any(|k| k.obj_index() == idx) {
                continue;
            }
            if class == ItemClass::Weapon && !self.role_knows_weapon(idx) {
                continue;
            }
            if !objclass(idx).magic {
                self.discover_object_at(idx, true, false, false);
            }
        }
    }

    /// `knows_class`'s tests of one weapon by the hero's role.
    // C: u_init.c knows_class
    fn role_knows_weapon(&self, idx: ObjIdx) -> bool {
        // C is_pole
        let skill = oc_skill(idx);
        let pole = matches!(skill, Some(Skill::Polearms | Skill::Lance));
        // arbitrary: only knights and samurai recognize polearms
        if !matches!(self.role_id, Some(RoleId::Knight | RoleId::Samurai)) && pole {
            return false;
        }
        // rangers know all launchers, ammo and spears, but not other weapons
        if self.role_is(RoleId::Ranger) && !ranger_knows(idx) {
            return false;
        }
        // rogues know daggers, regardless of racial variations
        self.role_id != Some(RoleId::Rogue) || skill == Some(Skill::Dagger)
    }

    /// The role's starting knowledge: the `knows_object` and `knows_class`
    /// calls of C `u_init_role` (u_init.c:637).
    // C: u_init.c u_init_role
    pub fn knows_role(&mut self, role: RoleId) {
        match role {
            RoleId::Archaeologist => {
                self.knows_object(K::SACK);
                self.knows_object(K::TOUCHSTONE);
            }
            RoleId::Barbarian | RoleId::Knight | RoleId::Valkyrie => {
                self.knows_class(ItemClass::Weapon); // polearms: the Knight only
                self.knows_class(ItemClass::Armor);
            }
            RoleId::Healer => self.knows_object(K::POT_FULL_HEALING),
            RoleId::Monk => {
                self.knows_class(ItemClass::Armor);
                // sufficiently martial-arts oriented item to ignore language issue
                self.knows_object(K::SHURIKEN);
            }
            RoleId::Rogue => {
                self.knows_object(K::SACK);
                self.knows_class(ItemClass::Weapon); // daggers only
            }
            RoleId::Priest => self.knows_object(K::POT_WATER),
            RoleId::Ranger => self.knows_class(ItemClass::Weapon), // bows, arrows, spears only
            RoleId::Samurai => {
                self.knows_class(ItemClass::Weapon); // all weapons
                self.knows_class(ItemClass::Armor);
                self.knows_japanese_items();
            }
            // C's cases for these three have no such call
            RoleId::Caveman | RoleId::Tourist | RoleId::Wizard => {}
        }
    }

    /// A Samurai pre-discovers the items that switch to Japanese names.
    // C: u_init.c u_init_role
    fn knows_japanese_items(&mut self) {
        let first = 18; // C MAXOCLASSES
        for idx in (first..NUM_OBJECTS).map(ObjIdx) {
            if !objclass(idx).magic && japanese_item_name(idx).is_some() {
                self.discover_object_at(idx, true, false, false);
            }
        }
    }

    /// The race's starting knowledge: the `knows_object` calls of C
    /// `u_init_race` (u_init.c:792). Humans and gnomes have none.
    // C: u_init.c u_init_race
    pub fn knows_race(&mut self) {
        let known: &[K] = match self.hero_race {
            RaceId::Human | RaceId::Gnome => &[],
            RaceId::Elf => &ELVISH,
            RaceId::Dwarf => &DWARVISH,
            RaceId::Orc => &ORCISH,
        };
        for kind in known {
            self.knows_object(*kind);
        }
    }

    /// What `ini_inv_use_obj` discovers of a kit object (u_init.c:1257-1260).
    // C: u_init.c ini_inv_use_obj
    pub fn discover_kit_object(&mut self, id: ItemId) {
        let Some(idx) = self.obj_idx(id) else {
            return;
        };
        let known = self.arena.items.get(id).is_some_and(|i| i.obj.known);
        // Make the type known if necessary
        if self.oc_descr_at(idx).is_some() && known {
            self.discover_object_at(idx, true, true, false);
        }
        if idx == K::OIL_LAMP.obj_index() {
            self.discover_object(K::POT_OIL, true, true, false);
        }
    }

    /// Wizards learn what spellbooks look like based on their skill in the
    /// spell's school.
    // C: spell.c skill_based_spellbook_id
    pub fn skill_based_spellbook_id(&mut self) {
        if self.role_id != Some(RoleId::Wizard) {
            return;
        }
        let Some((first, last)) = class_range(ItemClass::Spellbook) else {
            return;
        };
        for booktype in (first.0..=last.0).map(ObjIdx) {
            let Some(kind) = booktype.kind() else {
                continue;
            };
            let Some(skill) = spell_skilltype(kind) else {
                continue;
            };
            let known_up_to_level = match self.hero.skills.level(skill) {
                SkillLevel::Basic => 3,
                SkillLevel::Skilled => 5,
                SkillLevel::Expert | SkillLevel::Master | SkillLevel::GrandMaster => 7,
                SkillLevel::Unskilled | SkillLevel::Restricted => 1,
            };
            if objclass(booktype).level <= known_up_to_level {
                // makeknown but don't exercise Wisdom or mark as encountered
                self.discover_object_at(booktype, true, false, false);
            }
        }
    }
}
