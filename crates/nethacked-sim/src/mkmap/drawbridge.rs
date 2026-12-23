//! C `dbridge.c`: the drawbridge a level file asks for, and its destruction.

use nethacked_data::ItemKindId;
use nethacked_dungeon::W_NONDIGGABLE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DbDir, DbUnder, DoorState, Tile};

use crate::dig::MAY_HIT;
use crate::events::GameEvent;
use crate::splev::lua::location::square;
use crate::vault::typ::is_wall;
use crate::world::{say, SimulationWorld};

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

    /// C `destroy_drawbridge(x, y)`: the bridge at `at` is gone, its portcullis an empty doorway,
    /// and iron chains fly about.
    // not modelled: who stands on the bridge or under the portcullis (`set_entity`, `e_died`,
    // `do_entity`; M6c)
    // C: dbridge.c destroy_drawbridge
    pub(crate) fn destroy_drawbridge(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let Tile::Drawbridge { open, under, .. } = *self.level.get_tile(at) else {
            return;
        };
        let (mut x, mut y) = (at.x as i32, at.y as i32);
        self.get_wall_for_db(&mut x, &mut y);
        let wall = square(x, y).unwrap_or(at);
        let into = match under {
            DbUnder::Moat => Some("moat".to_string()),
            DbUnder::Lava => Some("lava".to_string()), // not modelled: hliquid (M7),
            DbUnder::Ice | DbUnder::Floor => None,
        };
        // the portcullis of a raised bridge is what falls into the moat
        let portcullis = !open && into.is_some();
        let seen = if portcullis { wall } else { at };
        if self.cansee(seen) || self.hero_coord() == seen {
            let line = Messages::drawbridge_falls(portcullis, into.as_deref(), self.locale);
            say(events, &line);
        } else if let Some(you) = self.you_hear() {
            say(
                events,
                &Messages::drawbridge_heard(you, into.is_some(), self.locale),
            );
        }
        let left = match under {
            DbUnder::Moat => Tile::Moat,
            DbUnder::Lava => Tile::Lava,
            DbUnder::Ice => Tile::Ice { was_moat: true },
            DbUnder::Floor => Tile::Room,
        };
        self.level.set_tile(at, left);
        if into.is_some() {
            if let Some(boulder) = self.floor_boulder_at(at) {
                self.obj_extract_self(boulder);
                self.flooreffects(boulder, at, "fall", events);
            }
        }
        self.wake_nearto(at, 500, events);
        let doorway = Tile::Door {
            state: DoorState::NoDoor,
            trapped: false,
        };
        self.level.set_tile(wall, doorway);
        for c in [at, wall] {
            if self.level.traps.contains_key(&c) {
                self.deltrap(c, events);
            }
            self.level.remove_engraving(c);
        }
        self.scatter_debris(at, wall, events);
        self.vision_recalc();
        // not modelled: u.uevent.uopened_dbridge at the Castle (M6c)
    }

    /// The iron chains of a bridge that fell, on its two squares.
    // C: dbridge.c destroy_drawbridge
    fn scatter_debris(&mut self, at: Coord, wall: Coord, events: &mut Vec<GameEvent>) {
        for _ in 0..self.rn2(6) {
            // the span and its portcullis share a row or a column
            let x = if self.rn2(2) != 0 { at.x } else { wall.x };
            let y = if self.rn2(2) != 0 { at.y } else { wall.y };
            let c = Coord::new_unchecked(x, y);
            let chain = self.mksobj_at(ItemKindId::IRON_CHAIN, c, true, false);
            self.scatter(c, 1, MAY_HIT, Some(chain), events);
        }
    }
}

impl SimulationWorld {
    /// Raises the drawbridge at `at`.
    // not ported: close_drawbridge (B1)
    // C: dbridge.c close_drawbridge
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn close_drawbridge(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        self.entered_stub("close_drawbridge");
        let _ = (at, events);
    }

    /// Lowers the drawbridge whose portcullis is at `at`.
    // not ported: open_drawbridge (B1)
    // C: dbridge.c open_drawbridge
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn open_drawbridge(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        self.entered_stub("open_drawbridge");
        let _ = (at, events);
    }
}
