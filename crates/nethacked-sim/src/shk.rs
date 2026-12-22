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
mod used_up;

pub(crate) use query::{cstr, has_room, on_level, without_prefix, ANY_SHOP};

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

// C hack.h:72-82: what a sale and a repair cost, and how a sale is told.
pub(crate) const SELL_NORMAL: i32 = 0;
pub(crate) const SELL_DELIBERATE: i32 = 1;
pub(crate) const SELL_DONTSELL: i32 = 2;
pub(crate) const SHOP_DOOR_COST: i64 = 400;
pub(crate) const SHOP_PIT_COST: i64 = 100;
/// C hack.h `SHOP_BARS_COST`: cost of iron bars.
pub(crate) const SHOP_BARS_COST: i64 = 300;

// C hack.h:284-303 `cost_alteration_types`, hack.h:308 `unpaid_cost_flags`.
pub(crate) const COST_DRAIN: i32 = 1;
pub(crate) const COST_UNCHRG: i32 = 2;
pub(crate) const COST_UNBLSS: i32 = 3;
pub(crate) const COST_UNCURS: i32 = 4;
pub(crate) const COST_DECHNT: i32 = 5;
pub(crate) const COST_DEGRD: i32 = 6;
pub(crate) const COST_BURN: i32 = 9;
pub(crate) const COST_BITE: i32 = 13;
pub(crate) const COST_BRKLCK: i32 = 15;
pub(crate) const COST_RUST: i32 = 16;
pub(crate) const COST_ROT: i32 = 17;
pub(crate) const COST_CORRODE: i32 = 18;
/// C `unpaid_cost`'s `cost_type` (hack.h:308-310).
pub const COST_NOCONTENTS: u8 = 0;
pub const COST_CONTENTS: u8 = 1;
pub const COST_SINGLEOBJ: u8 = 2;

impl SimulationWorld {
    /// C `u.uz`: the hero's level.
    pub(crate) fn u_uz(&self) -> DLevel {
        DLevel {
            dnum: self.current_branch as i16,
            dlevel: self.depth as i16,
        }
    }

    /// `bhit`'s shopkeeper at `at` inside his shop, who catches the pick `obj` in flight: the
    /// catcher ends the flight.
    // C: zap.c bhit
    pub(crate) fn shkcatch_pick(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let pick = matches!(self.otyp(obj), Some(K::PICK_AXE | K::DWARVISH_MATTOCK));
        if !pick || self.inside_shop(at) == 0 {
            return None;
        }
        self.shkcatch(obj, at, events)
    }

    /// C's `if (*in_rooms(x, y, SHOPBASE)) add_damage(x, y, cost);`: what a shop's keeper
    /// mends at `at`.
    pub(crate) fn add_shop_damage(&mut self, at: Coord, cost: i64) {
        if !self.in_rooms(at, SHOPBASE).is_empty() {
            self.add_damage(at, cost);
        }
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
    pub fn tipcontainer_bill(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.addtobill(obj, false, false, true, events); // pickup.c:3771
    }
}
