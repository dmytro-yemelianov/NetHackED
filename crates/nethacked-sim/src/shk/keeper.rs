//! The stubs of card S1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until S1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `shk.c` `after_shk_move` (card S1): a stub until its card replaces it.
    // C: shk.c after_shk_move
    pub fn after_shk_move(&mut self, _shkp: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("after_shk_move");
    }

    /// C `shk.c` `block_door` (card S1): a stub until its card replaces it.
    // C: shk.c block_door
    pub fn block_door(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("block_door");
        false
    }

    /// C `shk.c` `block_entry` (card S1): a stub until its card replaces it.
    // C: shk.c block_entry
    pub fn block_entry(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("block_entry");
        false
    }

    /// C `shk.c` `cad` (card S1): a stub until its card replaces it.
    // C: shk.c cad
    pub fn cad(&self, _altusage: bool) -> &'static str {
        self.entered_stub("cad");
        ""
    }

    /// C `shk.c` `make_angry_shk` (card S1): a stub until its card replaces it.
    // C: shk.c make_angry_shk
    pub fn make_angry_shk(&mut self, _shkp: ActorId, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("make_angry_shk");
    }

    /// C `shk.c` `make_happy_shk` (card S1): a stub until its card replaces it.
    // C: shk.c make_happy_shk
    pub fn make_happy_shk(
        &mut self,
        _shkp: ActorId,
        _silentkops: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("make_happy_shk");
    }

    /// C `shk.c` `make_happy_shoppers` (card S1): a stub until its card replaces it.
    // C: shk.c make_happy_shoppers
    pub fn make_happy_shoppers(&mut self, _silentkops: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("make_happy_shoppers");
    }

    /// C `shk.c` `pick_pick` (card S1): a stub until its card replaces it.
    // C: shk.c pick_pick
    pub fn pick_pick(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("pick_pick");
    }

    /// C `shk.c` `price_quote` (card S1): a stub until its card replaces it.
    // C: shk.c price_quote
    pub fn price_quote(&mut self, _first_obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("price_quote");
    }

    /// C `shk.c` `remote_burglary` (card S1): a stub until its card replaces it.
    // C: shk.c remote_burglary
    pub fn remote_burglary(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("remote_burglary");
    }

    /// C `shk.c` `restshk` (card S1): a stub until its card replaces it.
    // C: shk.c restshk
    pub fn restshk(&mut self, _shkp: ActorId, _ghostly: bool) {
        self.entered_stub("restshk");
    }

    /// C `shk.c` `set_residency` (card S1): a stub until its card replaces it.
    // C: shk.c set_residency
    pub fn set_residency(&mut self, _shkp: ActorId, _zero_out: bool) {
        self.entered_stub("set_residency");
    }

    /// C `shk.c` `shk_chat` (card S1): a stub until its card replaces it.
    // C: shk.c shk_chat
    pub fn shk_chat(&mut self, _shkp: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("shk_chat");
    }

    /// C `shk.c` `shk_move` (card S1): a stub until its card replaces it.
    // C: shk.c shk_move
    pub fn shk_move(&mut self, _shkp: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("shk_move");
        0
    }

    /// C `shk.c` `shkgone` (card S1): a stub until its card replaces it.
    // C: shk.c shkgone
    pub fn shkgone(&mut self, _mtmp: ActorId) {
        self.entered_stub("shkgone");
    }

    /// C `shk.c` `shop_object` (card S1): a stub until its card replaces it.
    // C: shk.c shop_object
    pub fn shop_object(&mut self, _at: Coord) -> Option<ItemId> {
        self.entered_stub("shop_object");
        None
    }
}
