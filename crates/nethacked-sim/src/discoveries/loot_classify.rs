//! The classification C sorts loot and the sortloot discoveries by.

use nethacked_core::ac::ArmorSlot;
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_data::{item_skill_id, ItemKindId as K, Material, ObjIdx};
use nethacked_types::{ItemClass, Skill};

use crate::mkobj::kinds::is_pudding;
use crate::world::SimulationWorld;

/// What C's `loot_classify` stores in a `Loot`: lower numbers come first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LootClass {
    /// The place of the class in the pack order.
    pub orderclass: usize,
    /// The group within the class; only a few classes have more than one.
    pub subclass: u8,
    /// 1 unseen, 2 not discovered, 3 named by the hero, 4 discovered.
    pub disco: u8,
}

impl SimulationWorld {
    /// The sort key of a type in the sortloot order: "05044 ". C makes a
    /// stand-in object of the type and classifies that, which observes it: a
    /// type the hero knew but had not met becomes encountered.
    // C: o_init.c sortloot_descr
    pub(super) fn sortloot_descr(&mut self, idx: ObjIdx) -> String {
        if !self.blind() && !self.hallucination() {
            self.discover_object_at(idx, false, true, false);
        }
        let c = self.loot_classify(idx, true);
        format!("{:02}{:02}{} ", c.orderclass, c.subclass, c.disco)
    }

    /// The classes of a type; `seen` is the object's `dknown`. C observes the
    /// object first unless the hero is blind, which is the caller's here.
    // C: part of `loot_classify` (invent.c)
    pub(crate) fn loot_classify(&self, idx: ObjIdx, seen: bool) -> LootClass {
        // not modelled: def_srt_order, used without the option sortpack (M8)
        let class = self.objects.row(idx).class;
        let discovered = self.oc_name_known_at(idx);
        let kind = (idx.index() < ObjIdx::COUNT).then(|| idx.kind()).flatten();
        let place = DEF_INV_ORDER.iter().position(|c| *c == class);
        let outside = DEF_INV_ORDER.len() + usize::from(class != ItemClass::Venom);
        let subclass = match class {
            ItemClass::Armor => self.armor_group(kind),
            ItemClass::Weapon => weapon_group(kind),
            ItemClass::Tool => tool_group(kind, seen && discovered),
            ItemClass::Food => food_group(kind),
            ItemClass::Gem => self.gem_group(idx, seen, discovered),
            _ => 1, // any non-zero would do
        };
        let disco = match seen {
            false => 1,
            true if discovered || self.oc_descr_at(idx).is_none() => 4,
            true if self.oc_uname_at(idx).is_some() => 3,
            true => 2,
        };
        LootClass {
            orderclass: 1 + place.unwrap_or(outside),
            subclass,
            disco,
        }
    }

    /// C's `armcat[]`, with its 8 for an armor that is in no slot.
    fn armor_group(&self, kind: Option<K>) -> u8 {
        let def = kind.and_then(|kind| self.ruleset.item_by_id(kind));
        match def.and_then(|def| def.armor.as_ref()).map(|a| a.slot) {
            Some(ArmorSlot::Helmet) => 1,
            Some(ArmorSlot::Gloves) => 2,
            Some(ArmorSlot::Boots) => 3,
            Some(ArmorSlot::Shield) => 4,
            Some(ArmorSlot::Cloak) => 5,
            Some(ArmorSlot::Shirt) => 6,
            Some(ArmorSlot::Suit) => 7,
            None => 8,
        }
    }

    /// Valuable gems, glass, gray stones, rocks, as far as the hero can tell:
    /// the order must not tell her which blue gem is glass.
    fn gem_group(&self, idx: ObjIdx, seen: bool, discovered: bool) -> u8 {
        let known = seen && discovered;
        match self.oc_material_at(idx) {
            Material::Gemstone if known => 3,
            Material::Glass if known => 4,
            Material::Gemstone | Material::Glass => 1 + u8::from(seen),
            _ if !seen => 5,
            _ if idx == K::ROCK.obj_index() => 8,
            _ => 6 + u8::from(discovered),
        }
    }
}

/// Ammunition, launchers, missiles, what stacks, the rest, polearms.
fn weapon_group(kind: Option<K>) -> u8 {
    let launcher = Skill::Bow..=Skill::Crossbow;
    match kind.and_then(item_skill_id) {
        Some((skill, true)) if launcher.contains(&skill) => 1,
        Some((skill, false)) if launcher.contains(&skill) => 2,
        Some((_, true)) => 3,
        Some((Skill::Spear | Skill::Dagger | Skill::Knife, false)) => 4,
        Some((Skill::Polearms | Skill::Lance, false)) => 6,
        _ => 5,
    }
}

/// Containers (an unknown bag of tricks is one), known pseudo-containers,
/// instruments (an unknown horn of plenty is one), the rest.
fn tool_group(kind: Option<K>, known: bool) -> u8 {
    match kind {
        Some(K::BAG_OF_TRICKS | K::HORN_OF_PLENTY) if known => 2,
        Some(
            K::LARGE_BOX
            | K::CHEST
            | K::ICE_BOX
            | K::SACK
            | K::OILSKIN_SACK
            | K::BAG_OF_HOLDING
            | K::BAG_OF_TRICKS,
        ) => 1,
        Some(
            K::WOODEN_FLUTE
            | K::MAGIC_FLUTE
            | K::TOOLED_HORN
            | K::FROST_HORN
            | K::FIRE_HORN
            | K::WOODEN_HARP
            | K::MAGIC_HARP
            | K::BUGLE
            | K::LEATHER_DRUM
            | K::DRUM_OF_EARTHQUAKE
            | K::HORN_OF_PLENTY,
        ) => 3,
        _ => 4,
    }
}

fn food_group(kind: Option<K>) -> u8 {
    match kind {
        Some(K::SLIME_MOLD) => 1,
        Some(K::TIN) => 3,
        Some(K::EGG) => 4,
        Some(K::CORPSE) => 5,
        glob if is_pudding(glob) => 6,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_data::CharacterConfig;

    /// The groups C gives the types the hero knows nothing of, and those she
    /// knows (invent.c:198-322).
    #[test]
    fn groups_follow_c() {
        let mut w = SimulationWorld::new_with_character(1, CharacterConfig::default());
        let group = |w: &SimulationWorld, kind: K, seen: bool| {
            let c = w.loot_classify(kind.obj_index(), seen);
            (c.orderclass, c.subclass, c.disco)
        };
        for kind in [K::RUBY, K::TOUCHSTONE, K::HORN_OF_PLENTY, K::BAG_OF_TRICKS] {
            w.set_oc_name_known(kind, false);
        }
        let glass = K::WORTHLESS_RED_GLASS;
        w.set_oc_name_known(glass, false);
        for (kind, seen, expected) in [
            (K::RUBY, false, (12, 1, 1)),
            (K::RUBY, true, (12, 2, 2)),
            (glass, false, (12, 1, 1)),
            (glass, true, (12, 2, 2)),
            (K::TOUCHSTONE, false, (12, 5, 1)),
            (K::TOUCHSTONE, true, (12, 6, 2)),
            (K::ROCK, true, (12, 8, 4)),
            (K::HORN_OF_PLENTY, true, (11, 3, 2)),
            (K::BAG_OF_TRICKS, true, (11, 1, 2)),
            (K::ICE_BOX, true, (11, 1, 4)),
            (K::TIN_OPENER, true, (11, 4, 4)),
            (K::ARROW, true, (3, 1, 4)),
            (K::SLING, true, (3, 2, 4)),
            (K::DART, true, (3, 3, 4)),
            (K::KNIFE, true, (3, 4, 4)),
            (K::RUBBER_HOSE, true, (3, 5, 4)),
            (K::HALBERD, true, (3, 6, 2)),
            (K::LANCE, true, (3, 6, 4)),
            (K::PLATE_MAIL, true, (4, 7, 4)),
            (K::T_SHIRT, true, (4, 6, 4)),
            (K::SLIME_MOLD, true, (5, 1, 4)),
            (K::FOOD_RATION, true, (5, 2, 4)),
            (K::TIN, true, (5, 3, 4)),
            (K::EGG, true, (5, 4, 4)),
            (K::CORPSE, true, (5, 5, 4)),
            (K::GLOB_OF_GRAY_OOZE, true, (5, 6, 4)),
            (K::ACID_VENOM, true, (16, 1, 2)),
        ] {
            assert_eq!(group(&w, kind, seen), expected, "{kind:?} {seen}");
        }
        for (kind, sub) in [(K::RUBY, 3), (glass, 4), (K::TOUCHSTONE, 7)] {
            w.set_oc_name_known(kind, true);
            assert_eq!(group(&w, kind, true), (12, sub, 4), "{kind:?}");
        }
        for kind in [K::HORN_OF_PLENTY, K::BAG_OF_TRICKS] {
            w.set_oc_name_known(kind, true);
            assert_eq!(group(&w, kind, true), (11, 2, 4), "{kind:?}");
        }
        w.set_oc_name_known(K::RUBY, false);
        w.set_oc_uname(K::RUBY, Some("red".into()));
        assert_eq!(group(&w, K::RUBY, true), (12, 2, 3));
    }
}
