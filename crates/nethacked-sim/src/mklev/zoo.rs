//! C `mkroom.c`: the rooms full of monsters, the swamps and the undead.

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_core::peace::A_NONE;
use nethacked_data::ItemKindId as K;
use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_dungeon::room::rtype::*;
use nethacked_dungeon::room::{FILL_NORMAL, ROOMOFFSET};
use nethacked_dungeon::Room;
use nethacked_types::{Coord, ItemClass, Tile};

use crate::events::GameEvent;
use crate::makemon::ClassPick;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::props::effects::dist2;
use crate::vault::typ;
use crate::world::SimulationWorld;

/// C `squadprob`: the soldiers of a barracks and their chances.
// C: mkroom.c squadprob
const SQUADPROB: [(Pm, i32); 4] = [
    (Pm::SOLDIER, 80),
    (Pm::SERGEANT, 15),
    (Pm::LIEUTENANT, 4),
    (Pm::CAPTAIN, 1),
];

/// `fill_zoo`'s locals that its steps share.
struct Zoo {
    room: Room,
    /// C `rmno`: the room's number on its squares.
    rmno: i32,
    /// C `tx`, `ty`: the throne, or the queen bee.
    special: Coord,
    /// C `goldlim`: the gold still to lie in a zoo or a hall.
    goldlim: i32,
}

/// The squares of the room's floor, by columns.
fn floor_of(room: &Room) -> impl Iterator<Item = Coord> {
    let (ys, y2) = (room.y1 + 1, room.y2);
    (room.x1 + 1..room.x2).flat_map(move |x| (ys..y2).map(move |y| Coord::new_unchecked(x, y)))
}

impl SimulationWorld {
    /// C `fill_zoo(sroom)`: the monsters of a court, zoo, hive, morgue, barracks, hall, nest
    /// or anthole, and what lies among them. `sroom` is an index of `svr.rooms`, a subroom's
    /// too. Like C's it does not look at `needfill`.
    // C: mkroom.c fill_zoo
    pub fn fill_zoo(&mut self, sroom: usize, events: &mut Vec<GameEvent>) {
        let Some(room) = self.svr_room(sroom).copied() else {
            return;
        };
        let mut zoo = Zoo {
            room,
            rmno: sroom as i32 + i32::from(ROOMOFFSET),
            special: Coord::new_unchecked(0, 0),
            goldlim: 0,
        };
        match room.rtype {
            COURT => {
                zoo.special = self.throne_place(&room);
                self.mk_zoo_thronemon(zoo.special, events);
            }
            BEEHIVE => zoo.special = self.queen_place(&zoo),
            ZOO | LEPREHALL => zoo.goldlim = 500 * self.level_difficulty_here(),
            _ => {}
        }
        for at in floor_of(&room) {
            if self.zoo_square(&zoo, at) {
                self.zoo_monster(&zoo, at, events);
                self.zoo_things(&mut zoo, at);
            }
        }
        if room.rtype == COURT {
            self.royal_coffers(&zoo);
        }
        let flags = &mut self.level.flags;
        match room.rtype {
            COURT => flags.has_court = true,
            BARRACKS => flags.has_barracks = true,
            ZOO => flags.has_zoo = true,
            MORGUE => flags.has_morgue = true,
            SWAMP => flags.has_swamp = true,
            BEEHIVE => flags.has_beehive = true,
            _ => {}
        }
    }

    /// `fill_zoo`'s place of the throne: where the level's file has one, else a free square.
    // C: mkroom.c fill_zoo
    fn throne_place(&mut self, room: &Room) -> Coord {
        if self.level.flags.is_maze_lev {
            let throne = |at: &Coord| matches!(self.level.get_tile(*at), Tile::Throne { .. });
            if let Some(at) = floor_of(room).find(throne) {
                return at;
            }
        }
        let mut at = self.somexyspace_last(room).1;
        for _ in 1..100 {
            // don't place throne on top of stairs
            if !self.occupied(at) {
                break;
            }
            at = self.somexyspace_last(room).1;
        }
        at
    }

    /// `fill_zoo`'s place of the queen bee: the middle of the room, or by chance where the
    /// middle of an irregular one is not its own.
    // C: mkroom.c fill_zoo
    fn queen_place(&mut self, zoo: &Zoo) -> Coord {
        let r = &zoo.room;
        let mid = |lo: usize, hi: usize| lo + (hi - lo).div_ceil(2);
        let at = Coord::new_unchecked(mid(r.x1 + 1, r.x2 - 1), mid(r.y1 + 1, r.y2 - 1));
        if r.irregular && !self.of_room(zoo, at) {
            return self.somexyspace_last(r).1;
        }
        at
    }

    /// The square is of the irregular room, and not of its edge.
    fn of_room(&self, zoo: &Zoo, at: Coord) -> bool {
        let sq = self.level.sq(at);
        i32::from(sq.roomno) == zoo.rmno && !sq.edge
    }

    /// Whether `fill_zoo` puts anything on the square: not beside the room's first door, not
    /// on a wall, and not on a throne that is there already.
    // C: mkroom.c fill_zoo
    fn zoo_square(&self, zoo: &Zoo, at: Coord) -> bool {
        let r = &zoo.room;
        let door = (r.doorct != 0).then(|| self.level.doors[r.fdoor as usize]);
        let tile = self.level.get_tile(at);
        if r.irregular {
            if !self.of_room(zoo, at) || door.is_some_and(|d| at.chebyshev_distance(d) <= 1) {
                return false;
            }
        } else {
            let by_door = |d: Coord| {
                (at.x == r.x1 + 1 && d.x == at.x - 1)
                    || (at.x == r.x2 - 1 && d.x == at.x + 1)
                    || (at.y == r.y1 + 1 && d.y == at.y - 1)
                    || (at.y == r.y2 - 1 && d.y == at.y + 1)
            };
            // C SPACE_POS(typ): typ > DOOR
            if typ::typ_of(tile).0 <= typ::DOOR || door.is_some_and(by_door) {
                return false;
            }
        }
        // don't place monster on explicitly placed throne
        !(r.rtype == COURT && matches!(tile, Tile::Throne { .. }))
    }

    /// `fill_zoo`'s sleeper of one square.
    // C: mkroom.c fill_zoo
    fn zoo_monster(&mut self, zoo: &Zoo, at: Coord, events: &mut Vec<GameEvent>) {
        let kind = zoo.room.rtype;
        let ptr = match kind {
            COURT => self.courtmon(),
            BARRACKS => self.squadmon(),
            MORGUE => self.morguemon(),
            BEEHIVE if at == zoo.special => self.species_index(Pm::QUEEN_BEE),
            BEEHIVE => self.species_index(Pm::KILLER_BEE),
            LEPREHALL => self.species_index(Pm::LEPRECHAUN),
            COCKNEST => self.species_index(Pm::COCKATRICE),
            ANTHOLE => self.antholemon(),
            _ => None,
        };
        let flags = MmFlags::ASLEEP | MmFlags::NOGRP;
        if let Some(mon) = self.makemon(ptr, Some(at), flags, events) {
            self.arena.actors[mon].mon.msleeping = true;
            if kind == COURT && self.arena.actors[mon].is_peaceful {
                self.make_hostile(mon);
            }
        }
    }

    /// `fill_zoo`'s things of one square.
    // C: mkroom.c fill_zoo
    fn zoo_things(&mut self, zoo: &mut Zoo, at: Coord) {
        match zoo.room.rtype {
            ZOO | LEPREHALL => self.zoo_gold(zoo, at),
            MORGUE => {
                if self.rn2(5) == 0 {
                    self.mk_tt_object(K::CORPSE, at);
                }
                // lots of treasure buried with dead
                if self.rn2(10) == 0 {
                    self.box_or_chest(at);
                }
                if self.rn2(5) == 0 {
                    self.make_grave(at, None);
                }
            }
            BEEHIVE if self.rn2(3) == 0 => {
                self.mksobj_at(K::LUMP_OF_ROYAL_JELLY, at, true, false);
            }
            // the payroll and some loot
            BARRACKS if self.rn2(20) == 0 => self.box_or_chest(at),
            COCKNEST if self.rn2(3) == 0 => {
                let sobj = self.mk_tt_object(K::STATUE, at);
                for _ in 0..self.rn2(5) {
                    let obj = self.mkobj(None, false);
                    self.add_to_container(sobj, obj);
                }
                self.set_own_weight(sobj);
            }
            ANTHOLE if self.rn2(3) == 0 => {
                self.mkobj_at(Some(ItemClass::Food), at, false);
            }
            _ => {}
        }
    }

    /// `fill_zoo`'s gold of one square: more the farther it lies from the door, while the
    /// room's limit lasts.
    // C: mkroom.c fill_zoo
    fn zoo_gold(&mut self, zoo: &mut Zoo, at: Coord) {
        let mut i = zoo.goldlim;
        if zoo.room.doorct != 0 {
            let distval = dist2(at, self.level.doors[zoo.room.fdoor as usize]) as i32;
            i = distval * distval;
        }
        if i >= zoo.goldlim {
            i = 5 * self.level_difficulty_here();
        }
        zoo.goldlim -= i;
        let amount = self.rn1(i as u32, 10);
        self.mkgold(amount as u32, at);
    }

    /// `mksobj_at((rn2(3)) ? LARGE_BOX : CHEST, sx, sy, TRUE, FALSE)`.
    // C: mkroom.c fill_zoo
    fn box_or_chest(&mut self, at: Coord) {
        let otyp = match self.rn2(3) {
            0 => K::CHEST,
            _ => K::LARGE_BOX,
        };
        self.mksobj_at(otyp, at, true, false);
    }

    /// `fill_zoo`'s throne of a court, and its chest of gold.
    // C: mkroom.c fill_zoo
    fn royal_coffers(&mut self, zoo: &Zoo) {
        let throne = Tile::Throne { looted: false };
        self.level.set_tile(zoo.special, throne);
        let (_, mm) = self.somexyspace_last(&zoo.room);
        let gold = self.mksobj(K::GOLD_PIECE, true, false);
        let quan = self.rn1(50 * self.level_difficulty_here() as u32, 10);
        self.arena.items[gold].quantity = quan as u32;
        self.set_own_weight(gold);
        // the royal coffers
        let chest = self.mksobj_at(K::CHEST, mm, true, false);
        self.add_to_container(chest, gold);
        self.set_own_weight(chest);
        self.arena.items[chest].enchantment = 2; // so it can be found later
    }

    /// C `mk_zoo_thronemon(x, y)`: the ruler of a court, asleep, with a mace.
    // C: mkroom.c mk_zoo_thronemon
    fn mk_zoo_thronemon(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let pm = match self.rnd(self.level_difficulty_here() as u32) {
            10.. => Pm::OGRE_TYRANT,
            6..=9 => Pm::ELVEN_MONARCH,
            3..=5 => Pm::DWARF_RULER,
            _ => Pm::GNOME_RULER,
        };
        let ptr = self.species_index(pm);
        if let Some(mon) = self.makemon(ptr, Some(at), MmFlags::NONE, events) {
            self.arena.actors[mon].mon.msleeping = true;
            self.make_hostile(mon);
            // Give him a sceptre to pound in judgment
            self.mongets(mon, K::MACE, events);
        }
    }

    /// `mon->mpeaceful = 0; set_malign(mon);`.
    pub(crate) fn make_hostile(&mut self, mon: ActorId) {
        self.arena.actors[mon].is_peaceful = false;
        self.set_malign(mon);
    }

    /// C `mkzoo(type)`: a room without a use becomes one of the type `rtype`;
    /// `fill_special_room` stocks it at the end of `makelevel`.
    // C: mkroom.c mkzoo
    #[allow(clippy::ptr_arg)] // the shape of the other makers of a room
    pub fn mkzoo(&mut self, rtype: i8, _events: &mut Vec<GameEvent>) {
        if let Some(sroom) = self.pick_room(false) {
            let room = &mut self.level.rooms[sroom];
            (room.rtype, room.needfill) = (rtype, FILL_NORMAL);
        }
    }

    /// C `mkswamp()`: up to five rooms turn into swamps.
    // C: mkroom.c mkswamp
    pub fn mkswamp(&mut self, events: &mut Vec<GameEvent>) {
        let mut eelct = 0;
        for _ in 0..5 {
            let sroom = self.rn2(self.level.nroom as u32) as usize;
            let room = self.level.rooms[sroom];
            if room.rtype != OROOM || self.has_upstairs(sroom) || self.has_dnstairs(sroom) {
                continue;
            }
            let rmno = sroom as i32 + i32::from(ROOMOFFSET);
            // satisfied; make a swamp
            self.level.rooms[sroom].rtype = SWAMP;
            for at in floor_of(&room) {
                let floor = typ::is_room(typ::typ_of(self.level.get_tile(at)).0);
                if floor && i32::from(self.level.sq(at).roomno) == rmno {
                    self.swamp_square(at, &mut eelct, events);
                }
            }
            self.level.flags.has_swamp = true;
        }
    }

    /// `mkswamp`'s work on one square with nothing on it: a pool with an eel now and then, or
    /// a fungus.
    // C: mkroom.c mkswamp
    fn swamp_square(&mut self, at: Coord, eelct: &mut u32, events: &mut Vec<GameEvent>) {
        let taken = !self.arena.items_at_floor(at).is_empty()
            || self.mon_at(at).is_some()
            || self.trap_at(at).is_some();
        if taken || self.nexttodoor(at) {
            return;
        }
        if (at.x + at.y) % 2 != 0 {
            self.level.remove_engraving(at);
            self.level.set_tile(at, Tile::Pool);
            if *eelct == 0 || self.rn2(4) == 0 {
                // mkclass() won't do, as we might get kraken
                let pm = if self.rn2(5) != 0 {
                    Pm::GIANT_EEL
                } else if self.rn2(2) != 0 {
                    Pm::PIRANHA
                } else {
                    Pm::ELECTRIC_EEL
                };
                let ptr = self.species_index(pm);
                self.makemon(ptr, Some(at), MmFlags::NONE, events);
                *eelct += 1;
            }
        } else if self.rn2(4) == 0 {
            // swamps tend to be moldy
            let ptr = self.mkclass('F', ClassPick::default());
            self.makemon(ptr, Some(at), MmFlags::NONE, events);
        }
    }

    /// C `mkundead(mm, revive_corpses, mm_flags)`: a swarm of undead around `mm`; a corpse
    /// where one would stand gets up instead when `revive_corpses`.
    // C: mkroom.c mkundead
    pub fn mkundead(
        &mut self,
        mm: Coord,
        revive_corpses: bool,
        mm_flags: MmFlags,
        events: &mut Vec<GameEvent>,
    ) {
        let rules = Arc::clone(&self.ruleset);
        let cnt = (self.level_difficulty_here() + 1) / 10 + self.rnd(5) as i32;
        for _ in 0..cnt {
            let Some(mdat) = self.morguemon() else {
                continue;
            };
            let Some(cc) = self.enexto(mm, &rules.monsters[mdat]) else {
                continue;
            };
            let corpse = revive_corpses
                .then(|| self.sobj_here(K::CORPSE, cc))
                .flatten();
            if corpse.is_none_or(|otmp| self.revive(otmp, false, events).is_none()) {
                self.makemon(Some(mdat), Some(cc), mm_flags, events);
            }
        }
        self.level.flags.graveyard = true; // reduced chance for undead corpse
    }

    /// C `morguemon()`: who lies in a morgue, deeper down now and then a demon or a vampire.
    // C: mkroom.c morguemon
    fn morguemon(&mut self) -> Option<Mndx> {
        let i = self.rn2(100);
        let hd = self.rn2(self.level_difficulty_here() as u32);
        if hd > 10 && i < 10 {
            if self.inhell() || self.in_endgame() {
                return self.mkclass('&', ClassPick::default());
            }
            let ndemon_res = self.ndemon(A_NONE);
            if ndemon_res.is_some() {
                return ndemon_res;
            }
            // else do what? As is, it will drop to ghost/wraith/zombie
        }
        if hd > 8 && i > 85 {
            return self.mkclass('V', ClassPick::default());
        }
        match i {
            0..=19 => self.species_index(Pm::GHOST),
            20..=39 => self.species_index(Pm::WRAITH),
            _ => self.mkclass('Z', ClassPick::default()),
        }
    }

    /// C `squadmon()`: a soldier type, none when it is gone.
    // C: mkroom.c squadmon
    fn squadmon(&mut self) -> Option<Mndx> {
        let sel_prob = self.rnd((80 + self.level_difficulty_here()) as u32) as i32;
        let mut cpro = 0;
        let gotone = SQUADPROB.into_iter().find(|&(_, prob)| {
            cpro += prob;
            cpro > sel_prob
        });
        let (pm, _) = match gotone {
            Some(found) => found,
            None => SQUADPROB[self.rn2(SQUADPROB.len() as u32) as usize],
        };
        self.species_index(pm).filter(|&m| !self.is_gone(m))
    }
}
