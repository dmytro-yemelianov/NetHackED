//! The stubs of card K1 of M7b: the card's port replaces each.

use crate::{GameEvent, SimulationWorld};

impl SimulationWorld {
    // C: dig.c zap_dig
    pub(crate) fn zap_dig(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("zap_dig");
    }
}
