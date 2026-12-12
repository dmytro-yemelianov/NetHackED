//! The object and type predicates object generation reads (C `obj.h`,
//! `objclass.h`).

use nethacked_data::{item_skill_id, objclass_of, ItemKindId as K, Material, Prop};
use nethacked_types::{ItemClass, Skill};

use crate::weapon::is_weptool;
use crate::world::SimulationWorld;

/// C `Is_pudding(o)`.
// C: obj.h Is_pudding
pub(super) fn is_pudding(otyp: Option<K>) -> bool {
    matches!(
        otyp,
        Some(
            K::GLOB_OF_GRAY_OOZE
                | K::GLOB_OF_BROWN_PUDDING
                | K::GLOB_OF_GREEN_SLIME
                | K::GLOB_OF_BLACK_PUDDING
        )
    )
}

/// C `is_multigen(otmp)`: ammunition, darts and shuriken come in stacks. The
/// same skills make C's `is_poisonable`.
// C: obj.h is_multigen
pub(super) fn is_multigen(class: ItemClass, otyp: Option<K>) -> bool {
    class == ItemClass::Weapon
        && matches!(
            otyp.and_then(item_skill_id),
            Some((
                Skill::Bow | Skill::Sling | Skill::Crossbow | Skill::Dart | Skill::Shuriken,
                true
            ))
        )
}

/// C `Is_candle(otmp)`.
// C: obj.h Is_candle
fn is_candle(otyp: K) -> bool {
    matches!(otyp, K::TALLOW_CANDLE | K::WAX_CANDLE)
}

/// Which erosions a type can get, from its material in this game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Damageable {
    /// C `is_flammable || is_rustprone || is_crackable` (`oeroded`).
    pub(super) first: bool,
    /// C `is_rottable || is_corrodeable` (`oeroded2`).
    pub(super) second: bool,
}

impl SimulationWorld {
    /// C `erosion_matters(obj)`.
    // C: objnam.c erosion_matters
    pub(super) fn erosion_matters(&self, class: ItemClass, otyp: Option<K>) -> bool {
        match class {
            ItemClass::Tool => is_weptool(class, otyp.and_then(item_skill_id)),
            ItemClass::Weapon | ItemClass::Armor | ItemClass::Ball | ItemClass::Chain => true,
            _ => false,
        }
    }

    /// C `is_flammable`, `is_rustprone`, `is_crackable`, `is_rottable` and
    /// `is_corrodeable` of a type. A pack's item has no material: nothing
    /// damages it.
    // C: mkobj.c is_flammable
    // C: mkobj.c is_rottable
    // C: objclass.h is_rustprone
    // C: objclass.h is_crackable
    // C: objclass.h is_corrodeable
    pub(super) fn damageable(&self, class: ItemClass, otyp: Option<K>) -> Damageable {
        let Some(otyp) = otyp else {
            return Damageable {
                first: false,
                second: false,
            };
        };
        let omat = self.oc_material(otyp);
        let organic = omat <= Material::Wood && omat != Material::Liquid;
        let oprop = self.ruleset.item_by_id(otyp).and_then(|d| d.oprop);
        let fireproof = is_candle(otyp) || oprop == Some(Prop::FireRes) || otyp == K::WAN_FIRE;
        let flammable = !fireproof && (organic || omat == Material::Plastic);
        let crackable = omat == Material::Glass && class == ItemClass::Armor;
        Damageable {
            first: flammable || omat == Material::Iron || crackable,
            second: organic
                || omat == Material::DragonHide
                || matches!(omat, Material::Copper | Material::Iron),
        }
    }

    /// C `objects[otyp].oc_charged`; a pack's own ring is not charged.
    pub(super) fn oc_charged(&self, otyp: Option<K>) -> bool {
        otyp.is_some_and(|o| objclass_of(o).charged)
    }
}
