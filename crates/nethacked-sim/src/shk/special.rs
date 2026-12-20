//! The stubs of card S1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until S1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_dungeon::RoomType;
use nethacked_i18n::Messages;

impl SimulationWorld {
    /// The hero stepped from `from` to `to` (C's `u.urooms0` and `u.urooms`): leaving a shop with
    /// unpaid merchandise angers the shopkeeper. C reads the two from `u`; the engine's caller
    /// gives them.
    // C: hack.c check_special_room
    pub fn check_special_room(&mut self, _newlev: bool, from: Coord, to: Coord) -> Vec<GameEvent> {
        self.entered_stub("check_special_room");
        let is_shop = |w: &Self, c| {
            w.level
                .room_at(c)
                .map(|r| r.room_type == RoomType::Shop)
                .unwrap_or(false)
        };
        if !is_shop(self, from) || is_shop(self, to) {
            return vec![];
        }
        let has_unpaid = self.invent().iter().any(|id| self.is_unpaid(*id));
        if !has_unpaid {
            return vec![];
        }
        // Turn shopkeeper hostile
        for (_, actor) in self.arena.actors.iter_mut() {
            if actor.mon.isshk && !actor.is_dead {
                actor.is_peaceful = false;
            }
        }
        vec![GameEvent::LogMessage {
            text: Messages::shopkeeper_shout(self.locale).into(),
        }]
    }
}
