//! The stubs that card Q1 of M7 ports (the plan's Stubs table).

use nethacked_arena::ItemId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: apply.c:711 o_unleash
    // not ported: o_unleash (Q1)
    pub(crate) fn o_unleash(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("o_unleash");
    }

    // C: artifact.c:1131 undiscovered_artifact
    // not ported: undiscovered_artifact (Q1)
    pub(crate) fn undiscovered_artifact(&self, _m: usize) -> bool {
        self.entered_stub("undiscovered_artifact");
        false
    }
}
