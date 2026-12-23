//! C `dungeon.c`: the overview of the dungeon (`mapseen`) and its commands. V1's.

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `dooverview()`: `^O` and `#overview`. Returns whether the command took time.
    // C: dungeon.c dooverview
    pub fn dooverview(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("dooverview");
        false
    }

    /// C `donamelevel()`: `#annotate`. Returns whether the command took time.
    // C: dungeon.c donamelevel
    pub fn donamelevel(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("donamelevel");
        false
    }
}
