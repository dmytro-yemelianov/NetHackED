//! What a menu of C's `pickup.c` lists: an item, or the hero's gold, which is
//! an object of C's pack and a number of the engine's.

use nethacked_arena::ItemId;
use nethacked_data::{RoleId, WornMask};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Buc, ItemClass};

use crate::getobj::carried_ids;

/// An object of a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Obj {
    /// The hero's gold: one stack, uncursed, with the letter `$`.
    Purse,
    Item(ItemId),
}

/// C `gi.invent`: the hero's gold, if she has any, and the carried items.
pub(crate) fn pack(w: &SimulationWorld) -> Vec<Obj> {
    let purse = (w.player_gold > 0).then_some(Obj::Purse);
    let items = carried_ids(w).into_iter().map(Obj::Item);
    purse.into_iter().chain(items).collect()
}

impl Obj {
    /// The item; none for the gold.
    pub(crate) fn item(self) -> Option<ItemId> {
        match self {
            Self::Purse => None,
            Self::Item(id) => Some(id),
        }
    }

    pub(crate) fn class(self, w: &SimulationWorld) -> ItemClass {
        let item = |id| w.arena.items.get(id);
        self.item().map_or(ItemClass::Coin, |id| {
            item(id).map_or(ItemClass::Illegal, |item| item.class)
        })
    }

    pub(crate) fn quan(self, w: &SimulationWorld) -> u32 {
        let quan = |id| w.arena.items.get(id).map_or(0, |item| item.quantity);
        self.item().map_or(w.player_gold, quan)
    }

    pub(super) fn letter(self, w: &SimulationWorld) -> char {
        self.item().map_or('$', |id| w.inv_letter(id))
    }

    /// C `doname`, which observes the object.
    pub(super) fn doname(self, w: &mut SimulationWorld) -> String {
        match self {
            Self::Purse => w.purse_name().unwrap_or_default(),
            Self::Item(id) => w.doname_observe(id),
        }
    }

    /// C `doname_with_price`: [`Self::doname`], and the price a shop's goods show.
    // C: objnam.c doname_with_price
    pub(super) fn priced_name(self, w: &mut SimulationWorld) -> String {
        let name = self.doname(w);
        match self.item() {
            Some(id) if !w.is_unpaid(id) => w.doname_with_price(id),
            _ => name,
        }
    }

    /// C `is_worn`: worn, wielded or readied.
    // C: invent.c is_worn
    pub(crate) fn is_worn(self, w: &SimulationWorld) -> bool {
        let mask = WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0 | WornMask::W_WEAPONS.0;
        let worn = |id| w.owornmask(id).intersects(WornMask(mask));
        self.item().is_some_and(worn)
    }

    /// C `obj->pickup_prev`.
    pub(crate) fn justpicked(self, w: &SimulationWorld) -> bool {
        let picked = |id| w.arena.items.get(id).is_some_and(|i| i.obj.pickup_prev);
        self.item().map_or(w.progress.purse_picked, picked)
    }

    /// How many unpaid objects it is and holds. Gold is never unpaid.
    // C: invent.c count_unpaid
    pub(super) fn count_unpaid(self, w: &SimulationWorld) -> usize {
        let count = |id| usize::try_from(w.count_unpaid(&[id])).unwrap_or(0);
        self.item().map_or(0, count)
    }

    /// The letter of what the hero knows of its curse: `X` for nothing. Coins
    /// are uncursed (the option `goldX` is off). A Cleric always knows it.
    // C: invent.c count_buc; pickup.c allow_category
    pub(super) fn bucx(self, w: &SimulationWorld) -> char {
        match self.item().and_then(|id| w.arena.items.get(id)) {
            Some(i) if i.class == ItemClass::Coin => 'U',
            Some(i) if !i.obj.bknown && !w.role_is(RoleId::Priest) => 'X',
            Some(i) if i.buc == Buc::Blessed => 'B',
            Some(i) if i.buc == Buc::Cursed => 'C',
            _ => 'U',
        }
    }
}
