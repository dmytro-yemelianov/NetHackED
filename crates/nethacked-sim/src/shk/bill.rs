//! The stubs of card B1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until B1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `shk.c` `addtobill` (card B1): a stub until its card replaces it.
    // C: shk.c addtobill
    pub fn addtobill(
        &mut self,
        _obj: ItemId,
        _ininv: bool,
        _dummy: bool,
        _silent: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("addtobill");
    }

    /// C `shk.c` `addupbill` (card B1): a stub until its card replaces it.
    // C: shk.c addupbill
    pub fn addupbill(&self, _shkp: ActorId) -> i64 {
        self.entered_stub("addupbill");
        0
    }

    /// C `mkobj.c` `bill_dummy_object` (card B1): a stub until its card replaces it.
    // C: mkobj.c bill_dummy_object
    pub fn bill_dummy_object(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("bill_dummy_object");
    }

    /// C `shk.c` `billable` (card B1): a stub until its card replaces it.
    // C: shk.c billable
    pub fn billable(
        &mut self,
        _shkpp: &mut Option<ActorId>,
        _obj: ItemId,
        _roomno: u8,
        _reset_nocharge: bool,
    ) -> bool {
        self.entered_stub("billable");
        false
    }

    /// C `dothrow.c` `check_shop_obj` (card B1): a stub until its card replaces it.
    // C: dothrow.c check_shop_obj
    pub fn check_shop_obj(
        &mut self,
        _obj: ItemId,
        _at: Coord,
        _broken: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("check_shop_obj");
    }

    /// C `shk.c` `check_unpaid` (card B1): a stub until its card replaces it.
    // C: shk.c check_unpaid
    pub fn check_unpaid(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("check_unpaid");
    }

    /// C `shk.c` `clear_no_charge` (card B1): a stub until its card replaces it.
    // C: shk.c clear_no_charge
    pub fn clear_no_charge(&mut self, _shkp: ActorId, _list: &[ItemId]) {
        self.entered_stub("clear_no_charge");
    }

    /// C `shk.c` `clear_no_charge_pets` (card B1): a stub until its card replaces it.
    // C: shk.c clear_no_charge_pets
    pub fn clear_no_charge_pets(&mut self, _shkp: ActorId) {
        self.entered_stub("clear_no_charge_pets");
    }

    /// C `shk.c` `contained_cost` (card B1): a stub until its card replaces it.
    // C: shk.c contained_cost
    pub fn contained_cost(
        &mut self,
        _obj: ItemId,
        _shkp: ActorId,
        _price: i64,
        _usell: bool,
        _unpaid_only: bool,
    ) -> i64 {
        self.entered_stub("contained_cost");
        0
    }

    /// C `mkobj.c` `costly_alteration` (card B1): a stub until its card replaces it.
    // C: mkobj.c costly_alteration
    pub fn costly_alteration(
        &mut self,
        _obj: ItemId,
        _alter_type: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("costly_alteration");
    }

    /// C `count_unpaid(list)`: how many objects of `list`, and of what they
    /// hold, are unpaid.
    // C: invent.c count_unpaid
    pub fn count_unpaid(&self, list: &[ItemId]) -> i32 {
        let mut count = 0;
        for &obj in list {
            if self.is_unpaid(obj) {
                count += 1;
            }
            if self.has_contents(obj) {
                count += self.count_unpaid(&self.arena.items_in_container(obj));
            }
        }
        count
    }

    /// C `shk.c` `globby_bill_fixup` (card B1): a stub until its card replaces it.
    // C: shk.c globby_bill_fixup
    pub fn globby_bill_fixup(&mut self, _obj_absorber: ItemId, _obj_absorbed: ItemId) {
        self.entered_stub("globby_bill_fixup");
    }

    /// C `shk.c` `picked_container` (card B1): a stub until its card replaces it.
    // C: shk.c picked_container
    pub fn picked_container(&mut self, _obj: ItemId) {
        self.entered_stub("picked_container");
    }

    /// C `shk.c` `setpaid` (card B1): a stub until its card replaces it.
    // C: shk.c setpaid
    pub fn setpaid(&mut self, _shkp: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("setpaid");
    }

    /// C `shk.c` `stolen_value` (card B1): a stub until its card replaces it.
    // C: shk.c stolen_value
    pub fn stolen_value(
        &mut self,
        _obj: ItemId,
        _at: Coord,
        _peaceful: bool,
        _silent: bool,
        _events: &mut Vec<GameEvent>,
    ) -> i64 {
        self.entered_stub("stolen_value");
        0
    }

    /// C `shk.c` `subfrombill` (card B1): a stub until its card replaces it.
    // C: shk.c subfrombill
    pub fn subfrombill(&mut self, _obj: ItemId, _shkp: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("subfrombill");
    }

    /// C `shk.c` `unpaid_cost` (card B1): a stub until its card replaces it.
    // C: shk.c unpaid_cost
    pub fn unpaid_cost(&self, _unp_obj: ItemId, _cost_type: u8) -> i64 {
        self.entered_stub("unpaid_cost");
        0
    }
}
