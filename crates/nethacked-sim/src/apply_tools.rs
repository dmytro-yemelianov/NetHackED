//! The towel, the grease, the stones, the figurine and the traps that are set (C apply.c).

#![allow(dead_code, clippy::ptr_arg)] // stubs: card T1 removes this as it gives them bodies and callers

use nethacked_arena::ItemId;
use nethacked_core::Reply;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `fig_transform`: a stub for T1.
    // C: apply.c fig_transform
    pub(crate) fn fig_transform(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("fig_transform");
    }

    /// C `reset_trapset`: a stub for T1.
    // C: apply.c reset_trapset
    pub(crate) fn reset_trapset(&mut self) {
        self.entered_stub("reset_trapset");
    }

    /// C `set_trap`: a stub for T1.
    // C: apply.c set_trap
    pub(crate) fn set_trap(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("set_trap");
        false
    }

    /// C `use_figurine`: a stub for T1.
    // C: apply.c use_figurine
    pub(crate) fn use_figurine(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_figurine");
        false
    }

    /// C `use_figurine`: a stub for T1.
    // C: apply.c use_figurine
    pub(crate) fn use_figurine_aimed(
        &mut self,
        _obj: Option<ItemId>,
        _dir: Option<(i32, i32, i32)>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_figurine");
        false
    }

    /// C `use_grease`: a stub for T1.
    // C: apply.c use_grease
    pub(crate) fn use_grease(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_grease");
        false
    }

    /// C `use_grease`: a stub for T1.
    // C: apply.c use_grease
    pub(crate) fn grease_picked(
        &mut self,
        _obj: ItemId,
        _reply: &Reply,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_grease");
        false
    }

    /// C `use_stone`: a stub for T1.
    // C: apply.c use_stone
    pub(crate) fn use_stone(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_stone");
        false
    }

    /// C `use_stone`: a stub for T1.
    // C: apply.c use_stone
    pub(crate) fn stone_picked(
        &mut self,
        _obj: ItemId,
        _reply: &Reply,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_stone");
        false
    }

    /// C `use_towel`: a stub for T1.
    // C: apply.c use_towel
    pub(crate) fn use_towel(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_towel");
        false
    }

    /// C `use_trap`: a stub for T1.
    // C: apply.c use_trap
    pub(crate) fn use_trap(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("use_trap");
    }

    /// C `use_trap`: a stub for T1.
    // C: apply.c use_trap
    pub(crate) fn trap_continued(
        &mut self,
        _obj: ItemId,
        _chance: i32,
        _yes: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("use_trap");
    }
}
