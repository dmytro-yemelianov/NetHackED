//! C `extralev.c` and `mklev.c`: the Rogue level, three rooms by three.

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_dungeon::room::rtype::OROOM;
use nethacked_types::{BranchId, Coord, DoorState, Tile, TrapType};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

const XL_UP: u8 = 1;
const XL_DOWN: u8 = 2;
const XL_LEFT: u8 = 4;
const XL_RIGHT: u8 = 8;

/// C `struct rogueroom`: a ninth of the level, with a room or a crossing.
#[derive(Clone, Copy, Default)]
struct RogueRoom {
    rlx: i32,
    rly: i32,
    dx: i32,
    dy: i32,
    real: bool,
    doortable: u8,
    nroom: usize,
}

/// C `gr.r`: by column, then by row.
type Grid = [[RogueRoom; 3]; 3];

fn at((x, y): (i32, i32)) -> Coord {
    Coord::new_unchecked(x as usize, y as usize)
}

impl SimulationWorld {
    /// The rooms of the Rogue level and the corridors between them.
    // C: extralev.c makeroguerooms
    pub fn makeroguerooms(&mut self, events: &mut Vec<GameEvent>) {
        self.level.nroom = 0;
        let mut r = Grid::default();
        for y in 0..3 {
            for (x, column) in r.iter_mut().enumerate() {
                column[y] = self.rogue_room(x, y);
            }
        }
        let (x, y) = (self.rn2(3) as usize, self.rn2(3) as usize);
        self.miniwalk(&mut r, x, y);
        self.level.nroom = 0;
        for y in 0..3 {
            for (x, column) in r.iter_mut().enumerate() {
                let here = &mut column[y];
                if here.real {
                    let nroom = self.level.nroom;
                    here.nroom = nroom;
                    self.mklev_globals.smeq[nroom] = nroom as i8;
                    let lowx = 1 + 26 * x as i32 + here.rlx;
                    let lowy = 7 * y as i32 + here.rly;
                    let (hix, hiy) = (lowx + here.dx - 1, lowy + here.dy - 1);
                    // lit by chance: Rogue rooms are only met below level 10
                    let lit = self.rn2(7) == 0;
                    self.add_room((lowx, lowy, hix, hiy), lit, OROOM, false);
                }
            }
        }
        for y in 0..3 {
            for x in 0..3 {
                if r[x][y].doortable & XL_DOWN != 0 {
                    self.roguecorr(&mut r, (x, y), XL_DOWN, events);
                }
                if r[x][y].doortable & XL_RIGHT != 0 {
                    self.roguecorr(&mut r, (x, y), XL_RIGHT, events);
                }
                // not modelled: impossible("left end of %d, %d never connected?") and
                // the up end's (interface, M8)
            }
        }
    }

    /// One ninth of the level: a room, or one time in five a crossing. The last is a room if
    /// no other is.
    // C: extralev.c makeroguerooms
    fn rogue_room(&mut self, x: usize, y: usize) -> RogueRoom {
        let last = y == 2;
        let mut here = RogueRoom::default();
        if self.rn2(5) == 0 && (self.level.nroom != 0 || (x < 2 && y < 2)) {
            here.rlx = self.rn1(22, 2);
            here.rly = self.rn1(if last { 4 } else { 3 }, 2);
        } else {
            here.real = true;
            here.dx = self.rn1(22, 2); // 2-23 long, plus walls
            here.dy = self.rn1(if last { 4 } else { 3 }, 2); // 2-5 high, plus walls
            here.rlx = self.rnd((23 - here.dx + 1) as u32) as i32;
            here.rly = self.rnd((if last { 5 } else { 4 } - here.dy + 1) as u32) as i32;
            self.level.nroom += 1;
        }
        here
    }

    /// The walk that connects the ninths: it goes on where no way was yet, and one time in
    /// ten where one was.
    // C: extralev.c miniwalk
    fn miniwalk(&mut self, r: &mut Grid, mut x: usize, mut y: usize) {
        loop {
            let here = r[x][y].doortable;
            let mut dirs = Vec::with_capacity(4);
            if x > 0 && here & XL_LEFT == 0 && (r[x - 1][y].doortable == 0 || self.rn2(10) == 0) {
                dirs.push(XL_LEFT);
            }
            if x < 2 && here & XL_RIGHT == 0 && (r[x + 1][y].doortable == 0 || self.rn2(10) == 0) {
                dirs.push(XL_RIGHT);
            }
            if y > 0 && here & XL_UP == 0 && (r[x][y - 1].doortable == 0 || self.rn2(10) == 0) {
                dirs.push(XL_UP);
            }
            if y < 2 && here & XL_DOWN == 0 && (r[x][y + 1].doortable == 0 || self.rn2(10) == 0) {
                dirs.push(XL_DOWN);
            }
            if dirs.is_empty() {
                return;
            }
            let dir = dirs[self.rn2(dirs.len() as u32) as usize];
            r[x][y].doortable |= dir;
            let back = match dir {
                XL_LEFT => {
                    x -= 1;
                    XL_RIGHT
                }
                XL_RIGHT => {
                    x += 1;
                    XL_LEFT
                }
                XL_UP => {
                    y -= 1;
                    XL_DOWN
                }
                _ => {
                    y += 1;
                    XL_UP
                }
            };
            r[x][y].doortable |= back;
            self.miniwalk(r, x, y);
        }
    }

    /// The corridor from the ninth `x, y` to the one below or right of it.
    // C: extralev.c roguecorr
    fn roguecorr(
        &mut self,
        r: &mut Grid,
        (x, y): (usize, usize),
        dir: u8,
        events: &mut Vec<GameEvent>,
    ) {
        r[x][y].doortable &= !dir;
        let from = self.rogue_end(r, (x, y), dir, events);
        // not modelled: impossible("down door from %d,%d going nowhere?"), and the right
        // one's: miniwalk stays in the grid (interface, M8)
        let (x2, y2, back) = match dir {
            XL_DOWN => (x, y + 1, XL_UP),
            _ => (x + 1, y, XL_LEFT),
        };
        r[x2][y2].doortable &= !back;
        let to = self.rogue_end(r, (x2, y2), back, events);
        self.roguejoin(from, to, dir == XL_RIGHT);
    }

    /// Where a corridor leaves the ninth `x, y` to `dir`: outside a door made for it, or the
    /// crossing.
    // C: extralev.c roguecorr
    fn rogue_end(
        &mut self,
        r: &Grid,
        (x, y): (usize, usize),
        dir: u8,
        events: &mut Vec<GameEvent>,
    ) -> (i32, i32) {
        let here = r[x][y];
        let (left, top) = (1 + 26 * x as i32 + here.rlx, 7 * y as i32 + here.rly);
        if !here.real {
            return (left, top);
        }
        let (door, out) = match dir {
            XL_DOWN => (
                (left + self.rn2(here.dx as u32) as i32, top + here.dy),
                (0, 1),
            ),
            XL_UP => ((left + self.rn2(here.dx as u32) as i32, top - 1), (0, -1)),
            XL_RIGHT => (
                (left + here.dx, top + self.rn2(here.dy as u32) as i32),
                (1, 0),
            ),
            _ => ((left - 1, top + self.rn2(here.dy as u32) as i32), (-1, 0)),
        };
        // not modelled: impossible("down: no wall at %d,%d?") and its like (interface, M8)
        self.dodoor(at(door), here.nroom, events);
        self.doorway(at(door));
        (door.0 + out.0, door.1 + out.1)
    }

    /// C's `levl[x][y].doormask = D_NODOOR`, of a door or a secret one.
    // C: part of `roguecorr` (extralev.c)
    fn doorway(&mut self, door: Coord) {
        let (locked, trapped) = (false, false);
        let tile = match self.level.get_tile(door) {
            // no door at all, once it is found
            Tile::SecretDoor { .. } => Tile::SecretDoor { locked, trapped },
            _ => Tile::Door {
                state: DoorState::NoDoor,
                trapped,
            },
        };
        self.level.set_tile(door, tile);
    }

    /// The corridor from `x1, y1` to `x2, y2`, with its bend at a place by chance.
    // C: extralev.c roguejoin
    fn roguejoin(&mut self, (x1, y1): (i32, i32), (x2, y2): (i32, i32), horiz: bool) {
        if horiz {
            let middle = x1 + self.rn2((x2 - x1 + 1) as u32) as i32;
            for x in x1.min(middle)..=x1.max(middle) {
                self.corr(at((x, y1)));
            }
            for y in y1.min(y2)..=y1.max(y2) {
                self.corr(at((middle, y)));
            }
            for x in middle.min(x2)..=middle.max(x2) {
                self.corr(at((x, y2)));
            }
        } else {
            let middle = y1 + self.rn2((y2 - y1 + 1) as u32) as i32;
            for y in y1.min(middle)..=y1.max(middle) {
                self.corr(at((x1, y)));
            }
            for x in x1.min(x2)..=x1.max(x2) {
                self.corr(at((x, middle)));
            }
            for y in middle.min(y2)..=middle.max(y2) {
                self.corr(at((x2, y)));
            }
        }
    }

    /// A square of corridor, one time in fifty a hidden one.
    // C: extralev.c corr
    fn corr(&mut self, c: Coord) {
        let hidden = self.rn2(50) == 0;
        let tile = if hidden { Tile::SecretCorr } else { Tile::Corr };
        self.level.set_tile(c, tile);
    }

    /// The ghost of the last who fell here, asleep, with the things of a hero of Rogue.
    // C: extralev.c makerogueghost
    pub fn makerogueghost(&mut self, events: &mut Vec<GameEvent>) {
        if self.level.nroom == 0 {
            return; // Should never happen
        }
        let croom = self.rn2(self.level.nroom as u32) as usize;
        let croom = self.level.rooms[croom];
        let x = self.somex(&croom);
        let c = at((x, self.somey(&croom)));
        let species = self.species_index(Pm::GHOST);
        let Some(ghost) = self.makemon(species, Some(c), MmFlags::NONE, events) else {
            return;
        };
        self.arena.actors[ghost].mon.msleeping = true;
        let name = self.roguename();
        self.christen_monst(ghost, name);
        if self.rn2(4) != 0 {
            let food = self.mksobj_at(K::FOOD_RATION, c, false, false);
            let quan = self.rnd(7);
            self.ghost_pile(food, quan);
        }
        if self.rn2(2) != 0 {
            let mace = self.mksobj_at(K::MACE, c, false, false);
            let spe = self.rnd(3) as i8;
            self.ghost_thing(mace, spe);
        } else {
            let sword = self.mksobj_at(K::TWO_HANDED_SWORD, c, false, false);
            let spe = self.rnd(5) as i8 - 2;
            self.ghost_thing(sword, spe);
        }
        let bow = self.mksobj_at(K::BOW, c, false, false);
        self.ghost_thing(bow, 1);
        let arrows = self.mksobj_at(K::ARROW, c, false, false);
        let quan = self.rn1(10, 25) as u32;
        self.ghost_pile(arrows, quan);
        self.ghost_thing(arrows, 0);
        if self.rn2(2) != 0 {
            let mail = self.mksobj_at(K::RING_MAIL, c, false, false);
            let spe = self.rn2(3) as i8;
            self.ghost_mail(mail, spe);
        } else {
            let mail = self.mksobj_at(K::PLATE_MAIL, c, false, false);
            let spe = self.rnd(5) as i8 - 2;
            self.ghost_mail(mail, spe);
        }
        if self.rn2(2) != 0 {
            let amulet = self.mksobj_at(K::FAKE_AMULET_OF_YENDOR, c, true, false);
            self.arena.items[amulet].obj.known = true;
        }
    }

    // C: part of `makerogueghost` (extralev.c)
    fn ghost_pile(&mut self, obj: ItemId, quan: u32) {
        self.arena.items[obj].quantity = quan;
        self.arena.items[obj].weight = self.weight(obj);
    }

    /// A thing of the ghost's: with `spe`, and cursed three times in four.
    // C: part of `makerogueghost` (extralev.c)
    fn ghost_thing(&mut self, obj: ItemId, spe: i8) {
        self.arena.items[obj].enchantment = spe;
        if self.rn2(4) != 0 {
            self.curse(obj);
        }
    }

    // C: part of `makerogueghost` (extralev.c)
    fn ghost_mail(&mut self, obj: ItemId, spe: i8) {
        if self.rn2(3) == 0 {
            self.arena.items[obj].proofed = true;
        }
        self.ghost_thing(obj, spe);
    }

    /// The few types of trap of the Rogue level.
    // C: mklev.c traptype_roguelvl
    pub fn traptype_roguelvl(&mut self) -> TrapType {
        match self.rn2(7) {
            1 => TrapType::Arrow,
            2 => TrapType::Dart,
            3 => TrapType::TrapDoor,
            4 => TrapType::Pit,
            5 => TrapType::SleepingGas,
            6 => TrapType::Rust,
            _ => TrapType::BearTrap,
        }
    }

    /// C `Is_rogue_level(&u.uz)`.
    // C: dungeon.h Is_rogue_level
    pub(crate) fn is_rogue_level(&self) -> bool {
        match self.made_dungeon() {
            Some(d) => d.is_level(self.u_uz(), d.topology.rogue_level),
            None => self.current_branch == BranchId::RogueLevel,
        }
    }
}
