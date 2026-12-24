//! C `dbridge.c`: the drawbridge a level file asks for; how it opens, closes and is destroyed, and
//! what that does to those who stand there.

mod destroy;
mod do_entity;
mod entity;
mod work;

use nethacked_dungeon::W_NONDIGGABLE;
use nethacked_types::{Coord, DbDir, DoorState, Tile};

use crate::splev::lua::location::square;
use crate::vault::typ::is_wall;
use crate::world::SimulationWorld;

/// C `DB_NORTH`, `DB_SOUTH`, `DB_EAST` (rm.h); every other number is `DB_WEST` here.
const DB_NORTH: i32 = 0;
const DB_SOUTH: i32 = 1;
const DB_EAST: i32 = 2;
const DB_WEST: i32 = 3;
/// C `DB_LAVA` (rm.h): the bridge spans lava.
const DB_LAVA: u8 = 4;

impl SimulationWorld {
    /// The bridge at `x, y` with its portcullis `dir` (C's `DB_*` number) of it, open or
    /// raised; whether there is a wall for the portcullis.
    // C: dbridge.c create_drawbridge
    pub fn create_drawbridge(&mut self, x: i32, y: i32, dir: i32, flag: bool) -> bool {
        // not modelled: impossible("bad direction in create_drawbridge") (interface, M8)
        let (horiz, x2, y2) = match dir {
            DB_NORTH => (true, x, y - 1),
            DB_SOUTH => (true, x, y + 1),
            DB_EAST => (false, x + 1, y),
            _ => (false, x - 1, y),
        };
        let (Some(span), Some(wall)) = (square(x, y), square(x2, y2)) else {
            return false;
        };
        if !is_wall(self.level.get_tile(wall).typ() as i8) {
            return false;
        }
        let lava = matches!(self.level.get_tile(span), Tile::Lava);
        let (portcullis, info) = if flag {
            let (state, trapped) = (DoorState::NoDoor, false);
            (Tile::Door { state, trapped }, 0)
        } else {
            // drawbridges are non-diggable
            (Tile::DrawbridgeWall, W_NONDIGGABLE)
        };
        let mask = dir.clamp(DB_NORTH, DB_WEST) as u8 | if lava { DB_LAVA } else { 0 };
        self.level.set_tile(span, Tile::drawbridge_of(flag, mask));
        self.level.set_wall_info(span, 0);
        self.level.set_tile(wall, portcullis);
        self.level.set_wall_info(wall, info);
        self.level.sq.entry(span).or_default().horizontal = !horiz;
        self.level.sq.entry(wall).or_default().horizontal = horiz;
        true
    }

    /// The square of the portcullis of the drawbridge at `at`.
    // C: dbridge.c get_wall_for_db
    fn wall_for_db(&self, at: Coord) -> Coord {
        let (mut x, mut y) = (at.x as i32, at.y as i32);
        self.get_wall_for_db(&mut x, &mut y);
        square(x, y).unwrap_or(at)
    }

    /// From the drawbridge at `x, y` to its portcullis.
    // C: dbridge.c get_wall_for_db
    pub fn get_wall_for_db(&self, x: &mut i32, y: &mut i32) {
        let bridge = square(*x, *y).map(|c| self.level.get_tile(c));
        if let Some(Tile::Drawbridge { dir, .. }) = bridge {
            match dir {
                DbDir::North => *y -= 1,
                DbDir::South => *y += 1,
                DbDir::East => *x += 1,
                DbDir::West => *x -= 1,
            }
        }
    }
}
