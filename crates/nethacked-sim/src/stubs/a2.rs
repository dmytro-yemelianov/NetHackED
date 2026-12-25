//! The stubs of card A2 of M7b: the card's port replaces each.

use crate::{GameEvent, SimulationWorld};
use nethacked_arena::{ActorId, ItemId};

impl SimulationWorld {
    // C: artifact.c arti_invoke
    pub(crate) fn arti_invoke(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("arti_invoke");
        0
    }

    // C: artifact.c artifact_has_invprop
    pub(crate) fn artifact_has_invprop(&mut self, _otmp: ItemId, _inv_prop: u8) -> bool {
        self.entered_stub("artifact_has_invprop");
        false
    }

    // C: artifact.c disp_artifact_discoveries
    pub(crate) fn disp_artifact_discoveries(&mut self, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("disp_artifact_discoveries");
        0
    }

    // C: artifact.c finesse_ahriman
    pub(crate) fn finesse_ahriman(&mut self, _obj: ItemId) -> bool {
        self.entered_stub("finesse_ahriman");
        false
    }

    // C: mplayer.c mplayer_talk
    pub(crate) fn mplayer_talk(&mut self, _mtmp: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mplayer_talk");
    }
}
