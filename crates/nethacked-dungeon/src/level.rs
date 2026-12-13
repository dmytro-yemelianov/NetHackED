//! Complete 80x21 Dungeon Level data structure and tile accessors.

use nethacked_core::engraving::Engraving;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

use crate::room::Room;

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

/// Complete $80 \times 21$ Dungeon Level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DungeonLevel {
    pub tiles: Vec<Vec<Tile>>,
    pub rooms: Vec<Room>,
    pub stairs_up: Coord,
    pub stairs_down: Coord,
    #[serde(with = "coord_map")]
    pub engravings: HashMap<Coord, Engraving>,
    #[serde(default, with = "coord_map")]
    pub traps: HashMap<Coord, nethacked_types::TrapRecord>,
    #[serde(default)]
    pub is_dark: bool,
    /// C `level.flags.noteleport`; ordinary teleport restrictions are owned by the level.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_teleport: bool,
    /// C `level.flags.shortsighted`: hostile monsters see the hero from 12
    /// squares at most. M6 sets it on the levels that have it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shortsighted: bool,
    /// What the hero remembers of each cell it has seen: glyph and C colour
    /// (C `levl[x][y].glyph`). It travels with the level.
    #[serde(default, with = "coord_map")]
    pub memory: HashMap<Coord, (char, u8)>,
    /// C `svu.updest`: where a hero arriving from below by other means than
    /// stairs lands (inclusive bounds); `None` (C `lx == 0`) is anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updest: Option<crate::room::Rect>,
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
    /// Raised by [`DungeonLevel::set_tile`] and [`DungeonLevel::get_tile_mut`]:
    /// a view computed for another number is stale. Not saved.
    #[serde(skip)]
    pub revision: u64,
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
            traps: HashMap::new(),
            is_dark: false,
            no_teleport: false,
            shortsighted: false,
            memory: HashMap::new(),
            updest: None,
            utrack: Utrack::default(),
            lit: None,
            remembered_unseen: BTreeSet::new(),
            revision: 0,
        }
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
