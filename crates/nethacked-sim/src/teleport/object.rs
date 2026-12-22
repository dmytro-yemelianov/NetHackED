//! An object lands at random (C teleport.c `rloco`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::mondata::is_rider;
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_types::{Coord, COLNO, ROWNO};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `rloco(obj)`: puts `obj` on a random square; false if it is gone
    /// (a Rider's corpse revives, water takes it).
    // not modelled: On_W_tower_level, inside or outside as before (M6b)
    // C: teleport.c rloco
    pub(crate) fn rloco(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let rider = self.otyp(obj) == Some(K::CORPSE)
            && self
                .corpse_def(&self.arena.items[obj])
                .is_some_and(is_rider);
        if rider && self.revive_corpse(obj, events) {
            return false;
        }
        // C's ox, oy: 0, 0 for one that was not on the floor
        let from = match self.arena.items[obj].location {
            ItemLocation::Floor(c) => Some(c),
            _ => None,
        };
        self.arena.set_location(obj, ItemLocation::Limbo); // obj_extract_self
        let to = self.rloco_spot(from.is_none());
        if self.flooreffects(obj, to, "fall", events) {
            return false;
        }
        if let Some(o) = from {
            self.rloco_shop(obj, o, to, events);
        }
        self.place_object_with(obj, to, events);
        true
    }

    /// `rloco`'s square: 4000 tries for a good one, and then the last. What
    /// `fell` lands where one from above arrives.
    // C: teleport.c rloco
    fn rloco_spot(&mut self, fell: bool) -> Coord {
        let restricted_fall = self.level.dndest.filter(|_| fell);
        let mut try_limit = 4000;
        loop {
            let tx = self.rn2(COLNO as u32 - 3) + 2; // rn1(COLNO - 3, 2)
            let ty = self.rn2(ROWNO as u32);
            let to = Coord::new_unchecked(tx as usize, ty as usize);
            try_limit -= 1;
            let lands = |w: &mut Self| {
                w.goodpos(to, None, MmFlags::NONE) && restricted_fall.is_none_or(|d| d.takes(to))
            };
            if try_limit == 0 || lands(self) {
                return to;
            }
        }
    }

    /// The bill of an object that leaves a shop: inside the same shop it
    /// leaves the bill, on its boundary it comes on it, and elsewhere, or
    /// with the hero outside, it is a theft.
    // C: teleport.c rloco
    fn rloco_shop(&mut self, obj: ItemId, o: Coord, to: Coord, events: &mut Vec<GameEvent>) {
        let Some(shkp) = self.find_objowner(obj, o) else {
            return;
        };
        let objinshop = self.costly_spot(o);
        let onboundary = self.costly_adjacent(Some(shkp), o);
        let unpaid = self.arena.items[obj].obj.unpaid;
        if !(objinshop || (unpaid && onboundary)) {
            return;
        }
        let shk = self.arena.actors[shkp].coord;
        let h = self.in_rooms(self.hero_coord(), SHOPBASE).first().copied();
        let hinshop = h.is_some_and(|h| self.in_rooms(shk, 0).contains(&h));
        // verify that it's the same shop
        let oo = self.in_rooms(o, 0).first().copied();
        let same = oo.is_some_and(|oo| self.in_rooms(to, 0).contains(&oo));
        if hinshop && self.costly_spot(to) && same {
            if unpaid {
                self.subfrombill(obj, shkp, events);
            }
        } else if hinshop && self.costly_adjacent(Some(shkp), to) && same {
            if !unpaid {
                self.addtobill(obj, false, false, false, events);
            }
        } else {
            self.stolen_value(obj, o, false, false, events);
        }
    }
}
