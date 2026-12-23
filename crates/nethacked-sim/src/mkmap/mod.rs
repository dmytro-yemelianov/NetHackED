//! C `mkmap.c`: the caves of `des.level_init`. M2's.

use crate::splev::LevInit;
use crate::world::SimulationWorld;

mod drawbridge;
mod flood;

pub use flood::Flooded;

impl SimulationWorld {
    // C: mkmap.c mkmap
    pub fn mkmap(&mut self, _init_lev: &LevInit) {
        self.entered_stub("mkmap");
    }
}
