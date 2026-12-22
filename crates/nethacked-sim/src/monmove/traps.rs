//! The traps a monster knows, learns of and need not fear (W1; C mondata.c
//! `mon_knows_traps`, `mon_learns_traps`, `mons_see_trap`, trap.c
//! `m_harmless_trap`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::*;
use nethacked_data::{MonsterSize, MonsterSpeciesId as M, Prop};
use nethacked_types::{BranchId, Coord, DamageType, TrapRecord, TrapType};

use crate::mkobj::msize;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

/// C `ALL_TRAPS` (trap.h:58): every type at once.
pub const ALL_TRAPS: i32 = -1;
/// C `NO_TRAP` (trap.h:59).
pub const NO_TRAP: i32 = 0;

/// C's `ttyp` (trap.h `enum trap_types`): the bit `ttyp - 1` of
/// `mtrapseen`.
// C: trap.h trap_types
pub const fn ttyp(trap: TrapType) -> i32 {
    trap.ttyp()
}

impl SimulationWorld {
    /// C `t_at(x, y)`, its `ttyp`.
    // C: trap.c t_at
    pub(crate) fn trap_at(&self, c: Coord) -> Option<TrapType> {
        self.level.traps.get(&c).map(|trap| trap.trap_type)
    }

    /// C `seetrap(trap)`: the trap at `at` is seen from now on (the map is
    /// drawn from the level: no `newsym`).
    // C: trap.c seetrap
    pub(crate) fn seetrap(&mut self, at: Coord) {
        if let Some(t) = self.level.traps.get_mut(&at) {
            t.tseen = true;
        }
    }

    /// C `mon_knows_traps(mon, ttyp)`: `mon` has seen traps of this type; with
    /// [`ALL_TRAPS`] any at all, with [`NO_TRAP`] none.
    // C: mondata.c mon_knows_traps
    pub fn mon_knows_traps(&self, mon: ActorId, ttyp: i32) -> bool {
        let mtrapseen = self.arena.actors[mon].mon.mtrapseen;
        match ttyp {
            ALL_TRAPS => mtrapseen != 0,
            NO_TRAP => mtrapseen == 0,
            _ => mtrapseen & (1 << (ttyp - 1)) != 0,
        }
    }

    /// C `mon_learns_traps(mon, ttyp)`: `mon` knows traps of this type from
    /// now on.
    // C: mondata.c mon_learns_traps
    pub fn mon_learns_traps(&mut self, mon: ActorId, trap: TrapType) {
        self.mon_learns_ttyp(mon, ttyp(trap));
    }

    /// C `mon_learns_traps(mon, ttyp)` with C's number: for [`ALL_TRAPS`],
    /// [`NO_TRAP`] (it forgets them all), and the types that the engine's
    /// `TrapType` does not have.
    // C: mondata.c mon_learns_traps
    pub fn mon_learns_ttyp(&mut self, mon: ActorId, ttyp: i32) {
        if let Some(m) = self.arena.actors.get_mut(mon) {
            match ttyp {
                ALL_TRAPS => m.mon.mtrapseen = !0,
                NO_TRAP => m.mon.mtrapseen = 0,
                _ => m.mon.mtrapseen |= 1 << (ttyp - 1),
            }
        }
    }

    /// C `mons_see_trap(trap)`: the monsters near enough that see the trap at
    /// `c` go off remember its type; farther in the light than in the dark.
    // C: mondata.c mons_see_trap
    pub fn mons_see_trap(&mut self, c: Coord, trap: TrapType) {
        let maxdist = if self.level.lit_at(c) { 7 * 7 } else { 2 };
        for mon in self.fmon() {
            let m = &self.arena.actors[mon];
            let witness = m.mon.mcansee
                && self
                    .mdat(mon)
                    .is_some_and(|d| !is_animal(d) && !mindless(d) && haseyes(d));
            if witness && dist2(m.coord, c) <= maxdist && self.m_cansee(mon, c) {
                self.mon_learns_traps(mon, trap);
            }
        }
    }

    /// C `Sokoban`, the level's `sokoban_rules` (rm.h:538): a level of the
    /// Sokoban branch that is not solved. C clears the flag when
    /// `maybe_finish_sokoban` finds no pit or hole but the hero's own; every
    /// level of the branch has pits, so the engine looks for them instead.
    // C: rm.h Sokoban; trap.c maybe_finish_sokoban
    pub(crate) fn sokoban_rules(&self) -> bool {
        let unsolved =
            |t: &TrapRecord| !t.madeby_u && matches!(t.trap_type, TrapType::Pit | TrapType::Hole);
        self.current_branch == BranchId::Sokoban && self.level.traps.values().any(unsolved)
    }

    /// C `m_harmless_trap(mon, trap)`: a trap of this type does nothing to
    /// `mon`.
    // C: trap.c m_harmless_trap
    pub fn m_harmless_trap(&self, mon: ActorId, trap: TrapType) -> bool {
        let Some(mdat) = self.mdat(mon) else {
            return false;
        };
        let sokoban = self.sokoban_rules();
        // check_in_air
        if !sokoban && trap.floor_trigger() && (is_floater(mdat) || is_flyer(mdat)) {
            return true;
        }
        match trap {
            TrapType::BearTrap => {
                msize(mdat.size) <= msize(MonsterSize::Small)
                    || amorphous(mdat)
                    || is_whirly(mdat)
                    || unsolid(mdat)
            }
            TrapType::SleepingGas => {
                self.resists_elem(mon, Prop::SleepRes) || self.defended(mon, DamageType::Sleep)
            }
            TrapType::Rust => mdat.id != Some(M::IRON_GOLEM),
            TrapType::Fire => {
                self.resists_elem(mon, Prop::FireRes) || self.defended(mon, DamageType::Fire)
            }
            TrapType::Pit | TrapType::SpikedPit | TrapType::Hole | TrapType::TrapDoor => {
                is_clinger(mdat) && !sokoban
            }
            TrapType::Statue | TrapType::Magic | TrapType::VibratingSquare => true,
            TrapType::Web => amorphous(mdat) || webmaker(mdat) || is_whirly(mdat) || unsolid(mdat),
            TrapType::AntiMagic => {
                self.resists_magm(mon) || self.defended(mon, DamageType::MagicMissile)
            }
            TrapType::Arrow
            | TrapType::Dart
            | TrapType::RockFall
            | TrapType::SqueakyBoard
            | TrapType::Landmine
            | TrapType::RollingBoulder
            | TrapType::MagicPortal
            | TrapType::Teleport
            | TrapType::LevelTeleport
            | TrapType::Polymorph => false,
        }
    }
}
