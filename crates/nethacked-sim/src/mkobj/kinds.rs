//! The object and type predicates object generation reads (C `obj.h`,
//! `objclass.h`).

use nethacked_data::{item_skill_id, objclass_of, ItemKindId as K};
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

/// The classes whose C types all merge (`oc_merge`), but for the meat ring.
const STACKS: [ItemClass; 6] = [
    ItemClass::Food,
    ItemClass::Potion,
    ItemClass::Scroll,
    ItemClass::Gem,
    ItemClass::Coin,
    ItemClass::Venom,
];

/// C `objects[otyp].oc_merge`: whether objects of the type make a stack. A
/// pack's own item has none: it follows its class.
pub(super) fn oc_merge(class: ItemClass, otyp: Option<K>) -> bool {
    otyp.map_or(STACKS.contains(&class), |o| objclass_of(o).merge)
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

    /// C `objects[otyp].oc_charged`; a pack's own ring is not charged.
    pub(super) fn oc_charged(&self, otyp: Option<K>) -> bool {
        otyp.is_some_and(|o| objclass_of(o).charged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_data::{objclass, ObjIdx};

    // C: objects.h, the `mrg` bit
    #[test]
    fn a_class_stacks_where_all_its_c_types_do() {
        let ring = K::MEAT_RING.obj_index();
        for idx in ObjIdx::all().filter(|&i| i != ring) {
            let c = objclass(idx);
            if STACKS.contains(&c.class) {
                assert!(c.merge, "{idx:?} of {:?}", c.class);
            }
        }
        let loose = |class| ObjIdx::all().any(|i| objclass(i).class == class && !objclass(i).merge);
        for idx in ObjIdx::all().filter(|&i| i != ring) {
            let class = objclass(idx).class;
            assert!(STACKS.contains(&class) || loose(class), "{class:?}");
        }
    }
}
