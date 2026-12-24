//! C worn.c `wearslot`: the slots an object can fill.

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_types::ItemClass;

use super::{armor_mask, def_of, is_weptool};
use crate::mkobj::kinds::oc_merge;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `wearslot(obj)`: every `W_*` slot `obj` could be worn or wielded in.
    // C: worn.c wearslot
    pub fn wearslot(&self, obj: ItemId) -> WornMask {
        let Some(item) = self.arena.items.get(obj) else {
            return WornMask(0);
        };
        let def = def_of(&self.arena.items, &self.ruleset, obj);
        let otyp = def.and_then(|d| d.id);
        let rings = WornMask::W_RINGL | WornMask::W_RINGR;
        let weapon = WornMask::W_WEP | WornMask::W_SWAPWEP;
        match item.class {
            ItemClass::Amulet => WornMask::W_AMUL,
            ItemClass::Ring => rings,
            ItemClass::Armor => def
                .and_then(|d| d.armor.as_ref())
                .map_or(WornMask(0), |a| armor_mask(a.slot)),
            ItemClass::Weapon if oc_merge(item.class, otyp) => weapon | WornMask::W_QUIVER,
            ItemClass::Weapon => weapon,
            ItemClass::Tool => match otyp {
                Some(K::BLINDFOLD | K::TOWEL | K::LENSES) => WornMask::W_TOOL,
                Some(K::TIN_OPENER) => weapon,
                _ if is_weptool(item, def) => weapon,
                Some(K::SADDLE) => WornMask::W_SADDLE,
                _ => WornMask(0),
            },
            ItemClass::Food if otyp == Some(K::MEAT_RING) => rings,
            ItemClass::Gem => WornMask::W_QUIVER,
            ItemClass::Ball => WornMask::W_BALL,
            ItemClass::Chain => WornMask::W_CHAIN,
            _ => WornMask(0),
        }
    }
}
