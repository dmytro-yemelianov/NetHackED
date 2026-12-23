//! C `extralev.c` and `mklev.c`: the Rogue level. M2's.

use nethacked_types::TrapType;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    // C: extralev.c makeroguerooms
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn makeroguerooms(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("makeroguerooms");
    }

    // C: extralev.c makerogueghost
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn makerogueghost(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("makerogueghost");
    }

    // C: mklev.c traptype_roguelvl
    pub fn traptype_roguelvl(&mut self) -> Option<TrapType> {
        self.entered_stub("traptype_roguelvl");
        None
    }
}
