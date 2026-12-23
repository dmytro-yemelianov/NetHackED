//! C `mkroom.c`: the rooms full of monsters, the swamps and the undead. R1's.

use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `sroom` is an index of `svr.rooms`.
    // C: mkroom.c fill_zoo
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn fill_zoo(&mut self, _sroom: usize, _events: &mut Vec<GameEvent>) {
        self.entered_stub("fill_zoo");
    }

    /// `type` is C's `rtype`.
    // C: mkroom.c mkzoo
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn mkzoo(&mut self, _type: i8, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mkzoo");
    }

    // C: mkroom.c mkswamp
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn mkswamp(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mkswamp");
    }

    // C: mkroom.c mkundead
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn mkundead(
        &mut self,
        _mm: Coord,
        _revive_corpses: bool,
        _mm_flags: MmFlags,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mkundead");
    }
}
