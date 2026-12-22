//! Untrapping, and traps taken apart (trap.c), card T4.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `chest_trap`.
    // C: trap.c chest_trap
    // not modelled: all of it (T4)
    pub(crate) fn chest_trap(
        &mut self,
        _obj: ItemId,
        _bodypart: i32,
        _disarm: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("chest_trap");
        false
    }

    /// C `closeholdingtrap`.
    // C: trap.c closeholdingtrap
    // not modelled: all of it (T4)
    pub(crate) fn closeholdingtrap(
        &mut self,
        _mon: ActorId,
        _noticed: &mut bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("closeholdingtrap");
        false
    }

    /// C `cnv_trap_obj`.
    // C: trap.c cnv_trap_obj
    // not modelled: all of it (T4)
    pub(crate) fn cnv_trap_obj(
        &mut self,
        _otyp: i32,
        _cnt: i32,
        _trap: Coord,
        _bury_it: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("cnv_trap_obj");
    }

    /// C `consume_obj_charge`.
    // C: invent.c consume_obj_charge
    // not modelled: all of it (T4)
    pub(crate) fn consume_obj_charge(
        &mut self,
        _obj: ItemId,
        _maybe_unpaid: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("consume_obj_charge");
    }

    /// C `could_untrap`.
    // C: trap.c could_untrap
    // not modelled: all of it (T4)
    pub(crate) fn could_untrap(
        &mut self,
        _verbosely: bool,
        _check_floor: bool,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("could_untrap");
        0
    }

    /// C `into_vs_onto`.
    // C: trap.c into_vs_onto
    // not modelled: all of it (T4)
    #[allow(clippy::wrong_self_convention)] // C's name
    pub(crate) fn into_vs_onto(&self, _traptype: i32) -> bool {
        self.entered_stub("into_vs_onto");
        false
    }

    /// C `openfallingtrap`.
    // C: trap.c openfallingtrap
    // not modelled: all of it (T4)
    pub(crate) fn openfallingtrap(
        &mut self,
        _mon: ActorId,
        _trapdoor_only: bool,
        _noticed: &mut bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("openfallingtrap");
        false
    }

    /// C `openholdingtrap`.
    // C: trap.c openholdingtrap
    // not modelled: all of it (T4)
    pub(crate) fn openholdingtrap(
        &mut self,
        _mon: ActorId,
        _noticed: &mut bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("openholdingtrap");
        false
    }

    /// C `untrap`.
    // C: trap.c untrap
    // not modelled: all of it (T4)
    pub(crate) fn untrap(
        &mut self,
        _force: bool,
        _at: Coord,
        _container: Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("untrap");
        0
    }
}
