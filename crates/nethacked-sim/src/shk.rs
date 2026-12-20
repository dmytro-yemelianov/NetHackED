//! Shops (shk.c, hack.c's `check_special_room`): the bill's cards B1, P1 and P2 hold `bill`, `cost`,
//! `pay` and `sell`; the shopkeeper's S1 and S2 hold `keeper`, `kops`, `special` and `damage`.
//! X1 holds the stubs the other lanes call; each card replaces its own file.

mod bill;
mod cost;
mod damage;
mod keeper;
mod kops;
mod pay;
mod query;
mod sell;
mod special;

pub(crate) use query::{cstr, on_level};

use nethacked_arena::{ActorId, DLevel};

use crate::world::SimulationWorld;

// C hack.h:72-82: what a sale and a repair cost, and how a sale is told.
pub(crate) const SELL_NORMAL: i32 = 0;
pub(crate) const SELL_DELIBERATE: i32 = 1;
pub(crate) const SELL_DONTSELL: i32 = 2;
pub(crate) const SHOP_DOOR_COST: i64 = 400;
pub(crate) const SHOP_BARS_COST: i64 = 300;
pub(crate) const SHOP_HOLE_COST: i64 = 200;
pub(crate) const SHOP_WALL_COST: i64 = 200;

// C hack.h:284-303 `cost_alteration_types`, hack.h:308 `unpaid_cost_flags`.
pub(crate) const COST_DRAIN: i32 = 1;
pub(crate) const COST_UNCHRG: i32 = 2;
pub(crate) const COST_UNCURS: i32 = 4;
pub(crate) const COST_DECHNT: i32 = 5;
pub(crate) const COST_DEGRD: i32 = 6;
pub(crate) const COST_BITE: i32 = 13;
pub(crate) const COST_CONTENTS: u8 = 1;

impl SimulationWorld {
    /// C `u.uz`: the hero's level.
    pub(crate) fn u_uz(&self) -> DLevel {
        DLevel {
            dnum: self.current_branch as i16,
            dlevel: self.depth as i16,
        }
    }

    /// The shopkeeper of the level, C `shop_keeper(roomno)` until S1 numbers the shops.
    // not modelled: the shop of the square (S1: `shop_keeper`, `inside_shop`)
    pub(crate) fn any_shopkeeper(&self) -> Option<ActorId> {
        self.fmon()
            .into_iter()
            .find(|m| self.arena.actors[*m].mon.isshk)
    }
}

impl SimulationWorld {
    /// An object tipped out of a container onto a shop's floor is billed to the hero.
    // not modelled: the `#tip` command itself, which has no `ActionAst`:
    // `tipcontainer_checks`, `tipcontainer_gettarget`, the spill (`dropy`,
    // `hitfloor`, `doaltarobj`, `add_to_container`, `removed_from_icebox`),
    // its lines (`Doname2`, `doname`, `xname`, `currency`, `encumber_msg`),
    // a bag of holding's `do_boh_explosion` and `losehp`, and the shop's
    // `useup`, `useupf` and `obfree` (M8)
    // C: pickup.c tipcontainer
    pub fn tipcontainer_bill(
        &mut self,
        obj: nethacked_arena::ItemId,
        events: &mut Vec<crate::events::GameEvent>,
    ) {
        self.addtobill(obj, true, false, false, events); // pickup.c:3771
    }
}
