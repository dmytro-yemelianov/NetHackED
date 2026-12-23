//! C `sp_lev.c`: a piece of map given as text. L2's.

use crate::world::SimulationWorld;

/// C `struct mapfragment` (sp_lev.h).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapFragment {
    pub wid: i32,
    pub hei: i32,
    /// The rows one after another.
    pub data: Vec<u8>,
}

impl MapFragment {
    // C: sp_lev.c mapfrag_fromstr
    pub fn mapfrag_fromstr(_str: &str) -> Option<MapFragment> {
        crate::stubs::entered_stub("mapfrag_fromstr");
        None
    }

    // C: sp_lev.c mapfrag_free
    pub fn mapfrag_free(_mf: &mut Option<MapFragment>) {
        crate::stubs::entered_stub("mapfrag_free");
    }

    // C: sp_lev.c mapfrag_match
    pub fn mapfrag_match(&self, world: &SimulationWorld, _x: i32, _y: i32) -> bool {
        world.entered_stub("mapfrag_match");
        false
    }
}
