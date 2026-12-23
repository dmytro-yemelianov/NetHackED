//! A monster that leaves the level in the middle of something (GR24-13; C mon.c `m_into_limbo`,
//! `deal_with_overcrowding`).
//!
//! C moves the struct to `migrating_mons` and it stays valid: the caller of `mnexto` or
//! `minliquid` goes on with it, at <0,0>, and what it still does to it lasts. Here the monster
//! waits in `migrating` at once, and its actor stays in the arena, off the map, until
//! [`SimulationWorld::migrants_leave`]: as a dead one does until `dmonsfree`. It is not on `fmon`.

use nethacked_arena::{ActorId, ActorRecord};

use super::{migr, MON_LIMBO, MON_MIGRATING};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// C `mon->mstate & MON_MIGRATING`: it is on `migrating_mons`, on no level.
pub(crate) fn is_migrating(m: &ActorRecord) -> bool {
    m.mon.mstate & MON_MIGRATING != 0
}

impl SimulationWorld {
    /// C `m_into_limbo(mtmp)` (mon.c:3834): `mon` waits to come back to this
    /// level, near its square.
    // C: mon.c m_into_limbo
    pub fn m_into_limbo(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.arena.actors[mon].mon.mstate |= MON_LIMBO;
        let here = (self.current_branch, self.depth);
        self.lets_go_before_it_migrates(mon, events);
        self.migrate(mon, here, (migr::APPROX_XY, None), true);
    }

    /// C `deal_with_overcrowding(mon)` (mon.c:3986): `mon` has no room, so it
    /// waits in limbo to come back.
    // not modelled: the endgame's `elemental_clog` (M8), which spares those
    // `ok_to_obliterate` keeps; the `m_monnam` of a debug line (M8)
    // C: mon.c deal_with_overcrowding
    pub fn deal_with_overcrowding(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.m_into_limbo(mon, events);
    }

    /// Those that left the level in the middle of something leave the arena: what was done to
    /// them, and given to them, after they left goes along. One that died off the map is no more
    /// on its way; one that was placed on the map again is back with its pack.
    pub(crate) fn migrants_leave(&mut self) {
        for i in (0..self.migrating.len()).rev() {
            let Some(mon) = self.migrating[i].stays.take() else {
                continue;
            };
            let Some(m) = self.arena.actors.get(mon) else {
                continue;
            };
            if m.hp == 0 || m.is_dead {
                self.migrating.remove(i); // `dmonsfree` has its actor
                self.arena.actors[mon].mon.mstate &= !MON_MIGRATING;
                continue;
            }
            if !is_migrating(m) {
                let mig = self.migrating.remove(i);
                self.gets_back_its_pack(mon, mig.pack);
                continue;
            }
            let Some((mut actor, given)) = self.unlink_mon(mon) else {
                continue;
            };
            let mig = &mut self.migrating[i];
            actor.mon.wormno = mig.actor.mon.wormno;
            mig.actor = actor;
            mig.pack.extend(given);
        }
        // one taken from `migrating` meanwhile is another actor now
        let left = self.arena.actors.iter().filter(|(_, m)| is_migrating(m));
        let left: Vec<ActorId> = left.map(|(id, _)| id).collect();
        for mon in left {
            self.arena.destroy_actor(mon);
        }
    }
}

impl SimulationWorld {
    /// `mon` finds no room on a plane of the endgame.
    // not ported: elemental_clog (W1)
    // C: mon.c elemental_clog
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn elemental_clog(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.entered_stub("elemental_clog");
        let _ = (mon, events);
    }
}
