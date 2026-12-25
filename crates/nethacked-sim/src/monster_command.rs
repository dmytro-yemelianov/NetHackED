//! `#monster`: what the hero's form does (C cmd.c, polyself.c).

#![allow(dead_code, clippy::ptr_arg)] // stubs: card H2 removes this as it gives them bodies and callers

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `domonability`: a stub for H2.
    // C: cmd.c domonability
    pub(crate) fn domonability(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("domonability");
    }

    /// C `domonability`: a stub for H2.
    // C: cmd.c domonability
    pub(crate) fn hide_or_web(&mut self, _reply: &Reply, _events: &mut Vec<GameEvent>) {
        self.entered_stub("domonability");
    }

    /// C `dogaze`: a stub for H2.
    // C: polyself.c dogaze
    pub(crate) fn gaze_answered(
        &mut self,
        _target: ActorId,
        _rest: &[ActorId],
        _yes: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("dogaze");
    }

    /// C `dobreathe`: a stub for H2.
    // C: polyself.c dobreathe
    pub(crate) fn dobreathe_aimed(
        &mut self,
        _obj: Option<ItemId>,
        _dir: Option<(i32, i32, i32)>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("dobreathe");
        false
    }

    /// C `dospit`: a stub for H2.
    // C: polyself.c dospit
    pub(crate) fn dospit_aimed(
        &mut self,
        _obj: Option<ItemId>,
        _dir: Option<(i32, i32, i32)>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("dospit");
        false
    }
}
