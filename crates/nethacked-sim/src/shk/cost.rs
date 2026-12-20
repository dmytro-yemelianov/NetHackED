//! The stubs of card B1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until B1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `shk.c` `alter_cost` (card B1): a stub until its card replaces it.
    // C: shk.c alter_cost
    pub fn alter_cost(&mut self, _obj: ItemId, _amt: i64) {
        self.entered_stub("alter_cost");
    }

    /// C `shk.c` `append_price_quote` (card B1): a stub until its card replaces it.
    // C: shk.c append_price_quote
    pub fn append_price_quote(&self, _buf: &mut String, _otyp: i32) {
        self.entered_stub("append_price_quote");
    }

    /// C `objnam.c` `doname_with_price` (card B1): a stub until its card replaces it.
    // C: objnam.c doname_with_price
    pub fn doname_with_price(&self, _obj: ItemId) -> String {
        self.entered_stub("doname_with_price");
        String::new()
    }

    /// C `shk.c` `gem_learned` (card B1): a stub until its card replaces it.
    // C: shk.c gem_learned
    pub fn gem_learned(&mut self, _oindx: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("gem_learned");
    }

    /// C `shk.c` `get_cost` (card B1): a stub until its card replaces it.
    // C: shk.c get_cost
    pub fn get_cost(&self, _obj: ItemId, _shkp: ActorId) -> i64 {
        self.entered_stub("get_cost");
        0
    }

    /// C `shk.c` `get_cost_of_shop_item` (card B1): a stub until its card replaces it.
    // C: shk.c get_cost_of_shop_item
    pub fn get_cost_of_shop_item(&self, _obj: ItemId, _nochrg: &mut i32) -> i64 {
        self.entered_stub("get_cost_of_shop_item");
        0
    }

    /// C `shk.c` `get_pricing_units` (card B1): a stub until its card replaces it.
    // C: shk.c get_pricing_units
    pub fn get_pricing_units(&self, _obj: ItemId) -> i64 {
        self.entered_stub("get_pricing_units");
        0
    }

    /// C `shk.c` `record_price_quote` (card B1): a stub until its card replaces it.
    // C: shk.c record_price_quote
    pub fn record_price_quote(&self, _otyp: i32, _price: u64, _buyprice: bool) {
        self.entered_stub("record_price_quote");
    }
}
