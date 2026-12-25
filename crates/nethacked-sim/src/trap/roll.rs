//! Where a rolling boulder trap keeps its boulder, and Sokoban's rules
//! (trap.c), card T3.

use nethacked_data::ItemKindId as K;
use nethacked_types::{Coord, TrapRecord, TrapType, TrapVl};

use super::pits::{is_hole, DIRS};
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::monmove::lined::Boulders;
use crate::mtravel::is_pit;
use crate::throw::closed_door;
use crate::world::SimulationWorld;

/// C `is_xport(ttyp)` (trap.h:124).
// C: trap.h is_xport
fn is_xport(typ: TrapType) -> bool {
    use TrapType::{LevelTeleport, MagicPortal, Teleport};
    matches!(typ, Teleport | LevelTeleport | MagicPortal)
}

/// The square `distance` steps of `way` from `from`.
fn far(from: Coord, distance: i32, way: (i32, i32)) -> Option<Coord> {
    let (dx, dy) = way;
    isok(from.x as i32 + distance * dx, from.y as i32 + distance * dy)
}

impl SimulationWorld {
    /// C `isclearpath(cc, distance, dx, dy)`: the end of a way that an
    /// object can roll along, `None` if something is in it.
    // C: trap.c isclearpath
    fn isclearpath(&self, from: Coord, distance: i32, way: (i32, i32)) -> Option<Coord> {
        let mut at = from;
        for _ in 0..distance {
            at = far(at, 1, way)?;
            let tile = self.level.get_tile(at);
            if !tile.zap_pos() || closed_door(tile) {
                return None;
            }
            let falls = |t| is_pit(t) || is_hole(t) || is_xport(t);
            if self.trap_at(at).is_some_and(falls) {
                return None;
            }
        }
        Some(at)
    }

    /// C `find_random_launch_coord(ttmp, cc)`: a square from which a boulder
    /// could roll over the trap at `trap`: the one at `launchplace` from it
    /// (C's global, which a special level sets), if they are in line.
    // C: trap.c find_random_launch_coord
    fn find_random_launch_coord(&mut self, trap: Coord, launchplace: (i32, i32)) -> Option<Coord> {
        if self.sokoban_rules() {
            return None;
        }
        let rolling = self.trap_at(trap)? == TrapType::RollingBoulder;
        if let Some(bcc) = far(trap, 1, launchplace) {
            if self.linedup(trap, bcc, Boulders::Ignore) {
                return Some(bcc);
            }
        }
        let mindist = if rolling { 2 } else { 4 };
        let mut distance = self.rn1(5, 4); // 4..8 away
        let mut dir = self.rn2(8) as usize; // randomly pick a direction to try first
        let mut trycount = 0;
        while distance >= mindist {
            let way = DIRS[dir];
            // prevent boulder from being placed on water
            let wet = rolling
                && far(trap, distance, way).is_some_and(|start| self.is_pool_or_lava(start));
            let start = match wet {
                true => None,
                false => self.isclearpath(trap, distance, way),
            };
            let back = (-way.0, -way.1);
            let otherway = !rolling || self.isclearpath(trap, distance, back).is_some();
            if let Some(start) = start.filter(|_| otherway) {
                return Some(start);
            }
            dir = (dir + 1) % DIRS.len();
            trycount += 1;
            if trycount % 8 == 0 {
                distance -= 1;
            }
        }
        None
    }

    /// C `mkroll_launch(ttmp, x, y, otyp, ocount)`: the trap at `at` (C's
    /// `x, y` are its own) gets what it launches, and the place to launch it
    /// from, by `launchplace` if that will do.
    // C: trap.c mkroll_launch
    pub(crate) fn mkroll_launch(
        &mut self,
        at: Coord,
        launchplace: (i32, i32),
        otyp: i32,
        ocount: i64,
    ) -> i32 {
        // without any ammo the launch point is the trap's location
        let cc = self.find_random_launch_coord(at, launchplace);
        if let Some(cc) = cc {
            let otmp = self.mksobj(K(otyp as u16), true, false);
            self.arena.items[otmp].quantity = ocount as u32;
            self.container_weight(otmp);
            self.place_object(otmp, cc);
            self.stackobj(otmp, &mut Vec::new());
            self.recalc_block_point(cc);
        }
        let cc = cc.unwrap_or(at);
        // the way back was clear as far
        let launch2 = Coord::new(2 * at.x - cc.x, 2 * at.y - cc.y).unwrap_or(at);
        if let Some(t) = self.level.traps.get_mut(&at) {
            t.launch = Some(cc);
            t.vl = match t.trap_type {
                TrapType::RollingBoulder => TrapVl::Launch2(launch2),
                _ => TrapVl::LaunchOtyp(otyp as i16),
            };
        }
        1
    }

    /// C `sokoban_guilt()`: she broke the rules of Sokoban.
    // not modelled: u.uconduct.sokocheat (M8)
    // C: trap.c sokoban_guilt
    #[allow(clippy::ptr_arg)] // C has a line to come here
    pub(crate) fn sokoban_guilt(&mut self, _events: &mut Vec<GameEvent>) {
        if self.sokoban_rules() {
            self.change_luck(-1);
        }
    }

    /// C `maybe_finish_sokoban()`: with its last pit or hole gone the level
    /// is solved, and its rules hold no longer. The hero's own do not count.
    // not modelled: livelog_printf of the solved level (M8)
    // C: trap.c maybe_finish_sokoban
    #[allow(clippy::ptr_arg)] // C has a line to come here
    pub(crate) fn maybe_finish_sokoban(&mut self, _events: &mut Vec<GameEvent>) {
        let left =
            |t: &TrapRecord| !t.madeby_u && matches!(t.trap_type, TrapType::Pit | TrapType::Hole);
        if self.sokoban_rules() && !self.in_mklev && !self.level.traps.values().any(left) {
            self.level.flags.sokoban_rules = false;
        }
    }
}
