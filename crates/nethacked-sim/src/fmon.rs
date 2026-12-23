//! C's `fmon`, the chain of the monsters of the level, newest first
//! (M5a X1). Every walk over the monsters of the level uses [`SimulationWorld::fmon`].

use std::collections::HashMap;

use nethacked_arena::{ActorId, ActorRecord, ItemLocation};
use nethacked_data::WornMask;

use crate::mtravel::is_migrating;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The monsters of the level in C's order: the highest birth number first.
    /// The dead stay in it until they are freed (C `dmonsfree`); the hero is
    /// not in it, nor one on `migrating_mons` that is still in the arena.
    // C: mon.c movemon (the walk over `fmon`)
    pub fn fmon(&self) -> Vec<ActorId> {
        let mut ids = self.arena.fmon_order();
        let actors = &self.arena.actors;
        ids.retain(|id| *id != self.player_id && !is_migrating(&actors[*id]));
        ids
    }

    /// C restore.c `restmonchn`: the monsters of a stored level come back in
    /// their slot order, with births above the hero's that keep their order in
    /// `fmon`. The old handle of a wielded weapon is cleared; the pack gives it back.
    // C: restore.c restmonchn
    pub(crate) fn restore_monsters(
        &mut self,
        monsters: Vec<(ActorId, ActorRecord)>,
    ) -> HashMap<ActorId, ActorId> {
        let mut births: Vec<u64> = monsters.iter().map(|(_, m)| m.mon.birth).collect();
        births.sort_unstable();
        let base = self
            .arena
            .actors
            .iter()
            .map(|(_, a)| a.mon.birth)
            .max()
            .unwrap_or(0);
        let mut map = HashMap::new();
        for (old, mut m) in monsters {
            m.mon.birth = base + 1 + births.partition_point(|b| *b < m.mon.birth) as u64;
            m.mon.mw = None;
            map.insert(old, self.arena.actors.insert(m));
        }
        map
    }

    /// C restore.c:432: a restored monster's weapon is the object of its pack
    /// that has `W_WEP`, because restored objects get new ids.
    // C: restore.c restmonchn
    pub(crate) fn restore_wielded_by_monsters(&mut self, monsters: impl Iterator<Item = ActorId>) {
        for mon in monsters {
            self.restshk(mon, false);
            self.restpriest(mon, false);
            let wielded = self.arena.items.iter().find_map(|(id, item)| {
                (item.location == ItemLocation::CarriedBy(mon)
                    && item.obj.owornmask & WornMask::W_WEP.0 != 0)
                    .then_some(id)
            });
            if let Some(actor) = self.arena.actors.get_mut(mon) {
                actor.mon.mw = wielded;
            }
        }
    }
}
