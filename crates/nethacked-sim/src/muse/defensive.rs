//! A monster's defensive items (C muse.c). X1 wrote the seams; U1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_arena::ItemId;

impl SimulationWorld {
    /// C `use_defensive(mon)` (muse.c). Stub (U1): 0.
    // C: muse.c use_defensive
    pub fn use_defensive(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("use_defensive");
        0
    }

    /// C `precheck(mon, obj)` (muse.c). Stub (U1): 0.
    // C: muse.c precheck
    pub fn precheck(&mut self, _mon: ActorId, _obj: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("precheck");
        0
    }

    /// C `mzapwand(mon, obj, self_zap)` (muse.c). Stub (U1): nothing.
    // C: muse.c mzapwand
    pub fn mzapwand(
        &mut self,
        _mon: ActorId,
        _obj: ItemId,
        _self_zap: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mzapwand");
    }

    /// C `mquaffmsg(mon, obj)` (muse.c). Stub (U1): nothing.
    // C: muse.c mquaffmsg
    pub fn mquaffmsg(&mut self, _mon: ActorId, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mquaffmsg");
    }

    /// C `mreadmsg(mon, obj)` (muse.c). Stub (U1): nothing.
    // C: muse.c mreadmsg
    pub fn mreadmsg(&mut self, _mon: ActorId, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mreadmsg");
    }

    /// C `mplayhorn(mon, obj, self_play)` (muse.c). Stub (U1): nothing.
    // C: muse.c mplayhorn
    pub fn mplayhorn(
        &mut self,
        _mon: ActorId,
        _obj: ItemId,
        _self_play: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mplayhorn");
    }
}
