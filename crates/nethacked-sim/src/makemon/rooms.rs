//! The monsters a new level is made with (C mklev.c `fill_ordinary_room`,
//! mkroom.c `somexyspace`, sp_lev.c `create_monster`).

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_dungeon::{Room, RoomType};
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The species a quest names (`get_role_quest_config`, C role.c
    /// `urole[]`), also for its nemesis's death in combat.
    pub(crate) fn species_named(&self, name: &str) -> Option<Mndx> {
        let def = self.ruleset.monster(name)?;
        self.ruleset
            .monsters
            .iter()
            .position(|d| d.id == def.id && d.name == def.name)
    }

    /// The engine's own population of a level with no rooms of C: a monster
    /// in the middle of every room but the first, by turns the second and the
    /// first of `by_turns` (the scripts of these levels are M6).
    pub(crate) fn inhabit_rooms(&mut self, by_turns: [M; 2], events: &mut Vec<GameEvent>) {
        let centers: Vec<Coord> = self.level.rooms.iter().map(|r| r.center()).collect();
        for (i, &center) in centers.iter().enumerate().skip(1) {
            self.create_species(by_turns[i % 2], center, events);
        }
    }

    /// The monster of every ordinary room of the level, the first part of C
    /// `fill_ordinary_room` (mklev.c:973-979): in one room of three, in all
    /// with the Amulet. Shops and temples have their own.
    // not modelled: the web of a giant spider (mklev.c:976-978, M6)
    // C: mklev.c fill_ordinary_room
    pub(crate) fn fill_rooms_with_monsters(&mut self, events: &mut Vec<GameEvent>) {
        let rooms = self.level.rooms.clone();
        for room in rooms.iter().filter(|r| r.room_type == RoomType::Normal) {
            if !self.hero_has_amulet() && self.rn2(3) != 0 {
                continue;
            }
            if let Some(at) = self.somexyspace(room) {
                self.makemon(None, Some(at), MmFlags::NOGRP, events);
            }
        }
    }

    /// C `somexyspace(croom, c)`: a free spot of the room by chance, with no
    /// trap, stairs or other furniture; `None` after 101 bad ones.
    // not modelled: rooms that are not rectangles, and rooms in rooms (M6)
    // C: mkroom.c somexyspace, somexy
    pub(crate) fn somexyspace(&mut self, room: &Room) -> Option<Coord> {
        let (lx, hx) = (room.x1 + 1, room.x2 - 1);
        let (ly, hy) = (room.y1 + 1, room.y2 - 1);
        for _ in 0..=100 {
            let x = self.rn1((hx - lx + 1) as u32, lx as i32) as usize;
            let y = self.rn1((hy - ly + 1) as u32, ly as i32) as usize;
            let c = Coord::new_unchecked(x, y);
            let occupied = self.level.traps.contains_key(&c);
            let tile = self.level.get_tile(c);
            if !occupied && (matches!(tile, Tile::Room | Tile::Corr) || tile.is_ice()) {
                return Some(c);
            }
        }
        None
    }

    /// C `create_monster(m, croom)` (sp_lev.c): a `species` that a level's
    /// script puts at `at`, or next to it when the square is taken. The
    /// engine's layouts name the middle of a room, which may also be rock or
    /// hold the stairs.
    // not modelled: what a script says of it: asleep, its name, its things (M6)
    // C: sp_lev.c create_monster
    pub(crate) fn create_monster(
        &mut self,
        species: Mndx,
        at: Coord,
        mmflags: MmFlags,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let _ = self.mk_roamer(0, 0, at, false, events); // sp_lev.c:1984
        let rules = Arc::clone(&self.ruleset);
        let stairs = [self.level.stairs_up, self.level.stairs_down];
        let free = self.level.is_passable(at) && !stairs.contains(&at);
        let at = if free && self.mon_at(at).is_none() {
            at
        } else {
            self.enexto(at, &rules.monsters[species])?
        };
        self.makemon(Some(species), Some(at), mmflags, events)
    }

    /// [`Self::create_monster`] of a species of C.
    pub(crate) fn create_species(
        &mut self,
        species: M,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let species = self.species_index(species)?;
        self.create_monster(species, at, MmFlags::NONE, events)
    }

    /// The peaceful shopkeeper of a shop (C shknam.c `shkinit`).
    // not modelled: C `eshk`, the shopkeeper's name and gold (M5c)
    pub(crate) fn create_shopkeeper(
        &mut self,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let species = self.species_index(M::SHOPKEEPER)?;
        let shk = self.create_monster(species, at, MmFlags::ESHK, events)?;
        let m = &mut self.arena.actors[shk];
        (m.mon.isshk, m.is_peaceful, m.mon.msleeping) = (true, true, false);
        m.mon.eshk = Some(nethacked_arena::Eshk::neweshk(m.mon.m_id)); // C: shknam.c neweshk
        self.set_malign(shk);
        Some(shk)
    }

    /// The peaceful priest of a temple (C priest.c `priestini`).
    // not modelled: C `epri`, the god and the temple of a priest (M5c), and
    // the high priest in the sanctum, whom the engine makes an ordinary one
    pub(crate) fn create_priest(
        &mut self,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let species = self.species_index(M::ALIGNED_CLERIC)?;
        let priest = self.create_monster(species, at, MmFlags::EPRI, events)?;
        let m = &mut self.arena.actors[priest];
        (m.mon.ispriest, m.is_peaceful, m.mon.msleeping) = (true, true, false);
        m.mon.epri = Some(nethacked_arena::Epri::newepri(m.mon.m_id)); // C: priest.c newepri
        self.set_malign(priest);
        Some(priest)
    }
}
