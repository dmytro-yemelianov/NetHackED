//! Complete 80x21 Dungeon Level data structure and tile accessors.

use nethacked_core::engraving::Engraving;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::last_seen::LastSeen;
pub use crate::level_flags::LevelFlags;
pub use crate::level_rooms::SqRoom;
use crate::room::{ExclusionZone, Room};
use nethacked_types::ItemId;

/// C `UTSZ` (track.c:9): the squares of the hero's track.
pub const UTSZ: usize = 100;

/// C's ring of the hero's last squares (track.c `utrack[UTSZ]`, `utcnt`,
/// `utpnt`). C saves it with the level (save.c:553): it is empty on a new
/// level, kept on one that is left and found again. `settrack` (W1) fills it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Utrack {
    /// The squares written so far; `ring.len()` is C's `utcnt`.
    pub ring: Vec<Coord>,
    /// C `utpnt`: the next place to write.
    pub pnt: usize,
}

impl Utrack {
    /// C `initrack()`: forget the track.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Whether nothing was written (the wire omits it).
    pub fn is_empty(&self) -> bool {
        self.ring.is_empty() && self.pnt == 0
    }
}

/// C `struct damage` (rm.h:408): a piece of shop damage waiting for repair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Damage {
    pub when: i64,
    pub cost: i64,
    pub place: Coord,
    /// `typ`: from `struct rm`.
    pub typ: i8,
    pub flags: u8,
}

/// C `struct stairway` (stairs.h:8): one stair, ladder or branch of the level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stairway {
    pub sx: i16,
    pub sy: i16,
    /// `tolev`: where it goes, as `(dnum, dlevel)`.
    pub tolev: (i16, i16),
    pub up: bool,
    pub isladder: bool,
    pub u_traversed: bool,
}

/// What a mimic in sight posed as, in the hero's memory of its square: the part of C's glyph
/// that a symbol and a colour do not tell.
// C: display.c display_monster
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Posed {
    /// The map symbol (C `cmap::S_*`).
    Furniture(u32),
    /// The C `otyp`, and the species of a corpse or a statue.
    Object { otyp: u32, corpsenm: Option<i32> },
}

/// Complete $80 \times 21$ Dungeon Level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DungeonLevel {
    pub tiles: Vec<Vec<Tile>>,
    pub rooms: Vec<Room>,
    pub stairs_up: Coord,
    pub stairs_down: Coord,
    #[serde(with = "coord_map")]
    pub engravings: HashMap<Coord, Engraving>,
    /// C `gf.ftrap`: in C's order, one to a square.
    #[serde(default)]
    pub traps: nethacked_types::Traps,
    #[serde(default)]
    pub is_dark: bool,
    /// C `level.flags.noteleport`; ordinary teleport restrictions are owned by the level.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_teleport: bool,
    /// C `level.flags.shortsighted`: hostile monsters see the hero from 12
    /// squares at most. M6b sets it on the levels that have it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shortsighted: bool,
    /// What the hero remembers of each cell it has seen: glyph and C colour
    /// (C `levl[x][y].glyph`). It travels with the level.
    #[serde(default, with = "coord_map")]
    pub memory: HashMap<Coord, (char, u8)>,
    /// The squares of `memory` that remember what a mimic posed as; [`DungeonLevel::remember`]
    /// writes both.
    #[serde(default, with = "coord_map", skip_serializing_if = "HashMap::is_empty")]
    pub posed: HashMap<Coord, Posed>,
    /// What the hero last saw of each square of `memory`: written and forgotten with its glyph.
    #[serde(default, with = "coord_map", skip_serializing_if = "HashMap::is_empty")]
    pub last_seen: HashMap<Coord, LastSeen>,
    /// C `svu.updest`: where a hero arriving from below by other means than
    /// stairs lands (inclusive bounds); `None` (C `lx == 0`) is anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updest: Option<crate::room::DestArea>,
    /// C `svd.dndest`: the same for one who arrives from above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dndest: Option<crate::room::DestArea>,
    /// C `utrack`, `utcnt`, `utpnt`: the hero's track on this level.
    #[serde(default, skip_serializing_if = "Utrack::is_empty")]
    pub utrack: Utrack,
    /// C `levl[x][y].lit` as a grid (`[x][y]`): present for a level staged from
    /// a trace; without it [`DungeonLevel::lit_at`] derives the answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lit: Option<Vec<Vec<bool>>>,
    /// The squares with a remembered unseen monster (C `GLYPH_INVISIBLE`);
    /// empty until V3.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub remembered_unseen: BTreeSet<Coord>,
    /// Raised by [`DungeonLevel::set_tile`] and [`DungeonLevel::get_tile_mut`],
    /// which the engine changes `tiles` by, and each level made or loaded
    /// starts its own range: a view computed for another number is stale.
    /// Not saved.
    #[serde(skip, default = "new_revisions")]
    pub revision: u64,
    /// C `svd.doors`: the doors of the level, grouped by room (`Room::fdoor`, `doorct`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub doors: Vec<Coord>,
    /// C `svn.nroom`: the number of ordinary rooms (the vault is after them).
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub nroom: usize,
    /// C `levl[x][y].roomno`, `.edge`, `.horizontal` of the squares that have any.
    #[serde(default, with = "coord_map", skip_serializing_if = "HashMap::is_empty")]
    pub sq: HashMap<Coord, SqRoom>,
    /// C `level.flags` of `struct levelflags` that tell what the level holds.
    #[serde(default, skip_serializing_if = "LevelFlags::is_default")]
    pub flags: LevelFlags,
    /// C `gs.subrooms`; `gn.nsubroom` is its length. A room's `sbrooms` are indices here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subrooms: Vec<Room>,
    /// C `sve.exclusion_zones`, in the order of C's chain.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclusion_zones: Vec<ExclusionZone>,
    /// C `level.damagelist` (rm.h:480): shop damage not yet repaired.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damagelist: Vec<Damage>,
    /// C `gb.billobjs`: the used-up objects still on a shopkeeper's bill.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub billobjs: Vec<ItemId>,
    /// C `gs.stairs` (decl.h:848): the stairways of the level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stairs: Vec<Stairway>,
    /// C `gr.regions`: the gas clouds and force fields, in C's order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<crate::region::NhRegion>,
}

fn is_zero_usize(n: &usize) -> bool {
    *n == 0
}

/// The first `revision` of a level: no other level of this process has it,
/// nor any of the next 2^32 after it.
fn new_revisions() -> u64 {
    static LEVELS: AtomicU64 = AtomicU64::new(0);
    LEVELS.fetch_add(1, Ordering::Relaxed) << 32
}

impl Default for DungeonLevel {
    fn default() -> Self {
        Self::new_solid(Tile::Stone)
    }
}

impl DungeonLevel {
    pub fn new_solid(default_tile: Tile) -> Self {
        let mut tiles = Vec::with_capacity(COLNO);
        for _ in 0..COLNO {
            let mut col = Vec::with_capacity(ROWNO);
            for _ in 0..ROWNO {
                col.push(default_tile.clone());
            }
            tiles.push(col);
        }
        Self {
            tiles,
            rooms: Vec::new(),
            stairs_up: Coord::new_unchecked(1, 1),
            stairs_down: Coord::new_unchecked(1, 1),
            engravings: HashMap::new(),
            traps: Default::default(),
            is_dark: false,
            no_teleport: false,
            shortsighted: false,
            memory: HashMap::new(),
            posed: HashMap::new(),
            last_seen: HashMap::new(),
            updest: None,
            dndest: None,
            utrack: Utrack::default(),
            lit: None,
            remembered_unseen: BTreeSet::new(),
            revision: new_revisions(),
            doors: Vec::new(),
            nroom: 0,
            sq: HashMap::new(),
            flags: LevelFlags::default(),
            damagelist: Vec::new(),
            billobjs: Vec::new(),
            subrooms: Vec::new(),
            exclusion_zones: Vec::new(),
            stairs: Vec::new(),
            regions: Vec::new(),
        }
    }

    /// The hero remembers `glyph` at `at` (C `levl[x][y].glyph = glyph`), `posed` if a mimic
    /// showed it: what she remembered there before is gone.
    pub fn remember(&mut self, at: Coord, glyph: (char, u8), posed: Option<Posed>) {
        self.memory.insert(at, glyph);
        match posed {
            Some(posed) => self.posed.insert(at, posed),
            None => self.posed.remove(&at),
        };
    }

    pub fn get_engraving(&self, coord: Coord) -> Option<&Engraving> {
        self.engravings.get(&coord)
    }

    pub fn set_engraving(&mut self, coord: Coord, engraving: Engraving) {
        self.engravings.insert(coord, engraving);
    }

    pub fn remove_engraving(&mut self, coord: Coord) -> Option<Engraving> {
        self.engravings.remove(&coord)
    }

    /// Smudges an engraving (e.g. from walking over dust). Returns Some(None) if completely erased,
    /// Some(Some(degraded)) if degraded, or None if no engraving existed.
    pub fn smudge_engraving(&mut self, coord: Coord) -> Option<Option<Engraving>> {
        if let Some(e) = self.engravings.get(&coord) {
            let smudged = e.smudge();
            if let Some(new_e) = smudged {
                self.engravings.insert(coord, new_e.clone());
                Some(Some(new_e))
            } else {
                self.engravings.remove(&coord);
                Some(None)
            }
        } else {
            None
        }
    }

    #[inline]
    pub fn get_tile(&self, c: Coord) -> &Tile {
        &self.tiles[c.x][c.y]
    }

    #[inline]
    pub fn get_tile_mut(&mut self, c: Coord) -> &mut Tile {
        self.revision += 1;
        &mut self.tiles[c.x][c.y]
    }

    #[inline]
    pub fn set_tile(&mut self, c: Coord, tile: Tile) {
        self.revision += 1;
        self.tiles[c.x][c.y] = tile;
    }

    pub fn is_passable(&self, c: Coord) -> bool {
        self.get_tile(c).is_passable()
    }

    pub fn is_transparent(&self, c: Coord) -> bool {
        self.get_tile(c).is_transparent()
    }

    /// Returns the room containing the coordinate within its inner floor bounds, if any.
    pub fn room_at(&self, c: Coord) -> Option<&Room> {
        self.rooms.iter().find(|r| r.contains_inner(c))
    }

    /// Returns true if the coordinate is in darkness (either whole level is dark, or within a dark room).
    pub fn is_dark_at(&self, c: Coord) -> bool {
        if self.is_dark {
            return true;
        }
        for r in &self.rooms {
            if c.x >= r.x1 && c.x <= r.x2 && c.y >= r.y1 && c.y <= r.y2 {
                return r.is_dark;
            }
        }
        false
    }

    /// C `levl[x][y].lit`. With a light grid the grid answers. Without one:
    /// dark if `is_dark`; on a level with rooms lit only inside a room that
    /// is not dark, its walls included, so a corridor is dark; on a level
    /// without rooms lit. Nothing in play reads it before S1.
    // C: rm.h levl[x][y].lit
    pub fn lit_at(&self, c: Coord) -> bool {
        if let Some(grid) = &self.lit {
            return grid
                .get(c.x)
                .and_then(|col| col.get(c.y))
                .copied()
                .unwrap_or(false);
        }
        if self.is_dark {
            return false;
        }
        if self.rooms.is_empty() {
            return true;
        }
        self.rooms
            .iter()
            .any(|r| c.x >= r.x1 && c.x <= r.x2 && c.y >= r.y1 && c.y <= r.y2 && !r.is_dark)
    }

    /// C `levl[x][y].lit = lit`. A level without a light grid gets one, as
    /// [`Self::lit_at`] answers, when the square's light changes.
    // C: rm.h levl[x][y].lit
    pub fn set_lit(&mut self, c: Coord, lit: bool) {
        if self.lit_at(c) == lit {
            return;
        }
        if self.lit.is_none() {
            let at = |x, y| self.lit_at(Coord::new_unchecked(x, y));
            let column = |x| (0..ROWNO).map(|y| at(x, y)).collect();
            self.lit = Some((0..COLNO).map(column).collect());
        }
        let grid = self.lit.as_mut().expect("just made");
        if let Some(square) = grid.get_mut(c.x).and_then(|col| col.get_mut(c.y)) {
            *square = lit;
        }
    }
}

/// Serializes `HashMap<Coord, V>` as a coordinate-sorted sequence of `(Coord, V)` pairs:
/// valid JSON (no struct keys) and deterministic ordering.
mod coord_map {
    use nethacked_types::Coord;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::HashMap;

    pub fn serialize<S, V>(map: &HashMap<Coord, V>, s: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
        V: Serialize,
    {
        let mut entries: Vec<(&Coord, &V)> = map.iter().collect();
        entries.sort_by_key(|(c, _)| **c);
        s.collect_seq(entries)
    }

    pub fn deserialize<'de, D, V>(d: D) -> Result<HashMap<Coord, V>, D::Error>
    where
        D: Deserializer<'de>,
        V: Deserialize<'de>,
    {
        let entries: Vec<(Coord, V)> = Vec::deserialize(d)?;
        Ok(entries.into_iter().collect())
    }
}
