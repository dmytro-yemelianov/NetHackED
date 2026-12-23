//! State C keeps from one command to the next: the objects between levels,
//! the pending change of level, the occupations of digging and locks.

use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use nethacked_arena::ItemId;

/// C `MIGR_*` (dungeon.h): where a travelling object or monster arrives, and
/// how (`migrateflags`).
pub mod migr {
    pub const RANDOM: u32 = 0;
    pub const APPROX_XY: u32 = 1;
    pub const EXACT_XY: u32 = 2;
    pub const STAIRS_UP: u32 = 3;
    pub const STAIRS_DOWN: u32 = 4;
    pub const LADDER_UP: u32 = 5;
    pub const LADDER_DOWN: u32 = 6;
    pub const SSTAIRS: u32 = 7;
    pub const PORTAL: u32 = 8;
    pub const WITH_HERO: u32 = 9;
    pub const NOBREAK: u32 = 1024;
    pub const NOSCATTER: u32 = 2048;
    pub const TO_SPECIES: u32 = 4096;
    pub const LEFTOVERS: u32 = 8192;
}

/// C `UTOTYPE_*` (you.h).
pub mod utotype {
    pub const ATSTAIRS: u32 = 0x01;
    pub const FALLING: u32 = 0x02;
    pub const PORTAL: u32 = 0x04;
    pub const RMPORTAL: u32 = 0x10;
    pub const DEFERRED: u32 = 0x20;
}

/// One object of C `gm.migrating_objs`, the newest first. Its item is at
/// `ItemLocation::Migrating`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigratingObj {
    pub item: ItemId,
    /// The destination `d_level`, as `(dnum, dlevel)`.
    pub dst: (i16, i16),
    /// C `omigr_from_dnum`, `omigr_from_dlevel`: the level it left.
    pub from: (i16, i16),
    /// `migrflags`: a `migr` place with its bits.
    pub flags: u32,
    /// The square, for an exact or approximate place.
    pub place: Option<Coord>,
    /// `migr_species`: the kind of monster that gets it (`migr::TO_SPECIES`).
    pub species: Option<i32>,
}

/// C `gl.launchplace`: the object in flight and its square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchPlace {
    pub item: ItemId,
    pub at: Coord,
}

/// C `u.utotype`, `u.utolev` and the messages of the deferred change of level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goto {
    pub utotype: u32,
    pub utolev: (i16, i16),
    /// `gd.dfr_pre_msg`, `gd.dfr_post_msg`.
    pub pre_msg: Option<String>,
    pub post_msg: Option<String>,
}

/// C `struct dig_info` (context.h), `context.digging`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DigInfo {
    pub effort: i32,
    pub level: (i16, i16),
    pub pos: Option<Coord>,
    pub lastdigtime: i64,
    pub down: bool,
    pub chew: bool,
    pub warned: bool,
    pub quiet: bool,
}

/// C `struct xlock_s` (hack.h), `gx.xlock`. A save holds it only with a
/// question or an occupation that works on it (`forget_lock_in_save`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Xlock {
    /// The square of `door`.
    pub door: Option<Coord>,
    pub container: Option<ItemId>,
    pub picktyp: i32,
    pub chance: i32,
    pub usedtime: i32,
    pub magic_key: bool,
}

/// The world's share of this state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarryOver {
    #[serde(default)]
    pub migrating_objs: Vec<MigratingObj>,
    #[serde(default)]
    pub launchplace: Option<LaunchPlace>,
    #[serde(default)]
    pub goto: Goto,
    #[serde(default)]
    pub digging: DigInfo,
    #[serde(default)]
    pub xlock: Xlock,
    /// C `svc.context.jingle`: the last improvised tune.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub jingle: String,
}

impl CarryOver {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
