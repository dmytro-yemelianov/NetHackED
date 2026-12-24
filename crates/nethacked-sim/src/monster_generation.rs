//! The random monster of a turn (C allmain.c).

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `maybe_generate_rnd_mon`: one chance in 70 (50 below the Castle,
    /// 25 for a demigod) of a random monster at a random spot out of the
    /// hero's sight.
    // C: allmain.c maybe_generate_rnd_mon
    pub(crate) fn maybe_generate_rnd_mon(&mut self, events: &mut Vec<GameEvent>) {
        let castle = self.dungeon.topology.stronghold_level;
        let deep = self.cur_depth() > self.depth(castle);
        let one_in = match (self.plight.uevent.udemigod, deep) {
            (true, _) => 25,
            (_, true) => 50,
            _ => 70,
        };
        if self.rn2(one_in) == 0 {
            self.makemon(None, None, MmFlags::NONE, events);
        }
    }
}
