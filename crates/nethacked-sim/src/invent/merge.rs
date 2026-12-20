//! Merging (C `invent.c`): whether two objects make one stack (`mergable`),
//! the merge itself (`merged`), the stack a floor object joins (`stackobj`)
//! and the carried one it would (`merge_choice`).

use nethacked_arena::{HowLost, ItemId, ItemLocation, ItemRecord};
use nethacked_data::monsters::CorpseTimeoutPolicy;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use crate::events::GameEvent;
use crate::mkobj::kinds::{is_pudding, oc_merge};
use crate::object_timers::ObjectTimerTarget;
use crate::world::{say, SimulationWorld};

/// C `strcmp(safe_oname(a), safe_oname(b))`'s rule: two names must agree, a
/// named object takes in an unnamed one, but for a corpse.
fn names_merge(a: &ItemRecord, b: &ItemRecord, corpse: bool) -> bool {
    match (&a.obj.oname, &b.obj.oname) {
        (Some(a), Some(b)) => a == b,
        (None, None) => true,
        _ => !corpse,
    }
}

impl SimulationWorld {
    /// C `mergable(otmp, obj)`: whether `obj` (the "combine" stack) can join
    /// `otmp` (the "into" stack). Not the same both ways: an object that left
    /// the pack takes in only one that left it the same way.
    // C: invent.c mergable
    pub fn mergable(&self, otmp: ItemId, obj: ItemId) -> bool {
        // fail if already the same object
        otmp != obj && self.same_stack(otmp, obj)
    }

    /// Whether a part split off `obj` would go back into its rest: C's
    /// `mergable(rest, part)`. C `splitobj` copies the object, so before the
    /// split the stack stands for both.
    // C: part of mergable (invent.c)
    pub(super) fn part_mergable(&self, obj: ItemId) -> bool {
        self.same_stack(obj, obj)
    }

    /// `mergable` but for its first test, that the two are not one object.
    // C: part of mergable (invent.c)
    fn same_stack(&self, otmp: ItemId, obj: ItemId) -> bool {
        let (Some(a), Some(b)) = (self.arena.items.get(otmp), self.arena.items.get(obj)) else {
            return false;
        };
        let otyp = self.otyp(obj);
        // fail if different types, if either is explicitly marked to prevent
        // merge, or if not mergable in general
        if self.otyp(otmp) != otyp
            || (otyp.is_none() && (&a.definition, &a.name) != (&b.definition, &b.name))
            || (a.obj.nomerge || b.obj.nomerge)
            || !oc_merge(b.class, otyp)
        {
            return false;
        }
        // coins of the same kind will always merge
        if b.class == ItemClass::Coin {
            return true;
        }
        if a.buc != b.buc {
            return false;
        }
        if a.obj.how_lost == HowLost::Exploding || b.obj.how_lost == HowLost::Exploding {
            return false;
        }
        if a.obj.how_lost != HowLost::None && a.obj.how_lost != b.obj.how_lost {
            return false;
        }
        // not modelled: globs of one kind always merge, by obj_absorb (M7);
        // until then they lie apart
        if is_pudding(otyp) {
            return false;
        }
        self.same_state(otmp, obj, otyp) && self.same_rest(otmp, obj, otyp)
    }

    /// `mergable`'s tests of price, charges, food and what is known by sight.
    // C: invent.c mergable
    fn same_state(&self, otmp: ItemId, obj: ItemId, otyp: Option<K>) -> bool {
        let (a, b) = (&self.arena.items[otmp], &self.arena.items[obj]);
        // not modelled: no_charge (the engine has no such goods, M5c)
        if self.is_unpaid(obj) != self.is_unpaid(otmp)
            || a.enchantment != b.enchantment
            || a.obj.obroken != b.obj.obroken
            // C otrapped, whose other name is opoisoned
            || (a.trapped, a.poisoned) != (b.trapped, b.poisoned)
            || a.obj.lamplit != b.obj.lamplit
        {
            return false;
        }
        // not modelled: orotten (eat.c, M7)
        if b.class == ItemClass::Food && a.obj.oeaten != b.obj.oeaten {
            return false;
        }
        // C oeroded and oeroded2, whose other names are odiluted and norevive
        if a.obj.dknown != b.obj.dknown
            || (a.obj.bknown != b.obj.bknown && !self.role_named("Priest") && self.cannot_compare())
            || (a.erosion, a.obj.odiluted) != (b.erosion, b.obj.odiluted)
            || (a.obj.oeroded2, a.corpse_no_revive) != (b.obj.oeroded2, b.corpse_no_revive)
            || a.obj.greased != b.obj.greased
        {
            return false;
        }
        !self.erosion_matters(b.class, otyp)
            || (a.proofed == b.proofed && (a.obj.rknown == b.obj.rknown || !self.cannot_compare()))
    }

    /// `mergable`'s tests of species, timers, candles, names and artifacts.
    // C: invent.c mergable
    fn same_rest(&self, otmp: ItemId, obj: ItemId, otyp: Option<K>) -> bool {
        let (a, b) = (&self.arena.items[otmp], &self.arena.items[obj]);
        let species = self.corpsenm(obj);
        if matches!(otyp, Some(K::CORPSE | K::EGG | K::TIN)) && self.corpsenm(otmp) != species {
            return false;
        }
        // hatching eggs don't merge; ditto for revivable corpses. An egg with
        // a species has C's hatching timer, which the engine draws but does
        // not keep (M7)
        if (otyp == Some(K::EGG) && species.is_some())
            || (otyp == Some(K::CORPSE) && species.is_some_and(|m| self.is_reviver(m)))
        {
            return false;
        }
        // allow candle merging only if their ages are close
        let candle = matches!(otyp, Some(K::TALLOW_CANDLE | K::WAX_CANDLE));
        if candle && b.obj.age / 25 != a.obj.age / 25 {
            return false;
        }
        // burning potions of oil never merge
        if otyp == Some(K::POT_OIL) && b.obj.lamplit {
            return false;
        }
        // don't merge surcharged item with base-cost item
        if self.is_unpaid(obj) && !self.same_price(obj, otmp) {
            return false;
        }
        // some additional information is always incompatible
        // not modelled: omid, the ghost of a pet's corpse (M7)
        if a.saved_monster_traits.is_some() || b.saved_monster_traits.is_some() {
            return false;
        }
        // not modelled: omailcmd and the scroll of mail's two kinds (the
        // engine has no mail)
        names_merge(a, b, otyp == Some(K::CORPSE))
            && a.artifact_id == b.artifact_id
            && (a.obj.known == b.obj.known || !self.cannot_compare())
    }

    /// C `Blind || Hallucination`: what the hero knows of two objects cannot
    /// be compared.
    fn cannot_compare(&self) -> bool {
        self.blind() || self.hallucination()
    }

    /// C `is_reviver(ptr)`: a Rider or a troll.
    // C: mondata.h is_reviver
    fn is_reviver(&self, m: usize) -> bool {
        let def = &self.ruleset.monsters[m];
        def.glyph == 'T' || def.corpse_timeout_policy == CorpseTimeoutPolicy::Rider
    }

    /// C `same_price(obj1, obj2)`: one unit of each costs the same. The ledger
    /// holds the base price of a whole object.
    // C: shk.c same_price
    fn same_price(&self, obj1: ItemId, obj2: ItemId) -> bool {
        let bill = |id| self.unpaid_items.iter().find(|(i, _)| *i == id);
        let quan = |id: ItemId| u64::from(self.arena.items[id].quantity);
        match (bill(obj1), bill(obj2)) {
            (Some((_, p1)), Some((_, p2))) => {
                u64::from(*p1) * quan(obj2) == u64::from(*p2) * quan(obj1)
            }
            _ => false,
        }
    }

    /// The carried object `obj` would merge with, for a full pack. Not
    /// modelled: goods on a shop's floor, which the bill would change (M5c);
    /// they are unpaid in the engine's ledger already.
    // C: invent.c merge_choice
    pub fn merge_choice(&self, obj: ItemId) -> Option<ItemId> {
        // punt on these
        if self.otyp(obj) == Some(K::SCR_SCARE_MONSTER) {
            return None;
        }
        let pack = self.invent();
        pack.into_iter().find(|&otmp| self.mergable(otmp, obj))
    }

    /// Merges `obj` into the stack `otmp` if they agree: `true` when `obj` is
    /// gone and `otmp` holds both.
    // C: invent.c merged
    pub fn merged(&mut self, otmp: ItemId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if !self.mergable(otmp, obj) {
            return false;
        }
        let part = self.arena.items[obj].clone();
        let invent = ItemLocation::CarriedBy(self.player_id);
        let stack = &mut self.arena.items[otmp];
        let (q, n) = (i64::from(stack.quantity), i64::from(part.quantity));
        // Approximate age: the mean by quantity; not while lit
        if !part.obj.lamplit {
            stack.obj.age = (stack.obj.age * q + part.obj.age * n) / (q + n);
            let aged = i64::from(stack.corpse_age) * q + i64::from(part.corpse_age) * n;
            stack.corpse_age = (aged / (q + n)) as u32;
        }
        stack.quantity += part.quantity;
        if stack.class == ItemClass::Coin {
            stack.obj.bknown = false;
        }
        self.set_own_weight(otmp);
        if let Some(name) = part.obj.oname.as_deref() {
            if self.arena.items[otmp].obj.oname.is_none() {
                self.oname(otmp, name);
            }
        }
        let stack = &mut self.arena.items[otmp];
        let carried = stack.location == invent;
        stack.obj.pickup_prev |= part.obj.pickup_prev && carried;
        // not modelled: obj_merge_light_sources, the bypass bit (M7)
        // really should merge the timeouts
        self.cancel_object_timers(ObjectTimerTarget::Active(obj));
        let discovered = self.learn_by_comparing(otmp, &part);
        if carried {
            self.merge_worn(otmp, obj);
        }
        // not modelled: pudding_merge_message, obj_absorb (M7)
        let thrown = |how| how == HowLost::Thrown;
        if discovered
            && carried
            && !thrown(part.obj.how_lost)
            && !thrown(self.arena.items[otmp].obj.how_lost)
        {
            say(events, Messages::learn_by_comparing(self.locale));
        }
        self.obfree_merged(obj, otmp);
        true
    }

    /// Objects can be identified by comparing them: `otmp` takes what was
    /// known of `part`. Whether that taught something (if they differ, one of
    /// them was known).
    // C: invent.c merged
    fn learn_by_comparing(&mut self, otmp: ItemId, part: &ItemRecord) -> bool {
        let cleric = self.role_named("Priest");
        let stack = &mut self.arena.items[otmp];
        let mut discovered = false;
        if part.obj.known != stack.obj.known {
            stack.obj.known = true;
            discovered = true;
        }
        if part.obj.rknown != stack.obj.rknown {
            stack.obj.rknown = true;
            discovered |= stack.proofed;
        }
        if part.obj.bknown != stack.obj.bknown {
            stack.obj.bknown = true;
            discovered |= !cleric;
        }
        discovered
    }

    /// `merged`'s slots: both may be worn in competing ones. The primary
    /// weapon wins over the alternate one, and that over the quiver.
    // C: invent.c merged
    fn merge_worn(&mut self, otmp: ItemId, obj: ItemId) {
        if self.owornmask(obj).bits() == 0 {
            return;
        }
        let worn = self.owornmask(otmp);
        let both = WornMask(worn.bits() | self.owornmask(obj).bits());
        let slots = [WornMask::W_WEP, WornMask::W_SWAPWEP, WornMask::W_QUIVER];
        // C: impossible("merging strangely worn items")
        let wmask = slots.into_iter().find(|&slot| both.intersects(slot));
        let wmask = wmask.unwrap_or(worn);
        if worn.bits() & !wmask.bits() != 0 {
            self.setnotworn(otmp);
        }
        self.setworn(Some(otmp), wmask);
        self.setnotworn(obj);
    }

    /// C `obfree(obj, merge)`: `obj` is gone into `merge`, which takes its
    /// place on the bill, or the number of the dearer of the two.
    // C: shk.c obfree
    fn obfree_merged(&mut self, obj: ItemId, merge: ItemId) {
        // not modelled: book_disappears (M7); no spellbook merges
        if !self.merge_bill(obj, merge) {
            let adjusted = |id: ItemId| {
                let item = &self.arena.items[id];
                self.oid_price_adjustment(item, item.obj.o_id)
            };
            if adjusted(obj) && !adjusted(merge) {
                self.arena.items[merge].obj.o_id = self.arena.items[obj].obj.o_id;
            }
        }
        self.arena.destroy_item(obj);
    }

    /// The bill of a merger: the ledger holds the price of a whole object, so
    /// the prices add up. Whether `obj` was on it.
    // C: shk.c obfree (bpm->bquan += bp->bquan)
    fn merge_bill(&mut self, obj: ItemId, merge: ItemId) -> bool {
        let Some(at) = self.unpaid_items.iter().position(|(i, _)| *i == obj) else {
            return false;
        };
        let (_, price) = self.unpaid_items.remove(at);
        let bill = self.unpaid_items.iter_mut().find(|(i, _)| *i == merge);
        if let Some((_, total)) = bill {
            *total = total.saturating_add(price);
        }
        true
    }

    /// `obj` was just placed on the floor: it takes in an object there that it
    /// merges with.
    // C: invent.c stackobj
    pub(crate) fn stackobj(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let Some(ItemLocation::Floor(at)) = self.arena.items.get(obj).map(|i| i.location.clone())
        else {
            return;
        };
        for otmp in self.arena.items_at_floor(at) {
            if otmp != obj && self.merged(obj, otmp, events) {
                break;
            }
        }
    }
}
