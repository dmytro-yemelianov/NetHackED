//! `makelevel`'s vault, its special room and the filling of its rooms (mklev.c:1316-1418),
//! with `sp_lev.c`'s `fill_special_room` and `mkroom.c`'s `antholemon`.

use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_dungeon::room::rtype::*;
use nethacked_dungeon::room::{FILL_NONE, FILL_NORMAL, MAXNROFROOMS};
use nethacked_dungeon::Room;
use nethacked_types::{BranchId, Coord};

use super::create::{RoomArea, RoomSpec};
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

/// C `ROOM_IS_FILLABLE(croom)` (mklev.c:928).
fn room_is_fillable(room: &Room) -> bool {
    (room.rtype == OROOM || room.rtype == THEMEROOM) && room.needfill == FILL_NORMAL
}

impl SimulationWorld {
    /// `makelevel`'s vault (mklev.c:1316-1342), where `makerooms` kept a place for one, or
    /// else in a rectangle still free; true when it made one.
    // C: mklev.c makelevel
    pub(super) fn make_vault(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.move_ctx.vault_x == -1 {
            return false; // C do_vault()
        }
        let mut a = RoomArea {
            lowx: i32::from(self.move_ctx.vault_x),
            ddx: 1,
            lowy: i32::from(self.move_ctx.vault_y),
            ddy: 1,
        };
        if !self.check_vault(&mut a) {
            if self.rnd_rect().is_none() || !self.create_room(RoomSpec::VAULT) {
                return false;
            }
            a.lowx = i32::from(self.move_ctx.vault_x);
            a.lowy = i32::from(self.move_ctx.vault_y);
            if !self.check_vault(&mut a) {
                return false;
            }
        }
        let (vx, vy) = (a.lowx, a.lowy);
        self.add_room((vx, vy, vx + a.ddx, vy + a.ddy), true, VAULT, false);
        self.level.flags.has_vault = true;
        let idx = self.level.rooms.len() - 1;
        self.level.rooms[idx].needfill = FILL_NORMAL;
        self.fill_special_room(idx, events);
        self.mk_knox_portal(Coord::new_unchecked(
            (vx + a.ddx) as usize,
            (vy + a.ddy) as usize,
        ));
        if !self.level.no_teleport && self.rn2(3) == 0 {
            self.makevtele(events);
        }
        true
    }

    /// C `mk_knox_portal(x, y)`: on a level with no branch, Fort Ludios's portal in the vault
    /// a third of the time, below depth 10 and above Medusa.
    // C: mklev.c mk_knox_portal
    pub(crate) fn mk_knox_portal(&mut self, at: Coord) {
        let uz = self.u_uz();
        let on_branch = self.Is_branchlev(uz).is_some();
        let Some(mut br) = self.dungeon_branch("Fort Ludios").copied() else {
            // the engine's own Dungeons end above depth 10: the draw alone
            if !on_branch {
                let _ = self.rn2(3);
            }
            return;
        };
        let (top, n_dgns) = (self.dungeon.topology, self.dungeon.dungeons.len());
        let at_end1 = top.knox_level == br.end1;
        // disallow Knox branch on a level with one branch already
        if !at_end1 && on_branch {
            return;
        }
        let source = if at_end1 { &mut br.end2 } else { &mut br.end1 };
        // Already set or 2/3 chance of deferring until a later level.
        if (source.dnum as usize) < n_dgns || self.rn2(3) != 0 {
            return;
        }
        let u_depth = self.depth(uz);
        let fit = uz.dnum == top.oracle_level.dnum // in main dungeon
            && !self.at_dgn_entrance("The Quest")
            && u_depth > 10
            && u_depth < self.depth(top.medusa_level);
        if !fit {
            return;
        }
        // Adjust source to be current level and re-insert branch.
        *source = uz;
        self.insert_branch(br, true);
        self.place_branch(Some(BranchId::FortLudios), at);
    }

    /// C `check_room(&gv.vault_x, &w, &gv.vault_y, &h, TRUE)`, which moves the vault's corner.
    // C: sp_lev.c check_room
    fn check_vault(&mut self, a: &mut RoomArea) -> bool {
        let ok = self.check_room(a, true);
        self.move_ctx.vault_x = a.lowx as i16;
        self.move_ctx.vault_y = a.lowy as i16;
        ok
    }

    /// `makelevel`'s special room of the level (mklev.c:1347-1375), deeper down of more kinds,
    /// each made by `do_mkroom`.
    // not modelled: wizard mode's SHOPTYPE (M8)
    // C: mklev.c makelevel
    pub(super) fn mk_special_room(
        &mut self,
        u_depth: i32,
        room_threshold: usize,
        events: &mut Vec<GameEvent>,
    ) {
        let gone = |w: &Self, pm: Pm| w.species_index(pm).is_some_and(|m| w.is_gone(m));
        let nroom = self.level.rooms.len();
        let one_in = |w: &mut Self, depth: i32, n: u32| u_depth > depth && w.rn2(n) == 0;
        let medusa = self
            .made_dungeon()
            .map(|d| d.depth(d.topology.medusa_level));
        let above_medusa = medusa.is_none_or(|medusa| u_depth < medusa);
        let shop = u_depth > 1 && above_medusa && nroom >= room_threshold;
        let kind = if shop && self.rn2(u_depth as u32) < 3 {
            SHOPBASE
        } else if one_in(self, 4, 6) {
            COURT
        } else if one_in(self, 5, 8) && !gone(self, Pm::LEPRECHAUN) {
            LEPREHALL
        } else if one_in(self, 6, 7) {
            ZOO
        } else if one_in(self, 8, 5) {
            TEMPLE
        } else if one_in(self, 9, 5) && !gone(self, Pm::KILLER_BEE) {
            BEEHIVE
        } else if one_in(self, 11, 6) {
            MORGUE
        } else if one_in(self, 12, 8) && self.antholemon().is_some() {
            ANTHOLE
        } else if one_in(self, 14, 4) && !gone(self, Pm::SOLDIER) {
            BARRACKS
        } else if one_in(self, 15, 6) {
            SWAMP
        } else if one_in(self, 16, 8) && !gone(self, Pm::COCKATRICE) {
            COCKNEST
        } else {
            return;
        };
        self.do_mkroom(i32::from(kind), events);
    }

    /// C `antholemon()`: the ants of an anthole, the same on a level, none when all three
    /// kinds are gone.
    // C: mkroom.c antholemon
    pub(crate) fn antholemon(&self) -> Option<Mndx> {
        // C's ubirthday, which the engine has not: its own number of a game is the seed
        let indx = (self.seed % 3) as i32 + self.level_difficulty_here();
        let kinds = [Pm::SOLDIER_ANT, Pm::FIRE_ANT, Pm::GIANT_ANT];
        let pick = |t: i32| self.species_index(kinds[(indx + t).rem_euclid(3) as usize]);
        let mut trycnt = 0;
        let mut mtyp = pick(trycnt);
        while trycnt + 1 < 3 && mtyp.is_none_or(|m| self.is_gone(m)) {
            trycnt += 1;
            mtyp = pick(trycnt);
        }
        mtyp.filter(|&m| !self.is_gone(m))
    }

    /// `makelevel`'s filling of every room (mklev.c:1392-1412): one fillable room by chance
    /// gets the bonus items.
    // C: mklev.c makelevel
    pub(super) fn fill_rooms(&mut self, events: &mut Vec<GameEvent>) {
        let count = self
            .level
            .rooms
            .iter()
            .filter(|r| room_is_fillable(r))
            .count();
        let mut countdown = match count {
            0 => -1,
            n => self.rn2(n as u32) as i32,
        };
        for croom in 0..self.level.rooms.len() {
            let fillable = room_is_fillable(&self.level.rooms[croom]);
            self.fill_ordinary_room(croom, fillable && countdown == 0, events);
            if fillable {
                countdown -= 1;
            }
        }
    }

    /// C `fill_special_room(croom)`: a special room's stock (a shop's, a vault's gold) and the
    /// level's flag of its kind; its subrooms first.
    // C: sp_lev.c fill_special_room
    pub fn fill_special_room(&mut self, croom: usize, events: &mut Vec<GameEvent>) {
        let Some(room) = self.svr_room(croom).copied() else {
            return;
        };
        for &sub in &room.sbrooms[..room.nsubrooms.max(0) as usize] {
            self.fill_special_room(MAXNROFROOMS + 1 + sub as usize, events);
        }
        if room.rtype == OROOM || room.rtype == THEMEROOM || room.needfill == FILL_NONE {
            return;
        }
        if room.needfill == FILL_NORMAL {
            if room.rtype >= SHOPBASE {
                self.stock_room(i32::from(room.rtype - SHOPBASE), croom, events);
                self.level.flags.has_shop = true;
                return;
            }
            match room.rtype {
                VAULT => self.vault_gold(&room),
                COURT | ZOO | BEEHIVE | ANTHOLE | COCKNEST | LEPREHALL | MORGUE | BARRACKS => {
                    self.fill_zoo(croom, events);
                }
                _ => {}
            }
        }
        let flags = &mut self.level.flags;
        match room.rtype {
            VAULT => flags.has_vault = true,
            ZOO => flags.has_zoo = true,
            COURT => flags.has_court = true,
            MORGUE => flags.has_morgue = true,
            BEEHIVE => flags.has_beehive = true,
            BARRACKS => flags.has_barracks = true,
            TEMPLE => flags.has_temple = true,
            SWAMP => flags.has_swamp = true,
            _ => {}
        }
    }

    /// `fill_special_room`'s gold of a vault: a heap on each square, more deeper down.
    // C: sp_lev.c fill_special_room
    fn vault_gold(&mut self, room: &Room) {
        let per = self.cur_depth().unsigned_abs() * 100;
        for x in room.x1 + 1..room.x2 {
            for y in room.y1 + 1..room.y2 {
                let amount = self.rn1(per, 51);
                self.mkgold(amount as u32, Coord::new_unchecked(x, y));
            }
        }
    }
}
