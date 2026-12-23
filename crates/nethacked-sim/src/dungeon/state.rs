//! C's `svd.dungeons`, `svb.branches`, `svs.sp_levchn`, `svd.dungeon_topology` and `svt.tune`
//! (dungeon.h, hack.h). Empty until `init_dungeons` makes it.

use nethacked_arena::DLevel;
use serde::{Deserialize, Serialize};

use super::MapSeen;

/// C `d_flags` (dungeon.h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DFlags {
    pub town: bool,
    pub hellish: bool,
    pub maze_like: bool,
    pub rogue_like: bool,
    /// `align`: an `AM_*` mask (align.h).
    pub align: u8,
    pub unconnected: bool,
}

/// C `struct dungeon` (dungeon.h); an entry of `svd.dungeons`, its index the `dnum`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DungeonDef {
    pub dname: String,
    /// The name of the prototype file, empty for none.
    pub proto: String,
    /// The name of the "fill" level's file.
    pub fill_lvl: String,
    /// The file of the themed rooms, empty for none.
    pub themerms: String,
    /// The character that names the dungeon in bones files, 0 for none.
    pub boneid: u8,
    pub flags: DFlags,
    pub entry_lev: i16,
    pub num_dunlevs: i16,
    /// How deep the hero has been here, 0 for never.
    pub dunlev_ureached: i16,
    /// The base of the `ledger_no`s of the dungeon.
    pub ledger_start: i32,
    /// The base of the depths of the dungeon.
    pub depth_start: i32,
    /// The global `align` of this dungeon's themes, in the order `nhlib.lua` shuffled it when the
    /// themes were first loaded (design, call 4); `None` before. C keeps the Lua state.
    pub themes_align: Option<[String; 3]>,
}

/// C's `BR_*` (dungeon.h): what joins the two ends of a branch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BranchType {
    /// Two staircases.
    #[default]
    Stair = 0,
    /// No stair from `end1`; one from `end2`.
    NoEnd1 = 1,
    /// No stair from `end2`; one from `end1`.
    NoEnd2 = 2,
    /// Magic portals.
    Portal = 3,
}

/// C `struct branch` (dungeon.h).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Branch {
    pub id: i32,
    /// C `type`.
    pub typ: BranchType,
    /// The "primary" end.
    pub end1: DLevel,
    pub end2: DLevel,
    /// Whether `end1` goes up.
    pub end1_up: bool,
}

/// C `s_level` (dungeon.h): a special level, an entry of `svs.sp_levchn`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SLevel {
    pub dlevel: DLevel,
    /// The name of the prototype file.
    pub proto: String,
    pub boneid: u8,
    /// The number of randomly available similar levels.
    pub rndlevs: u8,
    pub flags: DFlags,
}

/// C `struct dgn_topology` (hack.h), its names without the `d_`. A level whose `dnum` and
/// `dlevel` are both 0 is not assigned (C `Lassigned`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DgnTopology {
    pub oracle_level: DLevel,
    pub bigroom_level: DLevel,
    pub rogue_level: DLevel,
    pub medusa_level: DLevel,
    pub stronghold_level: DLevel,
    pub valley_level: DLevel,
    pub wiz1_level: DLevel,
    pub wiz2_level: DLevel,
    pub wiz3_level: DLevel,
    pub juiblex_level: DLevel,
    pub orcus_level: DLevel,
    pub baalzebub_level: DLevel,
    pub asmodeus_level: DLevel,
    pub portal_level: DLevel,
    pub sanctum_level: DLevel,
    pub earth_level: DLevel,
    pub water_level: DLevel,
    pub fire_level: DLevel,
    pub air_level: DLevel,
    pub astral_level: DLevel,
    pub tower_dnum: i16,
    pub sokoban_dnum: i16,
    pub mines_dnum: i16,
    pub quest_dnum: i16,
    pub tutorial_dnum: i16,
    pub qstart_level: DLevel,
    pub qlocate_level: DLevel,
    pub nemesis_level: DLevel,
    pub knox_level: DLevel,
    pub mineend_level: DLevel,
    pub sokoend_level: DLevel,
}

/// The dungeon of one game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dungeon {
    /// `svd.dungeons`; `svn.n_dgns` is its length.
    pub dungeons: Vec<DungeonDef>,
    /// `svb.branches`, in the order of C's chain.
    pub branches: Vec<Branch>,
    /// `svs.sp_levchn`, in the order of C's chain.
    pub sp_levchn: Vec<SLevel>,
    pub topology: DgnTopology,
    /// `svt.tune`: the castle's five notes.
    pub tune: String,
    /// `svm.mapseenchn`, in the order of C's chain.
    pub mapseen: Vec<MapSeen>,
}

impl Dungeon {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Whether `init_dungeons` has made the dungeon; until then the engine's constants answer.
    pub fn is_made(&self) -> bool {
        !self.dungeons.is_empty()
    }
}
