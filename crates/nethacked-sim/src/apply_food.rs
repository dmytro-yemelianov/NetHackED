//! The book flipped through, the pie, the royal jelly and the unicorn horn (C apply.c).

#![allow(dead_code, clippy::ptr_arg)] // stubs: card T3 removes this as it gives them bodies and callers

use nethacked_arena::ItemId;
use nethacked_core::Reply;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `flip_through_book`: a stub for T3.
    // C: apply.c flip_through_book
    pub(crate) fn flip_through_book(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("flip_through_book");
        false
    }

    /// C `use_cream_pie`: a stub for T3.
    // C: apply.c use_cream_pie
    pub(crate) fn use_cream_pie(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_cream_pie");
        false
    }

    /// C `use_royal_jelly`: a stub for T3.
    // C: apply.c use_royal_jelly
    pub(crate) fn use_royal_jelly(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_royal_jelly");
        false
    }

    /// C `use_royal_jelly`: a stub for T3.
    // C: apply.c use_royal_jelly
    pub(crate) fn jelly_picked(
        &mut self,
        _jelly: ItemId,
        _split_from: Option<ItemId>,
        _reply: &Reply,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_royal_jelly");
        false
    }

    /// C `use_unicorn_horn`: a stub for T3.
    // C: apply.c use_unicorn_horn
    pub(crate) fn use_unicorn_horn(&mut self, _obj: Option<ItemId>, _events: &mut Vec<GameEvent>) {
        self.entered_stub("use_unicorn_horn");
    }
}
