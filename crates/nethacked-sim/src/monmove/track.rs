//! The hero's track and a monster's own (W1; C track.c, mon.c `mon_track_clear`).

use nethacked_arena::{ActorId, MCoord};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `settrack()` (track.c): the hero's square goes into the level's
    /// `utrack`. Called once per turn after the hero's movement is allotted
    /// (allmain.c:242). Stub (W1): nothing.
    // C: track.c settrack
    pub fn settrack(&mut self) {
        self.entered_stub("settrack");
    }

    /// C `mon_track_clear(mon)` (mon.c): the monster forgets its own track.
    // C: mon.c mon_track_clear
    pub fn mon_track_clear(&mut self, mon: ActorId) {
        self.entered_stub("mon_track_clear");
        if let Some(m) = self.arena.actors.get_mut(mon) {
            m.mon.mtrack = [MCoord::default(); 4];
        }
    }
}
