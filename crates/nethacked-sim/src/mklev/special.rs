//! The special rooms an ordinary level gets (mkroom.c): its shop and its temple, and which are
//! zoos or swamps.

use nethacked_data::monster_tables::{ShopClass, SHTYPES};
use nethacked_dungeon::room::rtype::*;
use nethacked_dungeon::room::FILL_NORMAL;
use nethacked_dungeon::{Rect, Room, RoomType};
use nethacked_types::{Alignment, Coord, ItemClass, Tile};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// C `isbig(sroom)`: a room of more than 20 squares.
// C: mkroom.c isbig
fn isbig(room: &Room) -> bool {
    // the engine's rectangle holds the walls: hx - lx + 1 is x2 - x1 - 1
    let area = (room.x2 - room.x1 - 1) * (room.y2 - room.y1 - 1);
    area > 20
}

/// The squares at most one step from `c` within the floor of `room`, by columns.
fn near_in_room(room: &Room, c: Coord) -> impl Iterator<Item = Coord> {
    let xs = (c.x.max(1) - 1).max(room.x1 + 1)..=(c.x + 1).min(room.x2 - 1);
    let ys = (c.y.max(1) - 1).max(room.y1 + 1)..=(c.y + 1).min(room.y2 - 1);
    xs.flat_map(move |x| ys.clone().map(move |y| Coord::new_unchecked(x, y)))
}

impl SimulationWorld {
    /// C `do_mkroom(roomtype)`: makes a room of the level into one of a given type.
    // C: mkroom.c do_mkroom
    pub fn do_mkroom(&mut self, roomtype: i32, events: &mut Vec<GameEvent>) {
        match i8::try_from(roomtype).unwrap_or(OROOM) {
            SHOPBASE.. => self.mkshop(), // someday, we should be able to specify shop type
            kind @ (COURT | ZOO | BEEHIVE | MORGUE | BARRACKS | LEPREHALL | COCKNEST | ANTHOLE) => {
                self.mkzoo(kind, events);
            }
            SWAMP => self.mkswamp(events),
            TEMPLE => self.mktemple(events),
            _ => {} // impossible("Tried to make a room of type %d.")
        }
    }

    /// C `mkshop()`: the first room with one door and no stairs is a shop, of a type by
    /// chance; `fill_special_room` stocks it at the end of `makelevel`.
    // not modelled: wizard mode's SHOPTYPE, which calls `mkzoo`, `mktemple` or `mkswamp` (M8)
    // C: mkroom.c mkshop
    fn mkshop(&mut self) {
        let eligible = |w: &Self, idx: usize| {
            let room = &w.level.rooms[idx];
            room.rtype == OROOM
                && !w.has_dnstairs(idx)
                && !w.has_upstairs(idx)
                && room.doorct == 1
                && !w.invalid_shop_shape(room)
        };
        let Some(idx) = (0..self.level.nroom).find(|&i| eligible(self, i)) else {
            return;
        };
        if self.level.rooms[idx].rlit == 0 {
            let walls = self.level.rooms[idx].rect;
            self.light_area(&walls);
            let room = &mut self.level.rooms[idx];
            (room.rlit, room.is_dark) = (1, false);
        }
        // pick a shop type at random
        let mut j = self.rnd(100) as i32;
        let mut i = 0;
        loop {
            j -= SHTYPES[i].share as i32;
            if j <= 0 {
                break;
            }
            i += 1;
        }
        // big rooms cannot be wand or book shops, so make them general stores
        let small_only = [ItemClass::Wand, ItemClass::Spellbook].map(ShopClass::Class);
        if isbig(&self.level.rooms[idx]) && small_only.contains(&SHTYPES[i].class) {
            i = 0;
        }
        let room = &mut self.level.rooms[idx];
        (room.rtype, room.room_type) = (SHOPBASE + i as i8, RoomType::Shop);
        // set room bits before stocking the shop
        self.topologize(idx);
        self.level.rooms[idx].needfill = FILL_NORMAL;
    }

    /// C `pick_room(strict)`: an unused room, preferably with only one door; without stairs
    /// when `strict`, else one time in three one with stairs down.
    // not modelled: wizard mode, where any room will do (M8)
    // C: mkroom.c pick_room
    pub(super) fn pick_room(&mut self, strict: bool) -> Option<usize> {
        let nroom = self.level.nroom;
        let first = self.rn2(nroom as u32) as usize;
        for idx in (0..nroom).map(|i| (first + i) % nroom) {
            if self.level.rooms[idx].rtype != OROOM || self.has_upstairs(idx) {
                continue;
            }
            if self.has_dnstairs(idx) && (strict || self.rn2(3) != 0) {
                continue;
            }
            if self.level.rooms[idx].doorct == 1 || self.rn2(5) == 0 {
                return Some(idx);
            }
        }
        None
    }

    /// C `shrine_pos(roomno)`: the middle of room `idx`; of two middle squares, one by chance.
    // C: mkroom.c shrine_pos
    fn shrine_pos(&mut self, idx: usize) -> Coord {
        let Rect { x1, y1, x2, y2 } = self.level.rooms[idx].rect;
        let mut middle = |lo: usize, hi: usize| {
            let delta = hi - lo;
            lo + delta / 2 + usize::from(delta % 2 != 0 && self.rn2(2) != 0)
        };
        let x = middle(x1 + 1, x2 - 1);
        Coord::new_unchecked(x, middle(y1 + 1, y2 - 1))
    }

    /// C `mktemple()`: a room without stairs is a temple, with its altar and its priest.
    // not modelled: AM_SHRINE of the altar, which this maker does not set (M6b)
    // C: mkroom.c mktemple
    fn mktemple(&mut self, events: &mut Vec<GameEvent>) {
        let Some(idx) = self.pick_room(true) else {
            return;
        };
        let shrine_spot = self.shrine_pos(idx);
        // C align.h Amask2align
        let align = match self.induced_align(80) {
            1 => Alignment::Chaotic,
            2 => Alignment::Neutral,
            4 => Alignment::Lawful,
            _ => Alignment::Unaligned,
        };
        let room = &mut self.level.rooms[idx];
        (room.rtype, room.room_type) = (TEMPLE, RoomType::Temple { alignment: align });
        self.level.set_tile(shrine_spot, Tile::altar(align));
        let lvl = self.u_uz();
        self.priestini(lvl, idx, shrine_spot, false, events);
        self.level.set_tile(shrine_spot, Tile::shrine(align));
        self.level.flags.has_temple = true;
    }

    /// C `invalid_shop_shape(sroom)`: the shopkeeper just inside the door could step to one
    /// other square only, or there is no square inside the door.
    // C: mkroom.c invalid_shop_shape
    fn invalid_shop_shape(&self, room: &Room) -> bool {
        let floor = |c: &Coord| *self.level.get_tile(*c) == Tile::Room;
        let door = self.level.doors[room.fdoor as usize];
        // First, identify squares inside the room and next to the door.
        let inside: Vec<Coord> = near_in_room(room, door).filter(floor).collect();
        match inside[..] {
            [] => true, // impossible("invalid_shop_shape: no squares inside door?")
            // scan all adjacent squares for other squares that are part of this room
            [only] => {
                let others = near_in_room(room, only).filter(|c| *c != only && floor(c));
                others.count() == 1
            }
            // the shopkeeper already has alternate squares to move to
            _ => false,
        }
    }
}
