//! The goods of a new shop (shknam.c `stock_room`, `mkshobj_at`, `mkveggy_at`, `shkveg`).

use nethacked_data::monster_tables::{ShopClass, ShopItem};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::{BOOKSHOP, SCROLLSHOP, SHOPBASE};
use nethacked_dungeon::room::{Room, ROOMOFFSET};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DoorState, Tile};

use crate::events::GameEvent;
use crate::mklev::DUST;
use crate::mkobj::species::TinForce;
use crate::mon_types::MmFlags;
use crate::pets::is_room;
use crate::world::SimulationWorld;

/// A shop that sells the tribute's novel ("rare books", "second-hand bookstore").
fn sells_novels(rtype: i8) -> bool {
    matches!(rtype, SCROLLSHOP | BOOKSHOP)
}

impl SimulationWorld {
    /// C `shkveg()`: a type of vegetarian food, by chance.
    // C: shknam.c shkveg
    fn shkveg(&mut self) -> K {
        let foods = self.objects.indices().filter_map(|i| {
            let k = i.kind().filter(|&k| self.veggy_item(None, Some(k)))?;
            Some((k, i32::from(self.oc_prob_at(i))))
        });
        let ok: Vec<(K, i32)> = foods.collect();
        let maxprob: i32 = ok.iter().map(|(_, prob)| prob).sum();
        assert!(maxprob >= 1, "shkveg no veggy objects");
        let mut prob = self.rnd(maxprob as u32) as i32;
        let picked = ok.iter().find(|(_, oc_prob)| {
            prob -= oc_prob;
            prob <= 0
        });
        picked.expect("a chance within their sum").0
    }

    /// C `mkveggy_at(sx, sy)`: a random item for a health food store.
    // C: shknam.c mkveggy_at
    fn mkveggy_at(&mut self, at: Coord) {
        let otyp = self.shkveg();
        let obj = self.mksobj_at(otyp, at, true, true);
        if self.otyp(obj) == Some(K::TIN) {
            self.set_tin_variety(obj, TinForce::Healthy);
        }
    }

    /// C `mkshobj_at(shp, sx, sy, mkspecl)`: an object for a square of shop type `shop`, or
    /// deeper down a mimic; a bookstore's special spot has a novel.
    // C: shknam.c mkshobj_at
    fn mkshobj_at(&mut self, shop: usize, at: Coord, mkspecl: bool, events: &mut Vec<GameEvent>) {
        // 3.6 tribute
        if mkspecl && sells_novels(SHOPBASE + shop as i8) {
            self.mksobj_at(K::SPE_NOVEL, at, false, false);
            return;
        }
        if (self.rn2(100) as i32) < self.cur_depth() && self.m_at(at).is_none() {
            let mimic = self.mkclass('m', Default::default());
            let made = mimic.and_then(|p| self.makemon(Some(p), Some(at), MmFlags::NONE, events));
            if made.is_some() {
                return;
            }
        }
        match self.get_shop_item(shop) {
            ShopItem::Class(ShopClass::Vegetarian) => self.mkveggy_at(at),
            ShopItem::Object(otyp) => {
                self.mksobj_at(otyp, at, true, true);
            }
            ShopItem::Class(class) => {
                let class = match class {
                    ShopClass::Class(class) => Some(class),
                    _ => None,
                };
                self.mkobj_at(class, at, true);
            }
        }
    }

    /// C `svc.context.tribute.bookstock`: a bookstore of this game has had its novel. C keeps
    /// it in the context; here the rooms tell it, as a shop's `orig_rtype` stays when its
    /// keeper is gone.
    fn bookstock(&self, idx: usize) -> bool {
        let here = self.level.rooms.iter().take(idx).map(|r| r.rtype);
        let stored = self.stored_levels.iter();
        let kept = stored.flat_map(|(_, l)| l.level.rooms.iter().map(|r| r.orig_rtype));
        here.chain(kept).any(sells_novels)
    }

    /// C `stock_room_goodpos(sroom, rmno, sh, sx, sy)`: a floor square of the shop that is
    /// not in the row nearest its door.
    // C: shknam.c stock_room_goodpos
    fn stock_room_goodpos(&self, sroom: &Room, rmno: u8, door: Coord, at: Coord) -> bool {
        let by_door = if sroom.irregular {
            self.level.sq(at).edge
                || self.level.roomno(at) != rmno
                || at.x.abs_diff(door.x).max(at.y.abs_diff(door.y)) <= 1
        } else {
            (at.x == sroom.x1 + 1 && door.x + 1 == at.x)
                || (at.x + 1 == sroom.x2 && door.x == at.x + 1)
                || (at.y == sroom.y1 + 1 && door.y + 1 == at.y)
                || (at.y + 1 == sroom.y2 && door.y == at.y + 1)
        };
        // only generate items on solid floor squares
        !by_door && is_room(self.level.get_tile(at))
    }

    /// C `stock_room(shp_indx, sroom)`: the new shop in room `sroom`, of type `shp_indx`,
    /// gets its keeper, its door and its goods.
    // C: shknam.c stock_room
    pub fn stock_room(&mut self, shp_indx: i32, sroom: usize, events: &mut Vec<GameEvent>) {
        let shop = shp_indx as usize;
        // first, try to place a shopkeeper in the room
        let Some(sh) = self.shkinit(shop, sroom, events) else {
            return;
        };
        let Some(room) = self.svr_room(sroom).copied() else {
            return;
        };
        self.shop_door(self.level.doors[room.fdoor as usize]);
        let rmno = sroom as u8 + ROOMOFFSET;
        let door = self.level.doors[sh];
        let good = |w: &Self, at: Coord| w.stock_room_goodpos(&room, rmno, door, at);
        let squares: Vec<Coord> = (room.x1 + 1..room.x2)
            .flat_map(|x| (room.y1 + 1..room.y2).map(move |y| Coord::new_unchecked(x, y)))
            .collect();
        // C's tribute.enabled is always set. Out of the number of spots where we're actually
        // going to put stuff, randomly single out one in particular.
        let count = squares.iter().filter(|&&c| good(self, c)).count() as u32;
        let specialspot = match self.bookstock(sroom) {
            true => 0,
            false => self.rnd(count),
        };
        let mut stockcount = 0;
        for at in squares {
            if good(self, at) {
                stockcount += 1;
                self.mkshobj_at(shop, at, stockcount == specialspot, events);
            }
        }
        // hack for Orcus's level: it's a ghost town, get rid of shopkeepers
        if self.at_level(self.dungeon.topology.orcus_level) {
            if let Some(shkp) = self.shop_keeper(rmno) {
                self.mongone(shkp, events);
            }
        }
        self.level.flags.has_shop = true;
    }

    /// `stock_room`'s door: no doorway without a door, and no trapped door, in a shop; before
    /// a locked one the notice "Closed for inventory".
    // C: shknam.c stock_room
    fn shop_door(&mut self, at: Coord) {
        match *self.level.get_tile(at) {
            Tile::Door {
                state: DoorState::NoDoor,
                ..
            } => self.set_shop_door(at, DoorState::Open),
            Tile::SecretDoor { .. } => self.cvt_sdoor_to_door(at),
            _ => {}
        }
        if let Tile::Door { trapped: true, .. } = self.level.get_tile(at) {
            self.set_shop_door(at, DoorState::Locked);
        }
        let locked = Tile::Door {
            state: DoorState::Locked,
            trapped: false,
        };
        if *self.level.get_tile(at) != locked {
            return;
        }
        let inside = |dx: isize, dy: isize| {
            let c = Coord::new(at.x.wrapping_add_signed(dx), at.y.wrapping_add_signed(dy));
            c.is_some_and(|c| self.inside_shop(c) != 0)
        };
        let away = |ahead: bool, behind: bool| match (ahead, behind) {
            (true, _) => -1,
            (false, true) => 1,
            _ => 0,
        };
        let dx: isize = away(inside(1, 0), inside(-1, 0));
        let dy: isize = away(inside(0, 1), inside(0, -1));
        let out = Coord::new_unchecked(at.x.wrapping_add_signed(dx), at.y.wrapping_add_signed(dy));
        let notice = Messages::closed_for_inventory(self.locale);
        self.make_engr_at(out, notice, "", 0, DUST);
        if !matches!(self.level.get_tile(out), Tile::Corr | Tile::Room) {
            // before the dungeon is made: of the levels made with a shop, only the town
            let special = self.level.flags.has_town || self.Is_special(self.u_uz()).is_some();
            let floor = special || !self.in_rooms(out, 0).is_empty();
            let tile = if floor { Tile::Room } else { Tile::Corr };
            self.level.set_tile(out, tile);
        }
    }

    fn set_shop_door(&mut self, at: Coord, state: DoorState) {
        let trapped = false;
        self.level.set_tile(at, Tile::Door { state, trapped });
    }
}
