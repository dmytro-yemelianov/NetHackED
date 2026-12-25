//! The stubs of card E2 of M7b: the card's port replaces each.

use crate::{Coord, GameEvent, SimulationWorld};
use nethacked_arena::ItemId;

impl SimulationWorld {
    // C: eat.c Popeye
    #[allow(non_snake_case)] // C's name
    pub(crate) fn Popeye(&mut self, _threat: i32) -> bool {
        self.entered_stub("Popeye");
        false
    }

    // C: timeout.c hatch_egg
    pub(crate) fn hatch_egg(&mut self, _obj: ItemId, _timeout: u64, _events: &mut Vec<GameEvent>) {
        self.entered_stub("hatch_egg");
    }

    // C: invent.c obj_here
    pub(crate) fn obj_here(&mut self, _obj: ItemId, _at: Coord) -> bool {
        self.entered_stub("obj_here");
        false
    }

    // C: eat.c opentin
    pub(crate) fn opentin(&mut self, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("opentin");
        0
    }

    // C: eat.c start_tin
    pub(crate) fn start_tin(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("start_tin");
    }

    // C: eat.c tin_ok
    pub(crate) fn tin_ok(&self, _obj: ItemId) -> crate::untrap::GetobjOk {
        self.entered_stub("tin_ok");
        crate::untrap::GetobjOk::Exclude
    }

    // C: part of apply.c use_tinning_kit
    pub(crate) fn tin_chosen(&mut self, _kit: ItemId, _corpse: ItemId, _: &mut Vec<GameEvent>) {
        self.entered_stub("use_tinning_kit");
    }

    // The answer to "Eat it?" of an opened tin.
    // C: part of eat.c consume_tin
    pub(crate) fn tin_eaten(&mut self, _tin: ItemId, _eat: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("tin_eaten");
    }

    // C: apply.c tinnable
    pub(crate) fn tinnable(&self, _corpse: ItemId) -> bool {
        self.entered_stub("tinnable");
        false
    }

    // C: eat.c use_tin_opener
    pub(crate) fn use_tin_opener(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("use_tin_opener");
        0
    }

    // C: apply.c use_tinning_kit
    pub(crate) fn use_tinning_kit(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("use_tinning_kit");
    }

    // C: eat.c use_up_tin
    pub(crate) fn use_up_tin(&mut self, _tin: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("use_up_tin");
    }

    // C: eat.c vomit
    pub(crate) fn vomit(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("vomit");
    }

    // C: timeout.c vomiting_dialogue
    pub(crate) fn vomiting_dialogue(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("vomiting_dialogue");
    }
}
