//! The leash and the whistles (C apply.c).

#![allow(dead_code, clippy::ptr_arg)] // stubs: card L1 removes this as it gives them bodies and callers

use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `check_leash`: a stub for L1.
    // C: apply.c check_leash
    pub(crate) fn check_leash(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("check_leash");
    }

    /// C `get_mleash`: a stub for L1.
    // C: apply.c get_mleash
    pub(crate) fn get_mleash(&mut self, _mon: ActorId) -> Option<ItemId> {
        self.entered_stub("get_mleash");
        None
    }

    /// C `leashable`: a stub for L1.
    // C: apply.c leashable
    pub(crate) fn leashable(&mut self, _mon: ActorId) -> bool {
        self.entered_stub("leashable");
        false
    }

    /// C `m_unleash`: a stub for L1.
    // C: apply.c m_unleash
    pub(crate) fn m_unleash(
        &mut self,
        _mon: ActorId,
        _feedback: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("m_unleash");
    }

    /// C `next_to_u`: a stub for L1.
    // C: apply.c next_to_u
    pub(crate) fn next_to_u(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("next_to_u");
        false
    }

    /// C `number_leashed`: a stub for L1.
    // C: apply.c number_leashed
    pub(crate) fn number_leashed(&mut self) -> usize {
        self.entered_stub("number_leashed");
        0
    }

    /// C `o_unleash`: a stub for L1.
    // C: apply.c o_unleash
    pub(crate) fn o_unleash(&mut self, _obj: ItemId) {
        self.entered_stub("o_unleash");
    }

    /// C `unleash_all`: a stub for L1.
    // C: apply.c unleash_all
    pub(crate) fn unleash_all(&mut self) {
        self.entered_stub("unleash_all");
    }

    /// C `use_leash`: a stub for L1.
    // C: apply.c use_leash
    pub(crate) fn use_leash(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_leash");
        false
    }

    /// C `use_leash`: a stub for L1.
    // C: apply.c use_leash
    pub(crate) fn use_leash_aimed(
        &mut self,
        _obj: Option<ItemId>,
        _dir: Option<(i32, i32, i32)>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_leash");
        false
    }

    /// C `use_magic_whistle`: a stub for L1.
    // C: apply.c use_magic_whistle
    pub(crate) fn use_magic_whistle(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("use_magic_whistle");
    }

    /// C `use_whistle`: a stub for L1.
    // C: apply.c use_whistle
    pub(crate) fn use_whistle(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("use_whistle");
    }
}
