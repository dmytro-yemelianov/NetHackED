//! The shop questions of shk.c (card H0): whose shop a square is in, who
//! keeps it, what is on a bill; invent.c's counts of a container's objects.
//! A shop is C's room (`roomno`, `edge`); its keeper, the room's `resident`
//! and his ESHK. An object is unpaid as the engine's ledger says (B1's bill).

mod names;

pub(crate) use names::without_prefix;
mod rooms;
mod watch;

use nethacked_arena::{ActorId, Eshk, ItemId, ItemLocation};
use nethacked_dungeon::room::{rtype::SHOPBASE, NO_ROOM, ROOMOFFSET};
use nethacked_types::{Coord, ItemClass, COLNO, ROWNO};

use rooms::has_room;
pub(crate) use rooms::{cstr, on_level, ANY_SHOP};

use crate::world::SimulationWorld;

/// Where the walk of `next_shkp` goes on after `shkp`: C's `shkp->nmon`.
pub(super) fn after(chain: &[ActorId], shkp: ActorId) -> &[ActorId] {
    let at = chain.iter().position(|&m| m == shkp);
    at.map_or(&[], |at| &chain[at + 1..])
}

impl SimulationWorld {
    /// C `ESHK(mon)`.
    pub(crate) fn eshk(&self, mon: ActorId) -> Option<&Eshk> {
        self.arena.actors.get(mon)?.mon.eshk.as_deref()
    }

    /// C `ANGRY(shkp)` (shk.c:55): not peaceful.
    pub(super) fn shk_angry(&self, shkp: ActorId) -> bool {
        !self.arena.actors[shkp].is_peaceful
    }

    /// C `next_shkp(shkp, withbill)`: the first living shopkeeper of `chain`
    /// (C's `shkp` and the monsters after it), one with a bill if
    /// `withbill`. An angry one without his surcharge is riled.
    // C: shk.c next_shkp
    pub fn next_shkp(&mut self, chain: &[ActorId], withbill: bool) -> Option<ActorId> {
        let shkp = chain.iter().copied().find(|&m| {
            let billct = self.eshk(m).map_or(0, Eshk::billct);
            !self.deadmonster(m) && self.arena.actors[m].mon.isshk && (billct > 0 || !withbill)
        })?;
        if self.shk_angry(shkp) && !self.eshk(shkp).is_some_and(|e| e.surcharge) {
            self.rile_shk(shkp);
        }
        Some(shkp)
    }

    /// C `inside_shop(x, y)`: the shop's room number when `c` is strictly
    /// inside a shop (not on its wall or door), else `NO_ROOM`.
    // C: shk.c inside_shop
    pub fn inside_shop(&self, c: Coord) -> u8 {
        let sq = self.level.sq(c);
        let rno = sq.roomno;
        if rno < ROOMOFFSET || sq.edge || !self.is_shop_room(usize::from(rno - ROOMOFFSET)) {
            return NO_ROOM;
        }
        rno
    }

    /// C `inhishop(shkp)`: the shopkeeper is on his shop's level, in his shop
    /// or on its boundary.
    // C: shk.c inhishop
    pub fn inhishop(&self, shkp: ActorId) -> bool {
        let Some(eshkp) = self.eshk(shkp) else {
            return false;
        };
        if !on_level(&eshkp.shoplevel, &self.u_uz()) {
            return false;
        }
        let shkrooms = self.in_rooms(self.arena.actors[shkp].coord, SHOPBASE);
        has_room(&shkrooms, eshkp.shoproom as u8)
    }

    /// C `shop_keeper(rmno)`: the resident of room `rmno` (a room number,
    /// index plus `ROOMOFFSET`), riled if he is angry without his surcharge.
    // C: shk.c shop_keeper
    pub fn shop_keeper(&mut self, rmno: u8) -> Option<ActorId> {
        let shkp = if rmno >= ROOMOFFSET {
            self.svr_room(usize::from(rmno - ROOMOFFSET))
                .and_then(|r| r.resident)
        } else {
            None
        };
        let shkp = shkp.filter(|&m| self.arena.actors.get(m).is_some())?;
        let Some(eshk) = self.eshk(shkp) else {
            // impossible("%s? (rmno=%d, rtype=%d, mnum=%d, \"%s\")"): a
            // resident who is not a shopkeeper, or one without his ESHK
            return None;
        };
        if self.shk_angry(shkp) && !eshk.surcharge {
            self.rile_shk(shkp);
        }
        Some(shkp)
    }

    /// C `find_objowner(obj, x, y)`: the shopkeeper who owns `obj` at `c`:
    /// one whose bill has it, else the keeper of the first shop there. A
    /// used-up object (C `OBJ_ONBILL`) asks every bill.
    // C: shk.c find_objowner
    pub fn find_objowner(&mut self, obj: ItemId, c: Coord) -> Option<ActorId> {
        let mut deflt_shkp = None;
        if self.level.billobjs.contains(&obj) {
            // used up item; bill obj coordinates are useless and so are x,y
            let fmon = self.fmon();
            let mut chain: &[ActorId] = &fmon;
            while let Some(shkp) = self.next_shkp(chain, true) {
                if self.onshopbill(obj, Some(shkp), true) {
                    return Some(shkp);
                }
                chain = after(chain, shkp);
            }
        } else {
            for rno in self.in_rooms(c, SHOPBASE) {
                if let Some(shkp) = self.shop_keeper(rno) {
                    if self.onshopbill(obj, Some(shkp), true) {
                        return Some(shkp);
                    }
                    deflt_shkp = deflt_shkp.or(Some(shkp));
                }
            }
        }
        deflt_shkp
    }

    /// C `tended_shop(sroom)`: room `sroom`'s resident is in his shop.
    // C: shk.c tended_shop
    pub fn tended_shop(&self, sroom: usize) -> bool {
        let mtmp = self.svr_room(sroom).and_then(|r| r.resident);
        mtmp.is_some_and(|m| self.inhishop(m))
    }

    /// C `noisy_shop(sroom)`: a noise in room `sroom` wakes those near its
    /// keeper when he is in it.
    // C: shk.c noisy_shop
    pub fn noisy_shop(&mut self, sroom: usize, events: &mut Vec<crate::events::GameEvent>) {
        let mtmp = self.svr_room(sroom).and_then(|r| r.resident);
        if let Some(m) = mtmp.filter(|&m| self.inhishop(m)) {
            let at = self.arena.actors[m].coord;
            self.wake_nearto(at, 11 * 11, events);
        }
    }

    /// C `onbill(obj, shkp, silent)`: the index of `obj`'s entry on `shkp`'s
    /// bill.
    // C: shk.c onbill
    pub fn onbill(&self, obj: ItemId, shkp: Option<ActorId>, silent: bool) -> Option<usize> {
        if let Some(eshk) = shkp.and_then(|m| self.eshk(m)) {
            let o_id = self.arena.items[obj].obj.o_id;
            if let Some(bp) = eshk.bill.iter().position(|b| b.bo_id == o_id) {
                // impossible("onbill: paid obj on bill?") when it is paid
                return Some(bp);
            }
        }
        // impossible("onbill: unpaid obj %s?") when it is unpaid and not silent
        let _ = silent;
        None
    }

    /// C `onshopbill(obj, shkp, silent)`: `obj` is on `shkp`'s bill.
    // C: shk.c onshopbill
    pub fn onshopbill(&self, obj: ItemId, shkp: Option<ActorId>, silent: bool) -> bool {
        self.onbill(obj, shkp, silent).is_some()
    }

    /// C `angry_shk_exists()`: some shopkeeper of the level is angry.
    // C: shk.c angry_shk_exists
    pub fn angry_shk_exists(&mut self) -> bool {
        let fmon = self.fmon();
        let mut chain: &[ActorId] = &fmon;
        while let Some(shkp) = self.next_shkp(chain, false) {
            if self.shk_angry(shkp) {
                return true;
            }
            chain = after(chain, shkp);
        }
        false
    }

    /// C `rile_shk(shkp)`: he is angry, and once a third more is on every
    /// price of his bill (his surcharge).
    // C: shk.c rile_shk
    pub fn rile_shk(&mut self, shkp: ActorId) {
        let m = &mut self.arena.actors[shkp];
        m.is_peaceful = false; // make angry
        let Some(eshk) = m.mon.eshk.as_deref_mut() else {
            return;
        };
        if !eshk.surcharge {
            eshk.surcharge = true;
            for bp in &mut eshk.bill {
                let surcharge = (bp.price + 2) / 3;
                bp.price += surcharge;
            }
        }
    }

    /// C `contained_gold(obj, even_if_unknown)`: the gold in `obj` and the
    /// containers in it (only those whose contents are known, unless
    /// `even_if_unknown`).
    // C: shk.c contained_gold
    pub fn contained_gold(&self, obj: ItemId, even_if_unknown: bool) -> i64 {
        let mut value = 0;
        for otmp in self.arena.items_in_container(obj) {
            let o = &self.arena.items[otmp];
            if o.class == ItemClass::Coin {
                value += i64::from(o.quantity);
            } else if self.has_contents(otmp) && (o.obj.cknown || even_if_unknown) {
                value += self.contained_gold(otmp, even_if_unknown);
            }
        }
        value
    }

    /// C `Has_contents(obj)`: something is in it.
    pub(crate) fn has_contents(&self, obj: ItemId) -> bool {
        !self.arena.items_in_container(obj).is_empty()
    }

    /// C `shk_impaired(shkp)`: no shopkeeper, or one who cannot act: out of
    /// his shop, helpless, or following the hero.
    // C: shk.c shk_impaired
    pub fn shk_impaired(&self, shkp: Option<ActorId>) -> bool {
        let Some(shkp) = shkp.filter(|&m| self.arena.actors[m].mon.isshk) else {
            return true;
        };
        if !self.inhishop(shkp) {
            return true;
        }
        self.mon_helpless(shkp) || self.eshk(shkp).is_some_and(|e| e.following)
    }

    /// C `is_fshk(mtmp)`: a shopkeeper who follows the hero.
    // C: shk.c is_fshk
    pub fn is_fshk(&self, mtmp: ActorId) -> bool {
        self.arena.actors[mtmp].mon.isshk && self.eshk(mtmp).is_some_and(|e| e.following)
    }

    /// C `costly_spot(x, y)`: `c` is strictly inside a shop whose keeper is
    /// in it, and not the square he keeps by the door.
    // C: shk.c costly_spot
    pub fn costly_spot(&mut self, c: Coord) -> bool {
        if !self.level.flags.has_shop {
            return false;
        }
        let rno = self.in_rooms(c, SHOPBASE).first().copied().unwrap_or(0);
        let Some(shkp) = self.shop_keeper(rno).filter(|&m| self.inhishop(m)) else {
            return false;
        };
        let shk = self.eshk(shkp).map(|e| e.shk);
        self.inside_shop(c) != NO_ROOM
            && !shk.is_some_and(|s| c.x as i16 == s.x && c.y as i16 == s.y)
    }

    /// C `costly_adjacent(shkp, x, y)`: `c` is on the wall or door of
    /// `shkp`'s shop, or the free square inside its door.
    // C: shk.c costly_adjacent
    pub fn costly_adjacent(&self, shkp: Option<ActorId>, c: Coord) -> bool {
        let isok = (1..COLNO).contains(&c.x) && c.y < ROWNO;
        let Some(shkp) = shkp.filter(|&m| self.inhishop(m) && isok) else {
            return false;
        };
        let shk = self.eshk(shkp).map(|e| e.shk);
        // adjacent if <x,y> is a shop wall spot, including door; also treat
        // "free spot" one step inside the door as adjacent
        self.level.sq(c).edge || shk.is_some_and(|s| c.x as i16 == s.x && c.y as i16 == s.y)
    }

    /// C `count_contents(container, nested, quantity, everything, newdrop)`:
    /// the objects in `container` (and in the containers in it if
    /// `nested`), stacks or their quantities, all or only those the shop
    /// owns.
    // C: invent.c count_contents
    pub fn count_contents(
        &mut self,
        container: ItemId,
        nested: bool,
        quantity: bool,
        everything: bool,
        newdrop: bool,
    ) -> i64 {
        let mut shoppy = false;
        if !everything && !newdrop {
            let mut topc = container;
            while let ItemLocation::InContainer(c) = self.arena.items[topc].location {
                topc = c;
            }
            if let ItemLocation::Floor(at) = self.arena.items[topc].location {
                shoppy = self.costly_spot(at);
            }
        }
        let mut count = 0;
        for otmp in self.arena.items_in_container(container) {
            if nested && self.has_contents(otmp) {
                count += self.count_contents(otmp, nested, quantity, everything, newdrop);
            }
            let o = &self.arena.items[otmp];
            if everything || o.obj.unpaid || (shoppy && !o.obj.no_charge) {
                count += if quantity { i64::from(o.quantity) } else { 1 };
            }
        }
        count
    }

    /// C `o_on(id, objchn)`: the object `id` (its `o_id`) in `objchn` or in
    /// the containers in it.
    // C: invent.c o_on
    pub fn o_on(&self, id: u32, objchn: &[ItemId]) -> Option<ItemId> {
        for &obj in objchn {
            if self.arena.items[obj].obj.o_id == id {
                return Some(obj);
            }
            let inside = self.arena.items_in_container(obj);
            if let Some(temp) = self.o_on(id, &inside) {
                return Some(temp);
            }
        }
        None
    }
}
