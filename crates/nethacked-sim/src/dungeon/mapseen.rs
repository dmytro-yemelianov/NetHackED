//! C's `mapseen` (dungeon.h): what the hero knows of a level. V1 fills it.

use nethacked_arena::DLevel;
use nethacked_dungeon::room::MAXNROFROOMS;
use serde::{Deserialize, Serialize};

/// C `struct mapseen_feat`: C's bit fields, each a whole number here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapSeenFeat {
    pub nfount: u8,
    pub nsink: u8,
    pub naltar: u8,
    pub nthrone: u8,
    pub ngrave: u8,
    pub ntree: u8,
    pub water: u8,
    pub lava: u8,
    pub ice: u8,
    pub nshop: u8,
    pub ntemple: u8,
    /// The altars' alignment, `MSA_NONE` if there are several that differ.
    pub msalign: u8,
    pub shoptype: u8,
}

/// C `struct mapseen_flags`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapSeenFlags {
    pub notreachable: bool,
    pub forgot: bool,
    pub knownbones: bool,
    pub oracle: bool,
    pub sokosolved: bool,
    pub bigroom: bool,
    pub castle: bool,
    pub castletune: bool,
    pub valley: bool,
    pub msanctum: bool,
    pub ludios: bool,
    pub roguelevel: bool,
    pub quest_summons: bool,
    pub questing: bool,
    pub vibrating_square: bool,
}

/// C `struct mapseen_rooms`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSeenRoom {
    pub seen: bool,
    /// A shop without a shopkeeper.
    pub untended: bool,
}

/// C `struct cemetery` (rm.h): a dead hero of a bones level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cemetery {
    pub who: String,
    pub how: String,
    pub when: String,
    pub frpx: i16,
    pub frpy: i16,
    pub bonesknown: bool,
}

/// C `mapseen` (dungeon.h): one level of the chain `svm.mapseenchn`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSeen {
    /// `br`: the branch she knows of by having taken it, its [`Branch::id`](super::Branch::id):
    /// C keeps a pointer, which `insert_branch` leaves good.
    pub br: Option<i32>,
    pub lev: DLevel,
    pub feat: MapSeenFeat,
    pub flags: MapSeenFlags,
    /// `custom`: the name `#annotate` gave.
    pub custom: Option<String>,
    /// `msrooms`, `(MAXNROFROOMS + 1) * 2` of them, as `svr.rooms`.
    pub msrooms: Vec<MapSeenRoom>,
    /// `final_resting_place`, the newest first.
    pub final_resting_place: Vec<Cemetery>,
}

impl MapSeen {
    /// A zeroed entry for level `lev`.
    pub fn new(lev: DLevel) -> Self {
        Self {
            br: None,
            lev,
            feat: MapSeenFeat::default(),
            flags: MapSeenFlags::default(),
            custom: None,
            msrooms: vec![MapSeenRoom::default(); (MAXNROFROOMS + 1) * 2],
            final_resting_place: Vec::new(),
        }
    }
}
