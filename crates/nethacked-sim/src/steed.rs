//! Riding (C steed.c), and the steed of a beam, a form and a saddled monster.

#![allow(dead_code, clippy::ptr_arg)] // stubs: card S1 removes this as it gives them bodies and callers

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_types::Direction;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `doride`: `#ride` towards `dir`, or off the steed when there is none.
    // not modelled: the wizard's "Force the mount to succeed?" and `mount_steed`'s
    // "Heal your leg(s)?" (M8)
    // C: steed.c doride
    pub(crate) fn doride(&mut self, _dir: Option<Direction>, _events: &mut Vec<GameEvent>) {
        self.entered_stub("doride");
    }

    /// C `can_ride`: a stub for S1.
    // C: steed.c can_ride
    pub(crate) fn can_ride(&mut self, _mon: ActorId) -> bool {
        self.entered_stub("can_ride");
        false
    }

    /// C `dismount_steed`: a stub for S1.
    // C: steed.c dismount_steed
    pub(crate) fn dismount_steed(&mut self, _reason: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("dismount_steed");
    }

    /// C `exercise_steed`: a stub for S1.
    // C: steed.c exercise_steed
    pub(crate) fn exercise_steed(&mut self) {
        self.entered_stub("exercise_steed");
    }

    /// C `joust`: a stub for S1.
    // C: uhitm.c joust
    pub(crate) fn joust(
        &mut self,
        _mon: ActorId,
        _obj: ItemId,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("joust");
        0
    }

    /// C `kick_steed`: a stub for S1.
    // C: steed.c kick_steed
    pub(crate) fn kick_steed(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("kick_steed");
    }

    /// C `doloot`'s direction, towards a saddled monster: a stub for S1.
    // C: pickup.c doloot
    pub(crate) fn loot_aimed(
        &mut self,
        _dir: Option<(i32, i32, i32)>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("loot_mon");
        false
    }

    /// C `loot_mon`: a stub for S1.
    // C: pickup.c loot_mon
    pub(crate) fn loot_mon(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("loot_mon");
        false
    }

    /// C `loot_mon`: a stub for S1.
    // C: pickup.c loot_mon
    pub(crate) fn loot_mon_answered(
        &mut self,
        _mon: ActorId,
        _reply: &Reply,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("loot_mon");
    }

    /// C `poly_steed`: a stub for S1.
    // C: steed.c poly_steed
    pub(crate) fn poly_steed(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("poly_steed");
    }

    /// C `steed_vs_stealth`: a stub for S1.
    // C: polyself.c steed_vs_stealth
    pub(crate) fn steed_vs_stealth(&mut self) {
        self.entered_stub("steed_vs_stealth");
    }

    /// C `use_saddle`: a stub for S1.
    // C: steed.c use_saddle
    pub(crate) fn use_saddle(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_saddle");
        false
    }

    /// C `use_saddle`: a stub for S1.
    // C: steed.c use_saddle
    pub(crate) fn use_saddle_aimed(
        &mut self,
        _obj: Option<ItemId>,
        _dir: Option<(i32, i32, i32)>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_saddle");
        false
    }

    /// C `zap_steed`: a stub for S1.
    // C: zap.c zap_steed
    pub(crate) fn zap_steed(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("zap_steed");
        false
    }
}
