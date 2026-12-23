//! C `dbridge.c`: the drawbridge a level file asks for. M2's.

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `dir` is C's `DB_*` number.
    // C: dbridge.c create_drawbridge
    pub fn create_drawbridge(&mut self, _x: i32, _y: i32, _dir: i32, _flag: bool) -> bool {
        self.entered_stub("create_drawbridge");
        false
    }

    // C: dbridge.c get_wall_for_db
    pub fn get_wall_for_db(&self, _x: &mut i32, _y: &mut i32) {
        self.entered_stub("get_wall_for_db");
    }
}
