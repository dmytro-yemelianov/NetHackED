//! C `mkmap.c`: the caves of `des.level_init`. M2's.

use crate::splev::LevInit;
use crate::world::SimulationWorld;

mod drawbridge;

impl SimulationWorld {
    // C: mkmap.c flood_fill_rm
    pub fn flood_fill_rm(&mut self, _sx: i32, _sy: i32, _rmno: i32, _lit: bool, _anyroom: bool) {
        self.entered_stub("flood_fill_rm");
    }

    // C: mkmap.c mkmap
    pub fn mkmap(&mut self, _init_lev: &LevInit) {
        self.entered_stub("mkmap");
    }
}
