//! The hero's track (W1; C track.c) and a monster's own (monmove.c
//! `mon_track_add`, `mon_track_clear`).

use nethacked_arena::{ActorId, MCoord};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::UTSZ;
use nethacked_types::{BranchId, Coord};

use crate::mtravel::is_migrating;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `initrack()`: the level has no track of the hero.
    // C: track.c initrack
    pub fn initrack(&mut self) {
        self.level.utrack.clear();
    }

    /// C `settrack()`: the hero's square goes into the level's `utrack`, the
    /// oldest of the last 100 makes room. A ring of stealth leaves no track.
    /// Called once per turn after the hero's movement is allotted
    /// (allmain.c:242).
    // C: track.c settrack
    pub fn settrack(&mut self) {
        let stealthy = [self.worn.uleft, self.worn.uright]
            .iter()
            .any(|ring| self.otyp(*ring) == Some(K::RIN_STEALTH));
        if stealthy {
            return;
        }
        let here = self.hero_coord();
        let track = &mut self.level.utrack;
        if track.pnt == UTSZ {
            track.pnt = 0;
        }
        match track.ring.get_mut(track.pnt) {
            Some(old) => *old = here,
            None => track.ring.push(here),
        }
        track.pnt += 1;
    }

    /// C `gettrack(x, y)`: the newest square of the hero's track next to `c`;
    /// none when the track comes to `c` itself first.
    // C: track.c gettrack
    pub fn gettrack(&self, c: Coord) -> Option<Coord> {
        let track = &self.level.utrack;
        let (new, old) = track.ring.split_at(track.pnt.min(track.ring.len()));
        // from the newest back: before utpnt, then from the end of the ring
        let mut back = new.iter().rev().chain(old.iter().rev());
        let near = back.find(|tc| c.chebyshev_distance(**tc) <= 1)?;
        (*near != c).then_some(*near)
    }

    /// C `hastrack(x, y)`: the hero's track has `c`.
    // C: track.c hastrack
    pub fn hastrack(&self, c: Coord) -> bool {
        self.level.utrack.ring.contains(&c)
    }

    /// C `mon_track_add(mon, x, y)`: `c` is the newest of the four squares the
    /// monster remembers.
    // C: monmove.c mon_track_add
    pub fn mon_track_add(&mut self, mon: ActorId, c: Coord) {
        if let Some(m) = self.arena.actors.get_mut(mon) {
            m.mon.mtrack.rotate_right(1);
            m.mon.mtrack[0] = MCoord {
                x: c.x as i16,
                y: c.y as i16,
            };
        }
    }

    /// C `mon_track_clear(mon)`: the monster forgets its own track.
    // C: monmove.c mon_track_clear
    pub fn mon_track_clear(&mut self, mon: ActorId) {
        if let Some(m) = self.arena.actors.get_mut(mon) {
            m.mon.mtrack = [MCoord::default(); 4];
            if !is_migrating(m) {
                return;
            }
            // C keeps where it arrives and whence it came in the same array
            let m_id = m.mon.m_id;
            let mut away = self.migrating.iter_mut();
            if let Some(mig) = away.find(|mig| mig.actor.mon.m_id == m_id) {
                (mig.mtrack0, mig.mtrack1) = (MCoord::default(), MCoord::default());
                mig.mtrack2 = (BranchId::DungeonsOfDoom, 0);
            }
        }
    }
}
