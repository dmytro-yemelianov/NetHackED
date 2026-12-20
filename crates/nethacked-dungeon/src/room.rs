//! Spatial room geometry and classification.

use nethacked_types::{ActorId, Alignment, Coord, COLNO, ROWNO};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x1: usize,
    pub y1: usize,
    pub x2: usize,
    pub y2: usize,
}

impl Rect {
    pub fn new(x: usize, y: usize, w: usize, h: usize) -> Self {
        Self {
            x1: x,
            y1: y,
            x2: (x + w).min(COLNO - 1),
            y2: (y + h).min(ROWNO - 1),
        }
    }

    pub fn center(&self) -> Coord {
        Coord::new_unchecked((self.x1 + self.x2) / 2, (self.y1 + self.y2) / 2)
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x1 <= other.x2 && self.x2 >= other.x1 && self.y1 <= other.y2 && self.y2 >= other.y1
    }

    /// Checks if a coordinate is strictly inside the room's interior (excluding surrounding walls).
    pub fn contains_inner(&self, c: Coord) -> bool {
        c.x > self.x1 && c.x < self.x2 && c.y > self.y1 && c.y < self.y2
    }
}

/// C's room types (mkroom.h:51-77), the values of `struct mkroom`'s `rtype`.
pub mod rtype {
    pub const OROOM: i8 = 0;
    pub const THEMEROOM: i8 = 1;
    pub const COURT: i8 = 2;
    pub const SWAMP: i8 = 3;
    pub const VAULT: i8 = 4;
    pub const BEEHIVE: i8 = 5;
    pub const MORGUE: i8 = 6;
    pub const BARRACKS: i8 = 7;
    pub const ZOO: i8 = 8;
    pub const DELPHI: i8 = 9;
    pub const TEMPLE: i8 = 10;
    pub const LEPREHALL: i8 = 11;
    pub const COCKNEST: i8 = 12;
    pub const ANTHOLE: i8 = 13;
    /// Everything above this is a shop; it is also the general store.
    pub const SHOPBASE: i8 = 14;
    pub const ARMORSHOP: i8 = 15;
    pub const SCROLLSHOP: i8 = 16;
    pub const POTIONSHOP: i8 = 17;
    pub const WEAPONSHOP: i8 = 18;
    pub const FOODSHOP: i8 = 19;
    pub const RINGSHOP: i8 = 20;
    pub const WANDSHOP: i8 = 21;
    pub const TOOLSHOP: i8 = 22;
    pub const BOOKSHOP: i8 = 23;
    pub const FODDERSHOP: i8 = 24;
    pub const CANDLESHOP: i8 = 25;
    /// `MAXRTYPE`.
    pub const MAXRTYPE: i8 = CANDLESHOP;
    /// `UNIQUESHOP`: shops here and above are not made at random.
    pub const UNIQUESHOP: i8 = CANDLESHOP;
}

/// `MAX_SUBROOMS` (global.h:386).
pub const MAX_SUBROOMS: usize = 24;
/// `MAXNROFROOMS` (global.h:385).
pub const MAXNROFROOMS: usize = 40;
/// `NO_ROOM`, `SHARED`, `SHARED_PLUS` and `ROOMOFFSET` (mkroom.h:87-92): the values of a
/// square's `roomno`.
pub const NO_ROOM: u8 = 0;
pub const SHARED: u8 = 1;
pub const SHARED_PLUS: u8 = 2;
pub const ROOMOFFSET: u8 = 3;
/// `FILL_NONE`, `FILL_NORMAL`, `FILL_LVFLAGS` (mkroom.h:95-103): the values of `needfill`.
pub const FILL_NONE: i8 = 0;
pub const FILL_NORMAL: i8 = 1;
pub const FILL_LVFLAGS: i8 = 2;

/// The engine's room kind until L2 (`rtype` is C's; [`Room::new`] keeps both).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoomType {
    Normal,
    Shop,
    Temple { alignment: Alignment },
}

/// A classified dungeon room with spatial bounds and semantic type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub rect: Rect,
    pub room_type: RoomType,
    pub is_dark: bool,
    /// C `struct mkroom` (mkroom.h:11): `rtype`, one of [`rtype`].
    #[serde(default)]
    pub rtype: i8,
    /// `orig_rtype`: as `rtype`, but not zeroed later.
    #[serde(default)]
    pub orig_rtype: i8,
    /// `rlit`: is the room lit.
    #[serde(default)]
    pub rlit: i8,
    /// `needfill`: [`FILL_NONE`], [`FILL_NORMAL`] or [`FILL_LVFLAGS`].
    #[serde(default)]
    pub needfill: i8,
    /// `needjoining`: should the room connect to others.
    #[serde(default)]
    pub needjoining: bool,
    /// `doorct`: the door count.
    #[serde(default)]
    pub doorct: i8,
    /// `fdoor`: the index of the room's first door in the level's `doors`.
    #[serde(default)]
    pub fdoor: i32,
    /// `nsubrooms`: the number of subrooms.
    #[serde(default)]
    pub nsubrooms: i8,
    /// `irregular`: the room is not rectangular.
    #[serde(default)]
    pub irregular: bool,
    /// `roomnoidx`.
    #[serde(default)]
    pub roomnoidx: i8,
    /// `sbrooms[MAX_SUBROOMS]`: indices into the level's subrooms (C keeps pointers).
    #[serde(default)]
    pub sbrooms: [i8; MAX_SUBROOMS],
    /// `resident`: the priest, shopkeeper or guard of the room.
    #[serde(default)]
    pub resident: Option<ActorId>,
}

impl std::ops::Deref for Room {
    type Target = Rect;
    fn deref(&self) -> &Self::Target {
        &self.rect
    }
}

impl Room {
    pub fn new(rect: Rect, room_type: RoomType) -> Self {
        let rtype = match room_type {
            RoomType::Normal => rtype::OROOM,
            RoomType::Shop => rtype::SHOPBASE,
            RoomType::Temple { .. } => rtype::TEMPLE,
        };
        Self {
            rect,
            room_type,
            is_dark: false,
            rtype,
            orig_rtype: rtype,
            rlit: 1,
            needfill: FILL_NORMAL,
            needjoining: true,
            doorct: 0,
            fdoor: 0,
            nsubrooms: 0,
            irregular: false,
            roomnoidx: 0,
            sbrooms: [0; MAX_SUBROOMS],
            resident: None,
        }
    }

    pub fn with_dark(mut self, is_dark: bool) -> Self {
        self.is_dark = is_dark;
        self.rlit = i8::from(!is_dark);
        self
    }
}
