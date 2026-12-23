//! C `selvar.c`. E1's.

use crate::world::NhRect;
use nethacked_types::Coord;

use super::Selection;
use crate::world::SimulationWorld;

/// C `int (*selection_flood_check_func)(coordxy, coordxy)`.
pub type FloodChk = fn(&SimulationWorld, i32, i32) -> bool;

impl Selection {
    // C: selvar.c selection_clear
    pub fn selection_clear(&mut self, _val: i32) {
        crate::stubs::entered_stub("selection_clear");
    }

    // C: selvar.c selection_clone
    pub fn selection_clone(&self) -> Selection {
        crate::stubs::entered_stub("selection_clone");
        Selection::default()
    }

    // C: selvar.c selection_getbounds
    pub fn selection_getbounds(&mut self, _b: &mut NhRect) {
        crate::stubs::entered_stub("selection_getbounds");
    }

    // C: selvar.c selection_do_grow
    pub fn selection_do_grow(&mut self, _dir: i32) {
        crate::stubs::entered_stub("selection_do_grow");
    }

    // C: selvar.c selection_floodfill
    pub fn selection_floodfill(
        &mut self,
        world: &SimulationWorld,
        _x: i32,
        _y: i32,
        _diagonals: bool,
    ) {
        world.entered_stub("selection_floodfill");
    }

    /// None where C returns 0 and sets `x` and `y` to -1.
    // C: selvar.c selection_rndcoord
    pub fn selection_rndcoord(
        &mut self,
        world: &mut SimulationWorld,
        _removeit: bool,
    ) -> Option<Coord> {
        world.entered_stub("selection_rndcoord");
        None
    }

    /// `func` holds C's `arg`.
    // C: selvar.c selection_iterate
    pub fn selection_iterate(&self, _func: &mut dyn FnMut(i32, i32)) {
        crate::stubs::entered_stub("selection_iterate");
    }
}

impl SimulationWorld {
    // C: selvar.c set_selection_floodfillchk
    pub fn set_selection_floodfillchk(&mut self, _f: FloodChk) {
        self.entered_stub("set_selection_floodfillchk");
    }
}
