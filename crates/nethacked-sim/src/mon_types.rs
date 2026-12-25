//! The types the monster cards of M5a pass between lanes (C hack.h, monattk.h,
//! mfndpos.h, trap.h, mextra.h). X1 defines them once; no lane changes them.

use nethacked_arena::{ActorId, ActorRecord, ItemId, MCoord};
use nethacked_types::{BranchId, Coord};
use serde::{Deserialize, Serialize};

/// C `mmflags_nht`: the `MM_*` bits of `makemon` and the `GP_*` bits that
/// `goodpos` shares (hack.h:1148-1175).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct MmFlags(pub u32);

#[allow(missing_docs)]
impl MmFlags {
    /// C `NO_MM_FLAGS` (hack.h:1148).
    pub const NONE: Self = Self(0);
    /// C `NO_MINVENT` (hack.h:1149): suppress the pack.
    pub const NO_MINVENT: Self = Self(0x0000_0001);
    /// C `MM_NOWAIT` (hack.h:1150).
    pub const NOWAIT: Self = Self(0x0000_0002);
    /// C `MM_NOCOUNTBIRTH` (hack.h:1151).
    pub const NOCOUNTBIRTH: Self = Self(0x0000_0004);
    /// C `MM_IGNOREWATER` (hack.h:1152).
    pub const IGNOREWATER: Self = Self(0x0000_0008);
    /// C `MM_ADJACENTOK` (hack.h:1153).
    pub const ADJACENTOK: Self = Self(0x0000_0010);
    /// C `MM_ANGRY` (hack.h:1154).
    pub const ANGRY: Self = Self(0x0000_0020);
    /// C `MM_NONAME` (hack.h:1155).
    pub const NONAME: Self = Self(0x0000_0040);
    /// C `MM_EGD` (hack.h:1156).
    pub const EGD: Self = Self(0x0000_0080);
    /// C `MM_EPRI` (hack.h:1157).
    pub const EPRI: Self = Self(0x0000_0100);
    /// C `MM_ESHK` (hack.h:1158).
    pub const ESHK: Self = Self(0x0000_0200);
    /// C `MM_EMIN` (hack.h:1159).
    pub const EMIN: Self = Self(0x0000_0400);
    /// C `MM_EDOG` (hack.h:1160).
    pub const EDOG: Self = Self(0x0000_0800);
    /// C `MM_ASLEEP` (hack.h:1161).
    pub const ASLEEP: Self = Self(0x0000_1000);
    /// C `MM_NOGRP` (hack.h:1162).
    pub const NOGRP: Self = Self(0x0000_2000);
    /// C `MM_NOTAIL` (hack.h:1163).
    pub const NOTAIL: Self = Self(0x0000_4000);
    /// C `MM_MALE` (hack.h:1164).
    pub const MALE: Self = Self(0x0000_8000);
    /// C `MM_FEMALE` (hack.h:1165).
    pub const FEMALE: Self = Self(0x0001_0000);
    /// C `MM_NOMSG` (hack.h:1166).
    pub const NOMSG: Self = Self(0x0002_0000);
    /// C `MM_NOEXCLAM` (hack.h:1167).
    pub const NOEXCLAM: Self = Self(0x0004_0000);
    /// C `MM_IGNORELAVA` (hack.h:1169).
    pub const IGNORELAVA: Self = Self(0x0008_0000);
    /// C `MM_MINVIS` (hack.h:1170).
    pub const MINVIS: Self = Self(0x0010_0000);
    /// C `GP_ALLOW_XY` (hack.h:1172).
    pub const GP_ALLOW_XY: Self = Self(0x0020_0000);
    /// C `GP_ALLOW_U` (hack.h:1174).
    pub const GP_ALLOW_U: Self = Self(0x0040_0000);
    /// C `GP_CHECKSCARY` (hack.h:1175).
    pub const GP_CHECKSCARY: Self = Self(0x0080_0000);
    /// C `GP_AVOID_MONPOS` (hack.h:1176).
    pub const GP_AVOID_MONPOS: Self = Self(0x0100_0000);

    /// Whether every bit of `other` is set.
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for MmFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// C `MMOVE_*` (hack.h:1322-1326): what `m_move`, `postmov` and `dog_move` return.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MMove {
    /// `MMOVE_NOTHING`.
    #[default]
    Nothing,
    /// `MMOVE_MOVED`: the monster moved.
    Moved,
    /// `MMOVE_DIED`: the monster died.
    Died,
    /// `MMOVE_DONE`: the monster used up all its actions.
    Done,
    /// `MMOVE_NOMOVES`: the monster has no valid place to move to.
    NoMoves,
}

/// The lists a monster goes to when it leaves the level (C `relmon`'s
/// `monst_list`): `&gm.migrating_mons` or `&gm.mydogs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonList {
    /// C `gm.migrating_mons`.
    Migrating,
    /// C `gm.mydogs`: the pets that go with the hero.
    MyDogs,
}

/// C's result of `mattackm` and `mdisplacem`: the `M_ATTK_*` bits
/// (monattk.h:108-112).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MAttk(pub u32);

#[allow(missing_docs)]
impl MAttk {
    /// C `M_ATTK_MISS` (monattk.h:108).
    pub const MISS: Self = Self(0x0);
    /// C `M_ATTK_HIT` (monattk.h:109): the aggressor hit the defender.
    pub const HIT: Self = Self(0x1);
    /// C `M_ATTK_DEF_DIED` (monattk.h:110).
    pub const DEF_DIED: Self = Self(0x2);
    /// C `M_ATTK_AGR_DIED` (monattk.h:111).
    pub const AGR_DIED: Self = Self(0x4);
    /// C `M_ATTK_AGR_DONE` (monattk.h:112).
    pub const AGR_DONE: Self = Self(0x8);

    /// Whether every bit of `other` is set.
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for MAttk {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// C `enum trap_result` (trap.h:97): what `mintrap` returns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MTrap {
    /// `Trap_Effect_Finished`, `Trap_Is_Gone`: not caught.
    #[default]
    NotCaught,
    /// `Trap_Caught_Mon`.
    Caught,
    /// `Trap_Killed_Mon`.
    Killed,
    /// `Trap_Moved_Mon`: a new location, or a new level.
    Moved,
}

/// C `enum dogfood_types` (mextra.h:162): the lower, the better liked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum DogFood {
    /// `DOGFOOD`.
    Dogfood,
    /// `CADAVER`.
    Cadaver,
    /// `ACCFOOD`.
    Accfood,
    /// `MANFOOD`.
    #[default]
    Manfood,
    /// `APPORT`.
    Apport,
    /// `POISON`.
    Poison,
    /// `UNDEF`.
    Undef,
    /// `TABU`.
    Tabu,
}

/// What `postmov` is told of the monster's tools (C `can_tunnel`,
/// `can_unlock`, `can_open` of `m_move`), as they are at the call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DoorTools {
    pub tunnel: bool,
    pub unlock: bool,
    pub open: bool,
}

/// C's three values of `propellor` (weapon.c:652) that `select_rwep` sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launcher {
    /// An object: the launcher to use.
    Item(ItemId),
    /// `&hands_obj`: no launcher is needed.
    NoneNeeded,
    /// `0`: one was needed and the monster has none.
    Missing,
}

/// One square of C's `mfndposdata` (mfndpos.h:33): where, and its `info` bits
/// (`ALLOW_*`, `NOTONL`, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonSquare {
    pub at: Coord,
    pub info: u32,
}

/// C `migrating_mons`: a monster on its way to another level, with its pack.
/// C keeps where it goes in fields of the monster that mean something else
/// on the map (dog.c:917); here they have their C names and engine types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigratingMon {
    pub actor: ActorRecord,
    /// C `minvent`: what it carries itself. The objects stay in the arena, at
    /// `ItemLocation::Migrating`, so that their timers go on (timeout.c
    /// mon_is_local) and what lies in them stays there. One that is used up
    /// on the way, a burnt candle, is no more in it.
    pub pack: Vec<ItemId>,
    /// C `mux`: the dungeon of the level it goes to.
    pub mux: BranchId,
    /// C `muy`: the level it goes to, in that dungeon.
    pub muy: usize,
    /// C `mtrack[2]`: the dungeon and the level it left.
    pub mtrack2: (BranchId, usize),
    /// C `mtrack[1]`: its square there, or the one it is sent to.
    pub mtrack1: MCoord,
    /// C `mtrack[0]`: `x` the `MIGR_*` code of where it arrives, `y` its
    /// flags (1: it goes up; 2: it left the Wizard's Tower).
    pub mtrack0: MCoord,
    /// The actor that still answers for it, off the map, to a caller that left it
    /// in the middle of something (C's struct stays valid), until
    /// `SimulationWorld::migrants_leave`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stays: Option<ActorId>,
}
