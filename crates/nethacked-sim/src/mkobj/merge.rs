//! New objects of one kind make one stack (C `mergable`, `merged`), where
//! `mkobj.c` and the starting kit put objects together. K1 ports the whole of
//! both for objects in play.

use nethacked_arena::ItemId;
use nethacked_data::monsters::CorpseTimeoutPolicy;
use nethacked_data::{objclass_of, ItemKindId as K};
use nethacked_types::ItemClass;

use crate::object_timers::ObjectTimerTarget;
use crate::world::SimulationWorld;

/// The classes whose C types merge (`oc_merge`), but for the meat ring.
const STACKS: [ItemClass; 4] = [
    ItemClass::Food,
    ItemClass::Potion,
    ItemClass::Scroll,
    ItemClass::Gem,
];

impl SimulationWorld {
    /// C `mergable(otmp, obj)` in what two new objects can differ in. Not
    /// modelled (K1): `nomerge`, prices and lost, lit, saved or mailed
    /// objects, which no new object has, and the globs' absorption (M7).
    // C: invent.c mergable
    fn new_mergable(&self, otmp: ItemId, obj: ItemId) -> bool {
        let (a, b) = (&self.arena.items[otmp], &self.arena.items[obj]);
        let otyp = self.otyp(obj);
        // a pack's own item has no oc_merge: the classes where C's have it
        let merges = otyp.map_or(STACKS.contains(&b.class), |o| objclass_of(o).merge);
        if otmp == obj || a.definition != b.definition || a.name != b.name || !merges {
            return false;
        }
        if a.class == ItemClass::Coin {
            return true;
        }
        let species = self.corpsenm(obj);
        let same_state = a.buc == b.buc
            && a.enchantment == b.enchantment
            && a.trapped == b.trapped
            && a.obj.obroken == b.obj.obroken
            && a.obj.oeaten == b.obj.oeaten
            && a.obj.dknown == b.obj.dknown
            && a.obj.greased == b.obj.greased
            && a.artifact_id == b.artifact_id;
        let same_name = match (&a.obj.oname, &b.obj.oname) {
            (Some(a), Some(b)) => a == b,
            (None, None) => true,
            _ => otyp != Some(K::CORPSE),
        };
        let same_erosion = a.erosion == b.erosion
            && a.obj.oeroded2 == b.obj.oeroded2
            && (a.proofed == b.proofed || !self.erosion_matters(b.class, otyp));
        let same_species = match otyp {
            Some(K::CORPSE | K::EGG | K::TIN) => self.corpsenm(otmp) == species,
            _ => true,
        };
        // an egg with a species has a hatching timer, and a reviver its own
        let reviver = species.map(|m| &self.ruleset.monsters[m]).is_some_and(|d| {
            d.glyph == 'T' || d.corpse_timeout_policy == CorpseTimeoutPolicy::Rider
        });
        let alone = match otyp {
            Some(K::EGG) => species.is_some(),
            Some(K::CORPSE) => reviver,
            Some(K::TALLOW_CANDLE | K::WAX_CANDLE) => a.obj.age / 25 != b.obj.age / 25,
            _ => false,
        };
        same_state && same_name && same_erosion && same_species && !alone
    }

    /// C `merged(&otmp, &obj)` for a new `obj`: it joins the stack `otmp`,
    /// whose age becomes the average, and is gone. Whether they merged.
    // C: invent.c merged
    pub(crate) fn merge_new(&mut self, otmp: ItemId, obj: ItemId) -> bool {
        if !self.new_mergable(otmp, obj) {
            return false;
        }
        self.cancel_object_timers(ObjectTimerTarget::Active(obj));
        let part = self.arena.items[obj].clone();
        // C: shk.c obfree (the stack takes the number of the dearer part)
        let dearer = self.oid_price_adjustment(&part, part.obj.o_id)
            && !self.oid_price_adjustment(&self.arena.items[otmp], self.arena.items[otmp].obj.o_id);
        self.arena.destroy_item(obj);
        let stack = &mut self.arena.items[otmp];
        let (q, n) = (i64::from(stack.quantity), i64::from(part.quantity));
        stack.obj.age = (stack.obj.age * q + part.obj.age * n) / (q + n);
        stack.quantity += part.quantity;
        stack.obj.known |= part.obj.known;
        stack.obj.rknown |= part.obj.rknown;
        stack.obj.bknown |= part.obj.bknown;
        if stack.obj.oname.is_none() {
            stack.obj.oname = part.obj.oname;
        }
        if dearer {
            stack.obj.o_id = part.obj.o_id;
        }
        self.set_own_weight(otmp);
        true
    }
}
