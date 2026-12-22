//! A new shopkeeper (shknam.c `good_shopdoor`, `shkinit`).

use nethacked_arena::{ActorId, Eshk, MCoord};
use nethacked_data::shop_tables::{SHKGENERAL, SHKRINGS, SHKTOOLS, SHKWANDS};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_types::Coord;

use super::names::{shknms, Names};
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::isok;
use crate::monmove::traps::ALL_TRAPS;
use crate::mtravel::RLOC_NOMSG;
use crate::world::SimulationWorld;

/// A square as the monster's extension keeps it.
fn mcoord(c: Coord) -> MCoord {
    MCoord {
        x: c.x as i16,
        y: c.y as i16,
    }
}

impl SimulationWorld {
    /// C `good_shopdoor(sroom, &sx, &sy)`: the first door of room `idx` good for a shop's
    /// entrance, as an index of the level's doors, and the square just inside it.
    // C: shknam.c good_shopdoor
    fn good_shopdoor(&self, idx: usize) -> Option<(usize, Coord)> {
        let sroom = self.svr_room(idx)?;
        let rmno = idx as u8 + ROOMOFFSET;
        let (first, count) = (sroom.fdoor as usize, sroom.doorct.max(0) as usize);
        (first..first + count).find_map(|di| {
            let door = *self.level.doors.get(di)?;
            let (x, y) = (door.x as i32, door.y as i32);
            // check that the shopkeeper placement is sane
            let inside = if sroom.irregular {
                let near = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
                let mut near = near.into_iter().filter_map(|(x, y)| isok(x, y));
                near.find(|&c| !self.level.sq(c).edge && self.level.roomno(c) == rmno)
            } else if door.x == sroom.x1 {
                isok(x + 1, y)
            } else if door.x == sroom.x2 {
                isok(x - 1, y)
            } else if door.y == sroom.y1 {
                isok(x, y + 1)
            } else if door.y == sroom.y2 {
                isok(x, y - 1)
            } else {
                None
            };
            inside.map(|c| (di, c))
        })
    }

    /// C `shkinit(shp, sroom)`: the shopkeeper of shop type `shop` stands inside the door of
    /// room `idx`, with his money and his name. The index of his door, `None` without a good
    /// one.
    // not modelled: wizard mode's "Where is shopdoor?" lines (M8)
    // C: shknam.c shkinit
    pub(super) fn shkinit(
        &mut self,
        shop: usize,
        idx: usize,
        events: &mut Vec<GameEvent>,
    ) -> Option<usize> {
        let (sh, at) = self.good_shopdoor(idx)?;
        if let Some(other) = self.m_at(at) {
            self.rloc(other, RLOC_NOMSG, events); // insurance
        }
        // now initialize the shopkeeper monster structure
        let pm = self.species_index(M::SHOPKEEPER)?;
        let shk = self.makemon(Some(pm), Some(at), MmFlags::ESHK, events)?;
        let mut eshk = Eshk::neweshk(self.arena.actors[shk].mon.m_id); // MM_ESHK allocates this
        eshk.shoproom = (idx as u8 + ROOMOFFSET) as i8;
        eshk.shoptype = self.svr_room(idx).map_or(0, |r| i32::from(r.rtype));
        eshk.shoplevel = self.u_uz();
        eshk.shd = mcoord(self.level.doors[sh]);
        eshk.shk = mcoord(at);
        let m = &mut self.arena.actors[shk];
        (m.mon.isshk, m.is_peaceful) = (true, true);
        m.mon.eshk = Some(eshk);
        self.set_malign(shk);
        self.arena.actors[shk].mon.msleeping = false;
        self.mon_learns_ttyp(shk, ALL_TRAPS); // we know all the traps already
        if let Some(room) = self.svr_room_mut(idx) {
            room.resident = Some(shk);
        }
        let capital = 1000 + 30 * self.rnd(100);
        self.mkmonmoney(shk, capital, events);
        let names = shknms(shop);
        self.shk_things(shk, names, events);
        self.nameshk(shk, names);
        Some(sh)
    }

    /// `shkinit`'s things for the trade: a jeweler's touchstone, a scroll of charging.
    // C: shknam.c shkinit
    fn shk_things(&mut self, shk: ActorId, names: Names, events: &mut Vec<GameEvent>) {
        if names == SHKRINGS {
            self.mongets(shk, K::TOUCHSTONE, events);
        }
        if names == SHKTOOLS
            || names == SHKWANDS
            || (names == SHKRINGS && self.rn2(2) != 0)
            || (names == SHKGENERAL && self.rn2(5) != 0)
        {
            self.mongets(shk, K::SCR_CHARGING, events);
        }
    }
}
