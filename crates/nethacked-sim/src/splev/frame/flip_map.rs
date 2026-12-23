//! C `sp_lev.c` `flip_level`: the squares themselves, and what the hero remembers of them.

use std::collections::HashMap;

use nethacked_dungeon::Posed;
use nethacked_types::{Coord, DbDir, Tile};

use super::flip::{swapbits, Flip};
use super::premap::SVALL;
use crate::world::SimulationWorld;

fn at(x: i32, y: i32) -> Coord {
    Coord::new_unchecked(x as usize, y as usize)
}

/// What a map has for the two squares changes places.
fn swap_in<T>(map: &mut HashMap<Coord, T>, a: Coord, b: Coord) {
    let (of_a, of_b) = (map.remove(&a), map.remove(&b));
    of_a.and_then(|v| map.insert(b, v));
    of_b.and_then(|v| map.insert(a, v));
}

/// A drawbridge's portcullis is on the other side.
// C: sp_lev.c flip_dbridge_horizontal
fn flip_dbridge_horizontal(lev: &mut Tile) {
    if let Tile::Drawbridge { dir, .. } = lev {
        *dir = match *dir {
            DbDir::West => DbDir::East,
            DbDir::East => DbDir::West,
            other => other,
        };
    }
}

// C: sp_lev.c flip_dbridge_vertical
fn flip_dbridge_vertical(lev: &mut Tile) {
    if let Tile::Drawbridge { dir, .. } = lev {
        *dir = match *dir {
            DbDir::North => DbDir::South,
            DbDir::South => DbDir::North,
            other => other,
        };
    }
}

impl SimulationWorld {
    /// C's `levl[][]` of the two squares changes places, all of `struct rm`.
    fn swap_squares(&mut self, a: Coord, b: Coord, turn: fn(&mut Tile)) {
        let level = &mut self.level;
        turn(level.get_tile_mut(a));
        turn(level.get_tile_mut(b));
        let of_a = level.get_tile(a).clone();
        let of_b = std::mem::replace(level.get_tile_mut(b), of_a);
        level.set_tile(a, of_b);
        // without a grid the light is that of the rooms, which are flipped
        if level.lit.is_some() {
            let (lit_a, lit_b) = (level.lit_at(a), level.lit_at(b));
            level.set_lit(a, lit_b);
            level.set_lit(b, lit_a);
        }
        swap_in(&mut level.sq, a, b);
        swap_in(&mut level.memory, a, b);
        swap_in(&mut level.posed, a, b);
        swap_in(&mut level.last_seen, a, b);
        let unseen = &mut level.remembered_unseen;
        let (of_a, of_b) = (unseen.remove(&a), unseen.remove(&b));
        unseen.extend(of_a.then_some(b));
        unseen.extend(of_b.then_some(a));
    }

    /// The squares, the middle row or column staying as it is: a drawbridge there keeps its
    /// way, as C's does.
    // C: sp_lev.c flip_level, the map
    pub(super) fn flip_map(&mut self, flip: &Flip) {
        let Flip {
            minx,
            miny,
            maxx,
            maxy,
            ..
        } = *flip;
        if flip.vertical() {
            for x in minx..=maxx {
                for y in miny..miny + (maxy - miny + 1) / 2 {
                    let ny = maxy - y + miny;
                    self.swap_squares(at(x, y), at(x, ny), flip_dbridge_vertical);
                }
            }
        }
        if flip.horizontal() {
            for x in minx..minx + (maxx - minx + 1) / 2 {
                for y in miny..=maxy {
                    let nx = maxx - x + minx;
                    self.swap_squares(at(x, y), at(nx, y), flip_dbridge_horizontal);
                }
            }
        }
    }

    /// The angles each square has been seen from, and the walls the hero remembers.
    // C: sp_lev.c flip_visuals
    pub(super) fn flip_visuals(&mut self, flip: &Flip) {
        for y in flip.miny..=flip.maxy {
            for x in flip.minx..=flip.maxx {
                let c = at(x, y);
                let mut seenv = self.level.seenv(c);
                if seenv == 0 {
                    continue;
                }
                if seenv != SVALL {
                    // SV2 SV1 SV0
                    // SV3 -+- SV7
                    // SV4 SV5 SV6
                    if flip.vertical() {
                        seenv = swapbits(seenv, 2, 4);
                        seenv = swapbits(seenv, 1, 5);
                        seenv = swapbits(seenv, 0, 6);
                    }
                    if flip.horizontal() {
                        seenv = swapbits(seenv, 2, 0);
                        seenv = swapbits(seenv, 3, 7);
                        seenv = swapbits(seenv, 4, 6);
                    }
                    self.level.set_seenv(c, seenv);
                }
                let tile = self.level.get_tile(c);
                let wall = tile.is_wall() || matches!(tile, Tile::SecretDoor { .. });
                if wall && self.remembers_cmap(c) {
                    self.map_background(c);
                }
            }
        }
    }

    /// C `glyph_is_cmap(levl[x][y].glyph)`: she remembers terrain or a trap there, no object
    /// and no unseen monster.
    // C: display.h glyph_is_cmap
    fn remembers_cmap(&self, c: Coord) -> bool {
        let level = &self.level;
        let object = (level.last_seen.get(&c)).is_some_and(|saw| saw.object.is_some())
            || matches!(level.posed.get(&c), Some(Posed::Object { .. }));
        level.memory.contains_key(&c) && !object && !level.remembered_unseen.contains(&c)
    }
}
