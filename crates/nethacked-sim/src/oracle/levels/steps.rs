//! The engine's steps of [`LevelMode::Load`](super::run::LevelMode): what `makelevel` does before
//! `load_special` and `makemaz`.

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// `makelevel`'s start: the level of rock, in the making.
fn begin(w: &mut SimulationWorld) {
    w.in_mklev = true;
    w.oinit();
    w.clear_level_structures();
}

/// `load_special(file)`, or `makemaz`'s own maze for a level without a file.
pub(super) fn load(w: &mut SimulationWorld, file: &str, events: &mut Vec<GameEvent>) {
    begin(w);
    if file == "-" {
        w.makemaz("", events);
    } else {
        w.load_special(file, events);
    }
}
