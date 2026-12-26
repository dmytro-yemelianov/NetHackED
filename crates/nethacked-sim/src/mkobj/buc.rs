//! Blessing and cursing an object (C `mkobj.c`). The messages about a glow
//! are the caller's, before the change.
//!
//! A lit artifact shines more or less strongly after: [`SimulationWorld::buc_of_lit`]
//! is these for an object that may be lit. C's new weight of a bag of
//! holding needs no write: the record keeps the bag's own weight, and
//! `weight` reads the blessing.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_types::{Buc, ItemClass};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `bless(otmp)`. Coins are never blessed.
    // C: mkobj.c bless
    pub fn bless(&mut self, id: ItemId) {
        let item = &mut self.arena.items[id];
        if item.class != ItemClass::Coin {
            item.buc = Buc::Blessed;
            self.carried_luck_changed(id);
            self.stop_fig_transform(id);
        }
    }

    /// C `curse(otmp)`. Coins are never cursed.
    // C: mkobj.c curse
    pub fn curse(&mut self, id: ItemId) {
        let item = &mut self.arena.items[id];
        if item.class == ItemClass::Coin {
            return;
        }
        item.buc = Buc::Cursed;
        // a welded two-handed weapon interferes with some armor removal
        if self.uwep() == Some(id) && self.bimanual(Some(id)) {
            self.worn.reset_remarm();
        }
        // drop_uswapwep in two-weapon combat is `buc_of_lit`'s, by which every
        // object of her pack is cursed; book_cursed is rndcurse's, for nothing
        // else curses her pack while she reads
        // some cursed items need immediate updating
        if self.carried_luck_changed(id) {
            return;
        }
        match self.otyp(id) {
            Some(K::BAG_OF_HOLDING) => self.set_own_weight(id),
            Some(K::FIGURINE) => self.held_figurine_transforms(id),
            _ => {}
        }
    }

    /// C `blessorcurse(otmp, chance)`: 1 in `chance`, cursed or blessed
    /// evenly; nothing for an object already so.
    // C: mkobj.c blessorcurse
    pub fn blessorcurse(&mut self, id: ItemId, chance: u32) {
        if self.arena.items[id].buc != Buc::Uncursed {
            return;
        }
        if self.rn2(chance) == 0 {
            if self.rn2(2) == 0 {
                self.curse(id);
            } else {
                self.bless(id);
            }
        }
    }
    /// `change`, one of [`Self::bless`], [`Self::unbless`], [`Self::curse`] and
    /// [`Self::uncurse`], of an object that may shine: its light changes too.
    /// A second weapon that becomes cursed in two-weapon combat is dropped;
    /// where it falls it may be destroyed, so that `id` names nothing after.
    // C: mkobj.c bless, unbless, curse, uncurse
    pub(crate) fn buc_of_lit(
        &mut self,
        id: ItemId,
        change: impl FnOnce(&mut Self, ItemId),
        events: &mut Vec<GameEvent>,
    ) {
        let old_light = self.arti_light_radius(id);
        let was_cursed = self.is_cursed(id);
        change(self, id);
        // twoweapon cannot be done with a cursed alternate weapon
        let second = self.uswapwep() == Some(id) && self.worn().twoweap();
        if second && !was_cursed && self.is_cursed(id) {
            self.drop_uswapwep(events);
        }
        if self.arena.items.get(id).is_some_and(|i| i.obj.lamplit) {
            self.maybe_adjust_light(id, old_light, events);
        }
    }

    /// C `unbless(otmp)`.
    // C: mkobj.c unbless
    pub fn unbless(&mut self, id: ItemId) {
        let item = &mut self.arena.items[id];
        if item.buc == Buc::Blessed {
            item.buc = Buc::Uncursed;
        }
        self.carried_luck_changed(id);
    }

    /// C `uncurse(otmp)`.
    // C: mkobj.c uncurse
    pub fn uncurse(&mut self, id: ItemId) {
        let item = &mut self.arena.items[id];
        if item.buc == Buc::Cursed {
            item.buc = Buc::Uncursed;
        }
        self.carried_luck_changed(id);
        self.stop_fig_transform(id);
    }

    /// C `bcsign(otmp)`: 1 blessed, -1 cursed, else 0.
    // C: mkobj.c bcsign
    pub fn bcsign(&self, id: ItemId) -> i32 {
        buc_sign(self.arena.items[id].buc)
    }
}

/// C `bcsign` of an object that is no longer there.
// C: mkobj.c bcsign
pub(crate) fn buc_sign(buc: Buc) -> i32 {
    match buc {
        Buc::Blessed => 1,
        Buc::Uncursed => 0,
        Buc::Cursed => -1,
    }
}
