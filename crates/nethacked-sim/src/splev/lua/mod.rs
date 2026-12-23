//! C `nhlua.c`, `nhlobj.c` and the shared half of `sp_lev.c`: the way into a level file. G1's.

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `load_special(name)`: run the level file `name` (`oracle.lua`) over the level in the
    /// making. False, with nothing changed, when there is no such file.
    // C: sp_lev.c load_special
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn load_special(&mut self, _name: &str, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("load_special");
        false
    }
}
