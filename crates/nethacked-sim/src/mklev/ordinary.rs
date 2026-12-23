//! What `makelevel` puts in each ordinary room (mklev.c `fill_ordinary_room`).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_dungeon::room::rtype::{OROOM, THEMEROOM};
use nethacked_dungeon::room::{FILL_NORMAL, MAXNROFROOMS};
use nethacked_dungeon::Room;
use nethacked_types::{BranchId, Buc, Coord, ItemClass, Tile, TrapType};

use crate::actions::equipment::resolve_item_def;
use crate::events::GameEvent;
use crate::mkobj::CorpstatFlags;
use crate::mon_types::MmFlags;
use crate::u_init::spell_level;
use crate::world::SimulationWorld;

/// C `MARK` (engrave.h).
const MARK: i32 = 4;

/// C `supply_items[]` (mklev.c:1052).
const SUPPLY_ITEMS: [K; 9] = [
    K::POT_EXTRA_HEALING,
    K::POT_SPEED,
    K::POT_GAIN_ENERGY,
    K::SCR_ENCHANT_WEAPON,
    K::SCR_ENCHANT_ARMOR,
    K::SCR_CONFUSE_MONSTER,
    K::SCR_SCARE_MONSTER,
    K::WAN_DIGGING,
    K::SPE_HEALING,
];

/// C `extra_classes[]` (mklev.c:1093); `None` is `SPBOOK_no_NOVEL`.
const EXTRA_CLASSES: [Option<ItemClass>; 10] = [
    Some(ItemClass::Food),
    Some(ItemClass::Weapon),
    Some(ItemClass::Armor),
    Some(ItemClass::Gem),
    Some(ItemClass::Scroll),
    Some(ItemClass::Potion),
    Some(ItemClass::Ring),
    None,
    None,
    None,
];

impl SimulationWorld {
    /// C `fill_ordinary_room(croom, bonus_items)`: the sleeper, the gold and the objects of
    /// an ordinary room, its subrooms first; `bonus_items` in the one room of the level that
    /// gets the bonus item.
    // C: mklev.c fill_ordinary_room
    pub fn fill_ordinary_room(
        &mut self,
        croom: usize,
        bonus_items: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(room) = self.svr_room(croom).copied() else {
            return;
        };
        if room.rtype != OROOM && room.rtype != THEMEROOM {
            return;
        }
        for &sub in &room.sbrooms[..room.nsubrooms.max(0) as usize] {
            self.fill_ordinary_room(MAXNROFROOMS + 1 + sub as usize, false, events);
        }
        if room.needfill != FILL_NORMAL {
            return;
        }
        self.room_sleeper(&room, events);
        self.room_traps_and_gold(croom, &room, events);
        if !self.is_rogue_level() {
            self.room_furniture(croom, &room);
            let supplied = bonus_items && self.bonus_item(&room);
            self.room_box_and_graffiti(&room, supplied);
        }
        self.room_objects(&room);
    }

    /// The sleeping monster of the room (mklev.c:973-979); a giant spider has its web.
    // C: mklev.c fill_ordinary_room
    fn room_sleeper(&mut self, room: &Room, events: &mut Vec<GameEvent>) {
        if !self.hero_has_amulet() && self.rn2(3) != 0 {
            return;
        }
        let Some(pos) = self.somexyspace(room) else {
            return;
        };
        let tmonst = self.makemon(None, Some(pos), MmFlags::NOGRP, events);
        let spider = tmonst.and_then(|m| self.mdat(m)?.id) == Some(Pm::GIANT_SPIDER);
        if spider && !self.occupied(pos) {
            self.maketrap(pos, TrapType::Web, events);
        }
    }

    /// The traps and the gold (mklev.c:981-987).
    // C: mklev.c fill_ordinary_room
    fn room_traps_and_gold(&mut self, croom: usize, room: &Room, events: &mut Vec<GameEvent>) {
        let x = match 8 - self.level_difficulty_here() / 6 {
            x if x <= 1 => 2,
            x => x as u32,
        };
        let mut trycnt = 0;
        while self.rn2(x) == 0 && trycnt < 999 {
            trycnt += 1;
            self.mktrap(0, 0, Some(croom), None, events);
        }
        if self.rn2(3) == 0 {
            if let Some(pos) = self.somexyspace(room) {
                self.mkgold(0, pos);
            }
        }
    }

    /// The room's furniture and its statue (mklev.c:990-1006).
    // C: mklev.c fill_ordinary_room
    fn room_furniture(&mut self, croom: usize, room: &Room) {
        if self.rn2(10) == 0 {
            self.mkfount(Some(croom));
        }
        if self.rn2(60) == 0 {
            self.mksink(croom);
        }
        if self.rn2(60) == 0 {
            self.mkaltar(croom);
        }
        if self.rn2((80 - self.cur_depth() * 2).max(2) as u32) == 0 {
            self.mkgrave(Some(croom));
        }
        if self.rn2(20) == 0 {
            if let Some(pos) = self.somexyspace(room) {
                let init = CorpstatFlags { init: true, spe: 0 };
                self.mkcorpstat(K::STATUE, None, None, Some(pos), init);
            }
        }
    }

    /// The bonus item of the level (mklev.c:1028-1129): food on the level of the Mines'
    /// stairs, or often a supply chest above the Oracle. True when it made the chest.
    // C: mklev.c fill_ordinary_room
    fn bonus_item(&mut self, room: &Room) -> bool {
        let Some(pos) = self.somexyspace(room) else {
            return false;
        };
        let in_mines = self.current_branch == BranchId::GnomishMines;
        if self.Is_branchlev(self.u_uz()) == Some(BranchId::GnomishMines) && !in_mines {
            let food = if self.rn2(5) < 3 {
                K::FOOD_RATION
            } else if self.rn2(2) != 0 {
                K::CRAM_RATION
            } else {
                K::LEMBAS_WAFER
            };
            self.mksobj_at(food, pos, true, false);
            return false;
        }
        let (uz, oracle) = (self.u_uz(), self.oracle_or_first_place());
        let above_oracle = uz.dnum == oracle.dnum && uz.dlevel < oracle.dlevel && self.rn2(3) != 0;
        if above_oracle {
            self.supply_chest(pos);
        }
        above_oracle
    }

    /// The supply chest: at least one item for an early hero that is not cursed, and often
    /// one more of any use.
    // C: mklev.c fill_ordinary_room
    fn supply_chest(&mut self, pos: Coord) {
        let kind = match self.rn2(3) {
            0 => K::LARGE_BOX,
            _ => K::CHEST,
        };
        let chest = self.mksobj_at(kind, pos, false, false);
        self.arena.items[chest].locked = self.rn2(6) != 0;
        let mut tryct = 0;
        loop {
            // 50% this is a potion of healing
            let otyp = if self.rn2(2) != 0 {
                K::POT_HEALING
            } else {
                SUPPLY_ITEMS[self.rn2(SUPPLY_ITEMS.len() as u32) as usize]
            };
            let otmp = self.mksobj(otyp, true, false);
            if otyp == K::POT_HEALING && self.rn2(2) != 0 {
                self.arena.items[otmp].quantity = 2;
                self.set_own_weight(otmp);
            }
            let cursed = self.arena.items[otmp].buc == Buc::Cursed;
            self.add_to_container(chest, otmp);
            tryct += 1;
            if tryct == 50 {
                break; // impossible("couldn't generate supply chest item")
            }
            if !cursed && self.rn2(5) != 0 {
                break;
            }
        }
        // avoid tools because chests don't fit into other chests
        if self.rn2(3) != 0 {
            let otmp = self.extra_supply();
            self.add_to_container(chest, otmp);
        }
        self.set_own_weight(chest);
    }

    /// The random item of a supply chest: of spellbooks, the lowest of a few.
    // C: mklev.c fill_ordinary_room
    fn extra_supply(&mut self) -> ItemId {
        let oclass = EXTRA_CLASSES[self.rn2(EXTRA_CLASSES.len() as u32) as usize];
        if oclass.is_some() {
            return self.mkobj(oclass, false);
        }
        let place = self.birthplace();
        let mut otmp = self.mkobj_no_novel(false, place);
        let maxpass = if self.cur_depth() > 2 { 2 } else { 3 };
        for _ in 0..maxpass {
            let otmp2 = self.mkobj_no_novel(false, place);
            if self.oc_level(otmp) <= self.oc_level(otmp2) {
                self.dealloc_obj(otmp2);
            } else {
                self.dealloc_obj(otmp);
                otmp = otmp2;
            }
        }
        otmp
    }

    /// C `objects[obj->otyp].oc_level` of a spellbook.
    fn oc_level(&self, book: ItemId) -> u32 {
        resolve_item_def(&self.arena.items[book], &self.ruleset).map_or(0, spell_level)
    }

    /// The large box or chest of the room, unless it has the supply chest, and its graffiti
    /// (mklev.c:1137-1155).
    // C: mklev.c fill_ordinary_room
    fn room_box_and_graffiti(&mut self, room: &Room, skip_chests: bool) {
        let boxes = (self.level.nroom * 5 / 2) as u32;
        if !skip_chests && self.rn2(boxes) == 0 {
            if let Some(pos) = self.somexyspace(room) {
                let kind = match self.rn2(3) {
                    0 => K::CHEST,
                    _ => K::LARGE_BOX,
                };
                self.mksobj_at(kind, pos, true, false);
            }
        }
        let graffiti = self.rn2(27 + 3 * self.cur_depth().unsigned_abs()) == 0;
        if graffiti && self.made_dungeon().is_some() {
            self.graffiti(room);
        }
    }

    /// The Oracle's level; its first place (dungeon.lua:71) in a world with no dungeon.
    fn oracle_or_first_place(&self) -> nethacked_arena::DLevel {
        match self.made_dungeon() {
            Some(_) => self.dungeon.topology.oracle_level,
            None => nethacked_arena::DLevel { dnum: 0, dlevel: 5 },
        }
    }

    /// The room's graffiti, on its floor (mklev.c:1143-1155).
    // C: mklev.c fill_ordinary_room
    fn graffiti(&mut self, room: &Room) {
        let (mesg, pristine) = self.random_engraving();
        let (pos, on_floor) = loop {
            let (_, pos) = self.somexyspace_last(room);
            let on_floor = matches!(self.level.get_tile(pos), Tile::Room);
            if on_floor || self.rn2(40) != 0 {
                break (pos, on_floor);
            }
        };
        if on_floor {
            self.make_engr_at(pos, &mesg, pristine, 0, MARK);
        }
    }

    /// The random objects of the room (mklev.c:1158-1170): one time in three one, then more.
    // C: mklev.c fill_ordinary_room
    fn room_objects(&mut self, room: &Room) {
        if self.rn2(3) != 0 {
            return;
        }
        let Some(pos) = self.somexyspace(room) else {
            return;
        };
        self.mkobj_at(None, pos, true);
        let mut trycnt = 0;
        while self.rn2(5) == 0 {
            trycnt += 1;
            if trycnt > 100 {
                break; // impossible("trycnt overflow4")
            }
            if let Some(pos) = self.somexyspace(room) {
                self.mkobj_at(None, pos, true);
            }
        }
    }
}
