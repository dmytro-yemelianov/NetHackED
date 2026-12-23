//! C `mklev.c`'s niches: `make_niches`, `makeniche`, `place_niche`, `makevtele` and
//! `cardinal_nextto_room`.

use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::OROOM;
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_types::{Coord, Direction, Tile, TrapType};

use super::corridor::at;
use super::make::DUST;
use super::topology::is_furniture;
use crate::events::GameEvent;
use crate::makemon::ClassPick;
use crate::mkobj::CorpstatFlags;
use crate::trap::pits::is_hole;
use crate::world::SimulationWorld;

/// C `trap_engravings[]` (mklev.c:728): what is written in the dust before a niche's trap.
fn trap_engraving(trap: TrapType) -> Option<&'static str> {
    match trap {
        TrapType::TrapDoor => Some("Vlad was here"),
        TrapType::Teleport | TrapType::LevelTeleport => Some("ad aerarium"),
        _ => None,
    }
}

impl SimulationWorld {
    /// C `make_niches()`: a few niches, deep down one with a level teleporter and one with a
    /// trap door.
    // C: mklev.c make_niches
    pub(super) fn make_niches(&mut self, events: &mut Vec<GameEvent>) {
        let nroom = self.level.rooms.len() as u32;
        let ct = self.rnd((nroom >> 1) + 1);
        let dep = self.cur_depth();
        let mut ltptr = !self.level.no_teleport && dep > 15;
        let mut vamp = dep > 5 && dep < 25;
        for _ in 0..ct {
            let trap = if ltptr && self.rn2(6) == 0 {
                ltptr = false;
                Some(TrapType::LevelTeleport)
            } else if vamp && self.rn2(6) == 0 {
                vamp = false;
                Some(TrapType::TrapDoor)
            } else {
                None
            };
            self.makeniche(trap, events);
        }
    }

    /// C `makevtele()`: the niche whose teleporter leads into the vault.
    // C: mklev.c makevtele
    pub(super) fn makevtele(&mut self, events: &mut Vec<GameEvent>) {
        self.makeniche(Some(TrapType::Teleport), events);
    }

    /// C `makeniche(trap_type)`: in eight tries, a niche above or below an ordinary room: a
    /// secret corridor square behind a secret door, with `trap` in it, or a corridor square
    /// behind a door, or now and then one shut off that holds a scroll of teleportation.
    // C: mklev.c makeniche
    fn makeniche(&mut self, trap: Option<TrapType>, events: &mut Vec<GameEvent>) {
        for _ in 0..8 {
            let aroom = self.rn2(self.level.rooms.len() as u32) as usize;
            let room = self.level.rooms[aroom];
            if room.rtype != OROOM {
                continue;
            }
            if room.doorct == 1 && self.rn2(5) != 0 {
                continue;
            }
            let Some((dy, xx, yy)) = self.place_niche(aroom) else {
                continue;
            };
            let niche = at(xx, yy + dy);
            if trap.is_some() || self.rn2(4) == 0 {
                self.level.set_tile(niche, Tile::SecretCorr);
                if let Some(trap) = trap {
                    self.niche_trap(trap, (xx, yy, dy), events);
                }
                self.dosdoor(at(xx, yy), aroom, true, events);
            } else {
                self.level.set_tile(niche, Tile::Corr);
                if self.rn2(7) != 0 {
                    let sdoor = self.rn2(5) != 0;
                    self.dosdoor(at(xx, yy), aroom, sdoor, events);
                } else {
                    self.niche_loot(at(xx, yy), niche);
                }
            }
            return;
        }
    }

    /// `makeniche`'s trap in the niche at `(xx, yy + dy)`, and its words in the dust of the
    /// room at `(xx, yy - dy)`.
    // C: mklev.c makeniche
    fn niche_trap(
        &mut self,
        trap: TrapType,
        (xx, yy, dy): (i32, i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let trap = match is_hole(trap) && !self.can_fall_thru() {
            true => TrapType::RockFall,
            false => trap,
        };
        let niche = at(xx, yy + dy);

        if !self.maketrap(niche, trap, events) {
            return;
        }
        if let Some(t) = self.level.traps.get_mut(&niche) {
            t.once = trap != TrapType::RockFall;
        }
        if let Some(text) = trap_engraving(trap) {
            let words = at(xx, yy - dy);
            self.make_engr_at(words, text, "", 0, DUST);
            events.extend(self.wipe_engr_at(words, 5, false));
        }
    }

    /// `makeniche`'s niche with no door: now and then behind iron bars with a dead
    /// adventurer, and a scroll of teleportation where teleporting works.
    // C: mklev.c makeniche
    fn niche_loot(&mut self, wall: Coord, niche: Coord) {
        if self.rn2(5) == 0
            && matches!(
                self.level.get_tile(wall),
                Tile::Wall { .. } | Tile::DrawbridgeWall
            )
        {
            self.set_levltyp(wall, Tile::IronBars);
            if self.rn2(3) != 0 {
                let ptr = self.mkclass('@', ClassPick::default());
                // C passes TRUE for the flags, which is CORPSTAT_FEMALE, not CORPSTAT_INIT
                let init = self.made_dungeon().is_none();
                let flags = CorpstatFlags {
                    init,
                    spe: i8::from(!init),
                };
                self.mkcorpstat(K::CORPSE, None, ptr, Some(niche), flags);
            }
        }
        if !self.level.no_teleport {
            self.mksobj_at(K::SCR_TELEPORTATION, niche, true, false);
        }
        if self.rn2(3) == 0 {
            self.mkobj_at(None, niche, true);
        }
    }

    /// C `place_niche(aroom, &dy, &xx, &yy)`: a place for a door in the wall above or below
    /// room `aroom`, with rock beyond and the room's floor within.
    // C: mklev.c place_niche
    fn place_niche(&mut self, aroom: usize) -> Option<(i32, i32, i32)> {
        let (dy, dir) = match self.rn2(2) != 0 {
            true => (1, Direction::South),
            false => (-1, Direction::North),
        };
        let (xx, yy) = self.finddpos(dir, aroom)?;
        let beyond = crate::monmove::isok(xx, yy + dy).is_some() && self.is_stone(xx, yy + dy);
        let within = crate::monmove::isok(xx, yy - dy)
            .is_some_and(|c| !self.is_pool(c) && !is_furniture(self.level.get_tile(c)));
        (beyond && within && self.cardinal_nextto_room(aroom, xx, yy)).then_some((dy, xx, yy))
    }

    /// C `cardinal_nextto_room(aroom, x, y)`: a square of room `aroom`'s floor is next to
    /// `(x, y)`, not diagonally.
    // C: mklev.c cardinal_nextto_room
    fn cardinal_nextto_room(&self, aroom: usize, x: i32, y: i32) -> bool {
        let rmno = aroom as i32 + i32::from(ROOMOFFSET);
        [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| {
            crate::monmove::isok(x + dx, y + dy).is_some_and(|c| {
                let sq = self.level.sq(c);
                !sq.edge && i32::from(sq.roomno) == rmno
            })
        })
    }
}
