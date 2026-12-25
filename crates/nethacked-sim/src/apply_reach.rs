//! The whip, the pole-weapons, the grapple, the chewing hero and the ball carried along (C apply.c, quest.c, ball.c, hack.c).

#![allow(dead_code, clippy::ptr_arg)] // stubs: card T2 removes this as it gives them bodies and callers

use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::question::ZapRest;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `could_pole_mon`: a stub for T2.
    // C: apply.c could_pole_mon
    pub(crate) fn could_pole_mon(&mut self) -> bool {
        self.entered_stub("could_pole_mon");
        false
    }

    /// C `finish_quest`: a stub for T2.
    // C: quest.c finish_quest
    pub(crate) fn finish_quest(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("finish_quest");
    }

    /// C `lift_covet_and_placebc`: a stub for T2.
    // C: ball.c lift_covet_and_placebc
    pub(crate) fn lift_covet_and_placebc(&mut self, _pin: u8) {
        self.entered_stub("lift_covet_and_placebc");
    }

    /// C `still_chewing`: a stub for T2.
    // C: hack.c still_chewing
    pub(crate) fn still_chewing(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("still_chewing");
        false
    }

    /// C `unplacebc_and_covet_placebc`: a stub for T2.
    // C: ball.c unplacebc_and_covet_placebc
    pub(crate) fn unplacebc_and_covet_placebc(&mut self) -> i32 {
        self.entered_stub("unplacebc_and_covet_placebc");
        0
    }

    /// C `use_grapple`: a stub for T2.
    // C: apply.c use_grapple
    pub(crate) fn use_grapple(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_grapple");
        false
    }

    /// C `use_grapple`: a stub for T2.
    // C: apply.c use_grapple
    pub(crate) fn grapple_aimed(
        &mut self,
        _obj: ItemId,
        _at: Option<Coord>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("use_grapple");
    }

    /// C `use_grapple`: a stub for T2.
    // C: apply.c use_grapple
    pub(crate) fn grapple_chosen(
        &mut self,
        _obj: ItemId,
        _at: Coord,
        _tohit: u8,
        _choice: Option<usize>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("use_grapple");
    }

    /// C `use_pole`: a stub for T2.
    // C: apply.c use_pole
    pub(crate) fn use_pole(
        &mut self,
        _obj: ItemId,
        _autohit: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_pole");
        false
    }

    /// C `use_pole`: a stub for T2.
    // C: apply.c use_pole
    pub(crate) fn pole_aimed(
        &mut self,
        _obj: ItemId,
        _at: Option<Coord>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("use_pole");
    }

    /// C `use_whip`: a stub for T2.
    // C: apply.c use_whip
    pub(crate) fn use_whip(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_whip");
        false
    }

    /// C `use_whip`: a stub for T2.
    // C: apply.c use_whip
    pub(crate) fn use_whip_aimed(
        &mut self,
        _obj: Option<ItemId>,
        _dir: Option<(i32, i32, i32)>,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_whip");
        false
    }

    /// C `weffects` after the shopkeeper's question (`still_chewing` asks it
    /// too): a stub for T2.
    // C: zap.c weffects
    pub(crate) fn zap_after_payment(&mut self, _rest: ZapRest, _events: &mut Vec<GameEvent>) {
        self.entered_stub("weffects");
    }

    /// C `use_pole` after "Really attack?": a stub for T2.
    // C: apply.c use_pole
    pub(crate) fn pole_attack_agreed(
        &mut self,
        _pole: ItemId,
        _mon: ActorId,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("use_pole");
    }
}
