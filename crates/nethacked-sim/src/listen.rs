//! The stethoscope, the status lines and the tipped hat (C apply.c, insight.c, sounds.c).

#![allow(dead_code, clippy::ptr_arg)] // stubs: card L1 removes this as it gives them bodies and callers

use nethacked_arena::{ActorId, ItemId};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `use_stethoscope`: a stub for L1.
    // C: apply.c use_stethoscope
    pub(crate) fn use_stethoscope(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_stethoscope");
        false
    }

    /// C `use_stethoscope`: a stub for L1.
    // C: apply.c use_stethoscope
    pub(crate) fn use_stethoscope_aimed(
        &mut self,
        _obj: Option<ItemId>,
        _dir: Option<(i32, i32, i32)>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_stethoscope");
        false
    }

    /// C `mstatusline`: a stub for L1.
    // C: insight.c mstatusline
    pub(crate) fn mstatusline(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mstatusline");
    }

    /// C `ustatusline`: a stub for L1.
    // C: insight.c ustatusline
    pub(crate) fn ustatusline(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("ustatusline");
    }

    /// C `tiphat`: a stub for L1.
    // C: sounds.c tiphat
    pub(crate) fn tiphat(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("tiphat");
        false
    }

    /// C `tiphat`: a stub for L1.
    // C: sounds.c tiphat
    pub(crate) fn tiphat_aimed(
        &mut self,
        _obj: Option<ItemId>,
        _dir: Option<(i32, i32, i32)>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("tiphat");
        false
    }
}
