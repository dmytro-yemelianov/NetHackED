//! Other levels and other places, waking and hiding (C teleport.c, dog.c, mon.c).
//! X1 wrote the seams; lane `travel` (V1, V2) fills the files.

mod anger;
mod arrive;
mod elapsed;
mod hide;
pub(crate) mod levels;
mod limbo;
mod notice;
mod teleport;
mod wake;

pub(crate) use crate::makemon::STRAT_WAITMASK;
pub(crate) use hide::is_pit;
pub(crate) use limbo::is_migrating;

/// C `RLOC_MSG` (hack.h:1393): tell of the monster that vanishes or appears.
pub const RLOC_MSG: u32 = 0x02;
/// C `RLOC_NOMSG` (hack.h:1394): no line, not even for `STRAT_APPEARMSG`.
pub const RLOC_NOMSG: u32 = 0x04;

/// C `STRAT_ARRIVE` (monst.h:176): it has just come to this level.
pub const STRAT_ARRIVE: u32 = 0x4000_0000;

/// C `MON_OFFMAP` (monst.h:59): it was taken off the map for a while.
pub const MON_OFFMAP: i64 = 0x01;
/// C `MON_MIGRATING` (monst.h:61): it is on `migrating_mons`.
pub const MON_MIGRATING: i64 = 0x04;
/// C `MON_LIMBO` (monst.h:62): it waits to come back to its own level.
pub const MON_LIMBO: i64 = 0x08;
/// C `MON_BUBBLEMOVE` (monst.h:63): a bubble of the Plane of Water holds it as it moves.
pub const MON_BUBBLEMOVE: i64 = 0x10;
/// C `MON_ENDGAME_MIGR` (monst.h:65): it had no room on a plane and waits on the next one.
pub const MON_ENDGAME_MIGR: i64 = 0x40;
/// C `MON_OBLITERATE` (monst.h:66): gone from a plane to make room for another.
pub const MON_OBLITERATE: i64 = 0x80;
/// C `MON_STILL_ARRIVING` (monst.h:67): `mon_arrive` has not placed it yet.
pub const MON_STILL_ARRIVING: i64 = 0x100;

/// C's `MIGR_*` codes of where a monster arrives (dungeon.h:150-159), kept
/// in `mtrack[0].x` of a migrating monster.
pub mod migr {
    /// C `MIGR_RANDOM`: anywhere.
    pub const RANDOM: i16 = 0;
    /// C `MIGR_APPROX_XY`: near its square.
    pub const APPROX_XY: i16 = 1;
    /// C `MIGR_EXACT_XY`: on its square.
    pub const EXACT_XY: i16 = 2;
    /// C `MIGR_STAIRS_UP`: at the stairs that lead up to where it came from.
    pub const STAIRS_UP: i16 = 3;
    /// C `MIGR_STAIRS_DOWN`.
    pub const STAIRS_DOWN: i16 = 4;
    /// C `MIGR_LADDER_UP`.
    pub const LADDER_UP: i16 = 5;
    /// C `MIGR_LADDER_DOWN`.
    pub const LADDER_DOWN: i16 = 6;
    /// C `MIGR_SSTAIRS`: at the stairs of a branch.
    pub const SSTAIRS: i16 = 7;
    /// C `MIGR_PORTAL`: at the magic portal.
    pub const PORTAL: i16 = 8;
    /// C `MIGR_WITH_HERO`: where the hero is.
    pub const WITH_HERO: i16 = 9;
}

/// C `enum arrival` (dog.c:14): who comes to the level, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    /// `Before_you`: one kept on `migrating_mons` that never left its level.
    BeforeYou,
    /// `With_you`: a pet or a follower.
    WithYou,
    /// `After_you`: a monster that migrated here.
    AfterYou,
    /// `Wiz_arrive`: the Wizard comes back to harass the hero.
    WizArrive,
}

impl Arrival {
    /// C's number of the arrival, as a trace writes it (`when=`).
    pub fn from_c(when: i64) -> Self {
        match when {
            0 => Self::BeforeYou,
            1 => Self::WithYou,
            -1 => Self::WizArrive,
            _ => Self::AfterYou,
        }
    }
}
