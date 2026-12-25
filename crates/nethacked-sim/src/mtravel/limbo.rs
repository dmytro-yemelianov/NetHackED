//! A monster that leaves the level in the middle of something (GR24-13; C mon.c `m_into_limbo`,
//! `deal_with_overcrowding`).
//!
//! C moves the struct to `migrating_mons` and it stays valid: the caller of `mnexto` or
//! `minliquid` goes on with it, at <0,0>, and what it still does to it lasts. Here the monster
//! waits in `migrating` at once, and its actor stays in the arena, off the map, until
//! [`SimulationWorld::migrants_leave`]: as a dead one does until `dmonsfree`. It is not on `fmon`.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::generation::is_home_elemental;
use nethacked_i18n::{Messages, Sense};

use super::{migr, MON_ENDGAME_MIGR, MON_LIMBO, MON_MIGRATING, MON_OBLITERATE};
use crate::events::GameEvent;
use crate::mturn::swap::tame;
use crate::world::{say, SimulationWorld};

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
        self.migrate(mon, here, (migr::APPROX_XY, None), true, events);
    }

    /// C `deal_with_overcrowding(mon)` (mon.c:3986): `mon` has no room, so it
    /// waits in limbo to come back; in the endgame another makes room for it.
    // not modelled: the `m_monnam` of a debug line (M8)
    // C: mon.c deal_with_overcrowding
    pub fn deal_with_overcrowding(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.in_endgame() {
            self.elemental_clog(mon, events);
        } else {
            self.m_into_limbo(mon, events);
        }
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
                let mig = self.migrating.remove(i); // `dmonsfree` has its actor
                self.discard_pack(mig.pack);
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
    /// C `elemental_clog(mon)`: `mon` finds no room on a plane of the endgame. A monster that
    /// may go is no more and `mon` takes its square; else `mon` waits on the next plane.
    // C: mon.c elemental_clog
    pub(crate) fn elemental_clog(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if !self.in_endgame() {
            return;
        }
        let (now, last) = (self.scheduler.turn, self.water.clog_msgmv);
        if last == 0 || now.saturating_sub(last) > 200 {
            if last == 0 || self.rn2(2) != 0 {
                let you = Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale);
                say(events, &Messages::besieged(you, self.locale));
            }
            self.water.clog_msgmv = now;
        }
        if let Some(gone) = self.makes_room_for(mon) {
            let at = self.arena.actors[gone].coord;
            self.arena.actors[gone].mon.mstate |= MON_OBLITERATE;
            self.mongone(gone, events);
            self.rloc_to(mon, at, events);
        } else if !self.at_level(self.dungeon.topology.astral_level) {
            // last resort: it migrates to the next plane
            self.arena.actors[mon].mon.mstate |= MON_ENDGAME_MIGR;
            let next = (self.current_branch, self.depth - 1);
            self.lets_go_before_it_migrates(mon, events);
            self.migrate(mon, next, (migr::RANDOM, None), true, events);
        }
    }

    /// Whom `elemental_clog` wipes out for `mon`: an elemental of another plane, else one of
    /// this plane, else the weakest of the wild ones before the first pet (the last that was
    /// weaker than those before it), else another wild one, else that pet.
    // C: mon.c elemental_clog
    fn makes_room_for(&self, mon: ActorId) -> Option<ActorId> {
        let plane = self.monster_spawn_context().endgame_plane;
        let mut m = [None; 5]; // C m1 to m5
        let mut m_lev = 0;
        for id in self.fmon() {
            let rec = &self.arena.actors[id];
            let off = rec.coord.x == 0 && rec.coord.y == 0;
            if rec.is_dead || rec.hp == 0 || id == mon || off {
                continue;
            }
            if self.mon_has_amulet(id) || !self.ok_to_obliterate(id) {
                continue;
            }
            let elemental = self.mdat(id).filter(|d| d.glyph == 'E'); // S_ELEMENTAL
            if let Some(d) = elemental {
                m[usize::from(is_home_elemental(d, plane))].get_or_insert(id);
            } else if tame(rec) {
                m[4].get_or_insert(id);
                break;
            } else if m_lev == 0 || rec.level < m_lev {
                m_lev = rec.level;
                m[2] = Some(id);
            } else {
                m[3].get_or_insert(id);
            }
        }
        m.into_iter().flatten().next()
    }
}
