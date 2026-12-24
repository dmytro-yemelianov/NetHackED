//! Blessing and cursing an object (C `mkobj.c`). The messages about a glow
//! are the caller's, before the change.
//!
//! Not modelled in all of them: a lit artifact's changed light
//! (`arti_light_radius`, `maybe_adjust_light`, M7) and the Luck of a carried
//! luck item (`confers_luck`, `set_moreluck`, M7). C's new weight of a bag of
//! holding needs no write: the record keeps the bag's own weight, and
//! `weight` reads the blessing.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_types::{Buc, ItemClass};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `bless(otmp)`. Coins are never blessed. Not modelled: stopping a
    /// figurine's transformation (M7).
    // C: mkobj.c bless
    pub fn bless(&mut self, id: ItemId) {
        let item = &mut self.arena.items[id];
        if item.class != ItemClass::Coin {
            item.buc = Buc::Blessed;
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
        // not modelled: drop_uswapwep in two-weapon combat and set_moreluck of
        // a carried luck item (M7). book_cursed is rndcurse's: nothing else
        // curses her pack while she reads
        // some cursed items need immediate updating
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
    /// C `unbless(otmp)`. Not modelled: the Luck of a carried item and an
    /// artifact's light, as in [`Self::bless`] (M7).
    // C: mkobj.c unbless
    pub fn unbless(&mut self, id: ItemId) {
        let item = &mut self.arena.items[id];
        if item.buc == Buc::Blessed {
            item.buc = Buc::Uncursed;
        }
    }

    /// C `uncurse(otmp)`. Not modelled: the Luck of a carried item, an
    /// artifact's light and a figurine's transformation (M7).
    // C: mkobj.c uncurse
    pub fn uncurse(&mut self, id: ItemId) {
        let item = &mut self.arena.items[id];
        if item.buc == Buc::Cursed {
            item.buc = Buc::Uncursed;
        }
    }

    /// C `bcsign(otmp)`: 1 blessed, -1 cursed, else 0.
    // C: mkobj.c bcsign
    pub fn bcsign(&self, id: ItemId) -> i32 {
        match self.arena.items[id].buc {
            Buc::Blessed => 1,
            Buc::Uncursed => 0,
            Buc::Cursed => -1,
        }
    }
}
