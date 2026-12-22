//! Pits that join their neighbours, and the hero at the edge of a pit or a
//! hole (C trap.c), card H0.

use nethacked_types::{Coord, TrapType, TrapVl};

use crate::monmove::isok;
use crate::mtravel::is_pit;
use crate::world::SimulationWorld;

/// C `xdir`, `ydir` (decl.c:77) of the eight ways, from the west clockwise.
pub(crate) const DIRS: [(i32, i32); 8] = [
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
];

/// C `xytodir(dx, dy)`: the way's number, `None` for `DIR_ERR`.
// C: cmd.c xytodir
pub(crate) fn xytodir(dx: i32, dy: i32) -> Option<usize> {
    DIRS.iter().position(|d| *d == (dx, dy))
}

/// C `DIR_180(dir)`: the way back.
pub(crate) const fn dir_180(dir: usize) -> usize {
    (dir + 4) % 8
}

/// C `is_hole(ttyp)` (trap.h:114).
// C: trap.h is_hole
pub(crate) const fn is_hole(typ: TrapType) -> bool {
    matches!(typ, TrapType::Hole | TrapType::TrapDoor)
}

impl SimulationWorld {
    /// C `trap->conjoined` of a pit at `at`; `None` where no pit is.
    fn pit_joins(&self, at: Coord) -> Option<u8> {
        let trap = self.level.traps.get(&at).filter(|t| is_pit(t.trap_type))?;
        match trap.vl {
            TrapVl::Conjoined(sides) => Some(sides),
            _ => Some(0),
        }
    }

    /// C `conjoined_pits(trap2, trap1, u_entering_trap2)`: the pits at the
    /// two squares are joined.
    // C: trap.c conjoined_pits
    #[allow(dead_code)] // dotrap's (T1) and domove_core's (T2)
    pub(crate) fn conjoined_pits(
        &self,
        trap2: Coord,
        trap1: Coord,
        u_entering_trap2: bool,
    ) -> bool {
        let (Some(joins2), Some(joins1)) = (self.pit_joins(trap2), self.pit_joins(trap1)) else {
            return false;
        };
        if u_entering_trap2 && !self.plight.in_pit() {
            return false;
        }
        let dx = (trap2.x as i32 - trap1.x as i32).signum();
        let dy = (trap2.y as i32 - trap1.y as i32).signum();
        xytodir(dx, dy).is_some_and(|diridx| {
            joins1 & (1 << diridx) != 0 && joins2 & (1 << dir_180(diridx)) != 0
        })
    }

    /// C `clear_conjoined_pits(trap)`: the pit at `at` joins no other, nor
    /// they it.
    // C: trap.c clear_conjoined_pits
    pub(super) fn clear_conjoined_pits(&mut self, at: Coord) {
        let joins = self.pit_joins(at).unwrap_or(0);
        if joins == 0 {
            return;
        }
        for (diridx, (dx, dy)) in DIRS.into_iter().enumerate() {
            if joins & (1 << diridx) == 0 {
                continue;
            }
            let Some(next) = isok(at.x as i32 + dx, at.y as i32 + dy) else {
                continue;
            };
            if let Some(theirs) = self.pit_joins(next) {
                let left = theirs & !(1 << dir_180(diridx));
                self.set_pit_joins(next, left);
            }
        }
        self.set_pit_joins(at, 0);
    }

    /// C `trap->conjoined |= 1 << dir`.
    pub(crate) fn join_pit(&mut self, at: Coord, dir: usize) {
        let sides = self.pit_joins(at).unwrap_or(0);
        self.set_pit_joins(at, sides | 1 << dir);
    }

    fn set_pit_joins(&mut self, at: Coord, sides: u8) {
        if let Some(trap) = self.level.traps.get_mut(&at) {
            trap.vl = TrapVl::Conjoined(sides);
        }
    }

    /// C `adj_nonconjoined_pit(adjtrap)`: the hero climbed out of a pit into
    /// the pit at `adjtrap` beside it, the way (`dx`, `dy`).
    // C: trap.c adj_nonconjoined_pit
    #[allow(dead_code)] // trapeffect_pit's (T2)
    pub(crate) fn adj_nonconjoined_pit(&self, adjtrap: Coord, (dx, dy): (i32, i32)) -> bool {
        self.plight.in_pit()
            && self.pit_joins(self.plight.u0()).is_some()
            && self.pit_joins(adjtrap).is_some()
            && xytodir(dx, dy).is_some()
    }

    /// C `uteetering_at_seen_pit(trap)`: the hero escaped the pit on her
    /// square and stands on the precipice.
    // C: trap.c uteetering_at_seen_pit
    pub(crate) fn uteetering_at_seen_pit(&self, at: Coord) -> bool {
        let trap = self.level.traps.get(&at);
        trap.is_some_and(|t| is_pit(t.trap_type) && t.tseen)
            && at == self.hero_coord()
            && !self.plight.in_pit()
    }

    /// C `uescaped_shaft(trap)`: the hero did not fall through the hole on
    /// her square, or did not release the trap door.
    // C: trap.c uescaped_shaft
    pub(crate) fn uescaped_shaft(&self, at: Coord) -> bool {
        let trap = self.level.traps.get(&at);
        trap.is_some_and(|t| is_hole(t.trap_type) && t.tseen) && at == self.hero_coord()
    }
}
