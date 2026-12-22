//! The fountains, sinks, altars and graves of a new level's rooms (C mklev.c).

use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::OROOM;
use nethacked_dungeon::Room;
use nethacked_types::{Alignment, Coord, Tile};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `find_okay_roompos(croom, crd)`: a place in the room that nothing
    /// takes, not by a door.
    // C: mklev.c find_okay_roompos
    pub(crate) fn find_okay_roompos(&mut self, croom: &Room) -> Option<Coord> {
        for _ in 0..200 {
            let crd = self.somexyspace(croom)?;
            if !self.occupied(crd) && !self.bydoor(crd.x as i32, crd.y as i32) {
                return Some(crd);
            }
        }
        None
    }

    /// C `mkfount(croom)`: a fountain, one time in seven a blessed one.
    // C: mklev.c mkfount
    pub fn mkfount(&mut self, croom: Option<usize>) {
        let Some(room) = croom.and_then(|c| self.svr_room(c)).copied() else {
            return;
        };
        let Some(m) = self.find_okay_roompos(&room) else {
            return;
        };
        let fountain = |blessed| Tile::Fountain {
            looted: false,
            warned: false,
            blessed,
        };
        if !self.set_levltyp(m, fountain(false)) {
            return;
        }
        if self.rn2(7) == 0 {
            self.level.set_tile(m, fountain(true));
        }
        // set_levltyp has counted it already; so does C
        let count = &mut self.level.flags.nfountains;
        *count = count.saturating_add(1);
    }

    /// C `mksink(croom)`.
    // C: mklev.c mksink
    pub fn mksink(&mut self, croom: usize) {
        let Some(room) = self.svr_room(croom).copied() else {
            return;
        };
        let Some(m) = self.find_okay_roompos(&room) else {
            return;
        };
        let sink = Tile::Sink {
            pudding: false,
            dishwasher: false,
            ring: false,
        };
        if self.set_levltyp(m, sink) {
            let count = &mut self.level.flags.nsinks;
            *count = count.saturating_add(1);
        }
    }

    /// C `mkaltar(croom)`: an altar of a random alignment in an ordinary room.
    // C: mklev.c mkaltar
    pub fn mkaltar(&mut self, croom: usize) {
        let ordinary = self.svr_room(croom).copied().filter(|r| r.rtype == OROOM);
        let Some(m) = ordinary.and_then(|room| self.find_okay_roompos(&room)) else {
            return;
        };
        let altar = |align| Tile::Altar { align };
        if !self.set_levltyp(m, altar(Alignment::Neutral)) {
            return;
        }
        // -1 - A_CHAOTIC, 0 - A_NEUTRAL, 1 - A_LAWFUL
        let al = match self.rn2(3) {
            0 => Alignment::Chaotic,
            1 => Alignment::Neutral,
            _ => Alignment::Lawful,
        };
        self.level.set_tile(m, altar(al));
    }

    /// C `mkgrave(croom)`: a grave in an ordinary room, often with something
    /// buried in it, one time in ten with a bell.
    // C: mklev.c mkgrave
    pub fn mkgrave(&mut self, croom: Option<usize>) {
        let dobell = self.rn2(10) == 0;
        let room = croom.and_then(|c| self.svr_room(c)).copied();
        let ordinary = room.filter(|r| r.rtype == OROOM);
        let Some(m) = ordinary.and_then(|room| self.find_okay_roompos(&room)) else {
            return;
        };
        self.make_grave(m, dobell.then_some("Saved by the bell!"));
        // possibly fill it with objects
        if self.rn2(3) == 0 {
            let gold = self.mksobj(K::GOLD_PIECE, true, false);
            let (base, lvl) = (self.rnd(20), self.level_difficulty_here() as u32);
            self.arena.items[gold].quantity = base + lvl * self.rnd(5);
            self.set_own_weight(gold);
            self.bury_at(gold, m);
        }
        for _ in 0..self.rn2(5) {
            let otmp = self.mkobj(None, true);
            self.curse(otmp);
            self.bury_at(otmp, m);
        }
        // leave a bell, in case we accidentally buried someone alive
        if dobell {
            self.mksobj_at(K::BELL, m, true, false);
        }
    }
}
