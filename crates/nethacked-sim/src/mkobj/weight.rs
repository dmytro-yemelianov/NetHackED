//! An object's weight (C `weight`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSize};
use nethacked_types::{Buc, ItemClass};

use super::kinds::is_pudding;
use crate::actions::equipment::resolve_item_def;
use crate::world::SimulationWorld;

/// C `msize` (monflag.h `MZ_TINY`..`MZ_GIGANTIC`).
// C: monflag.h MZ_GIGANTIC
pub(crate) fn msize(size: MonsterSize) -> u32 {
    match size {
        MonsterSize::Tiny => 0,
        MonsterSize::Small => 1,
        MonsterSize::Medium => 2,
        MonsterSize::Large => 3,
        MonsterSize::Huge => 4,
        MonsterSize::Gigantic => 7,
    }
}

impl SimulationWorld {
    /// C `weight(obj)`, the object's `owt`: the stack, and for a container
    /// or a statue its contents too.
    // C: mkobj.c weight
    pub fn weight(&self, id: ItemId) -> u32 {
        let Some(item) = self.arena.items.get(id) else {
            return 0;
        };
        let own = self.own_weight(id);
        if !item.is_container && self.otyp(id) != Some(K::STATUE) {
            return own;
        }
        let contents = self.arena.items.iter().filter_map(|(child, record)| {
            (record.location == ItemLocation::InContainer(id)).then_some(child)
        });
        let cwt: u32 = contents.map(|child| self.weight(child)).sum();
        let cwt = match item.buc {
            _ if !item.is_bag_of_holding => cwt,
            Buc::Cursed => cwt * 2,
            Buc::Blessed => cwt.div_ceil(4),
            Buc::Uncursed => cwt.div_ceil(2),
        };
        own + cwt
    }

    /// Writes the record's weight: C `otmp->owt = weight(otmp)`, without the
    /// contents.
    pub(crate) fn set_own_weight(&mut self, id: ItemId) {
        self.arena.items[id].weight = self.own_weight(id);
    }

    /// C `weight(obj)` without a container's or a statue's contents.
    // C: mkobj.c weight
    fn own_weight(&self, id: ItemId) -> u32 {
        let item = &self.arena.items[id];
        let otyp = self.otyp(id);
        let wt = resolve_item_def(item, &self.ruleset).map_or(item.weight, |d| d.weight);
        let monster = self.corpsenm(id).map(|m| &self.ruleset.monsters[m]);
        match (otyp, monster) {
            // a glob's weight is its size, and an iron ball may be heavier
            _ if is_pudding(otyp) || otyp == Some(K::HEAVY_IRON_BALL) => item.weight,
            (Some(K::STATUE), Some(m)) => {
                let minwt = (2 * msize(m.size) + 1) * 100;
                (3 * m.body_weight / 2).max(minwt) * item.quantity
            }
            (Some(K::CORPSE), Some(m)) => {
                let long_wt = item.quantity.saturating_mul(m.body_weight);
                let wt = long_wt.min(i32::MAX as u32);
                if item.obj.oeaten > 0 {
                    self.eaten_stat(wt, id)
                } else {
                    wt
                }
            }
            _ if item.class == ItemClass::Food && item.obj.oeaten > 0 => {
                self.eaten_stat(item.quantity * wt, id)
            }
            _ if item.class == ItemClass::Coin => ((item.quantity + 50) / 100).max(1),
            (Some(K::CANDELABRUM_OF_INVOCATION), _) if item.enchantment > 0 => {
                let candle = self.ruleset.item_by_id(K::TALLOW_CANDLE);
                wt + item.enchantment as u32 * candle.map_or(0, |d| d.weight)
            }
            _ if wt == 0 => item.quantity.div_ceil(2),
            _ => wt.saturating_mul(item.quantity),
        }
    }

    /// C `obj_nutrition(otmp)`: the nutrition of an untouched food.
    // C: eat.c obj_nutrition
    pub(crate) fn obj_nutrition(&self, id: ItemId) -> u32 {
        let item = &self.arena.items[id];
        let otyp = self.otyp(id);
        match self.corpsenm(id) {
            Some(m) if otyp == Some(K::CORPSE) => self.ruleset.monsters[m].corpse_nutrition,
            _ if is_pudding(otyp) => item.weight,
            _ => resolve_item_def(item, &self.ruleset).map_or(0, |d| d.nutrition),
        }
    }

    /// C `eaten_stat(base, obj)`: `base` scaled by what is left of a partly
    /// eaten food, at least 1.
    // C: eat.c eaten_stat
    pub(crate) fn eaten_stat(&self, base: u32, id: ItemId) -> u32 {
        let full = u64::from(self.obj_nutrition(id));
        let left = u64::from(self.arena.items[id].obj.oeaten).min(full);
        let part = (u64::from(base) * left).checked_div(full).unwrap_or(0);
        part.max(1) as u32
    }
}
