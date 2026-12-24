//! What is written on the floor (C engrave.c).

use nethacked_core::engraving::Engraving;
use nethacked_types::Coord;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `engr_at(x, y)`: the engraving at `at`.
    // C: engrave.c engr_at
    pub(crate) fn engr_at(&self, at: Coord) -> Option<&Engraving> {
        self.level.engravings.get(&at)
    }
}
