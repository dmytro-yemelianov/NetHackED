//! The objects of a new level: the random ones of its rooms, and the ones
//! that have a fixed place.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId;
use nethacked_types::{Buc, Coord};
use rand::Rng;

use crate::mkobj::Birthplace;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The last objects of C `fill_ordinary_room` (mklev.c:1158-1170), in
    /// every room: one time in three an object of `mkobj`, then more while
    /// `!rn2(5)`. The room's monster comes before (`unpack_or_generate_level`).
    ///
    /// Not modelled (M6): `somexyspace`, which looks for a free spot (an
    /// object rolled for a spot that is not passable is made and gone), and
    /// what else C puts in a room, with its draws:
    /// - the web under a giant spider (mklev.c:976-978);
    /// - traps, `mktrap` (:981-985), and gold, `mkgold` (:986-987);
    /// - a fountain (:990-991), a sink (:992-993), an altar (:994-995) and a
    ///   grave (:996-1000);
    /// - a statue (:1003-1006);
    /// - the level's bonus item, in one room: food above the Mines' stairs
    ///   (:1032-1035) or the supply chest above the Oracle (:1036-1125);
    /// - a large box or a chest (:1137-1139);
    /// - an engraving, "graffiti" (:1142-1155).
    // C: mklev.c fill_ordinary_room
    pub(super) fn fill_rooms_with_objects(&mut self, place: Birthplace) {
        let rooms = self.level.rooms.iter();
        let rooms: Vec<_> = rooms.map(|r| (r.x1, r.y1, r.x2, r.y2)).collect();
        for (x1, y1, x2, y2) in rooms {
            if self.rn2(3) != 0 {
                continue;
            }
            loop {
                let x = self.rng.random_range(x1..=x2);
                let y = self.rng.random_range(y1..=y2);
                self.room_object(Coord::new(x, y), place);
                if self.rn2(5) != 0 {
                    break;
                }
            }
        }
    }

    /// C `mkobj_at(RANDOM_CLASS, x, y, TRUE)` of a new level; `None` where
    /// the object cannot lie, or if a pack turned its class off.
    // C: mklev.c fill_ordinary_room
    fn room_object(&mut self, at: Option<Coord>, place: Birthplace) -> Option<ItemId> {
        let id = self.mkobj_in(None, true, place)?;
        match at.filter(|&at| self.level.is_passable(at)) {
            Some(at) => {
                self.place_object(id, at);
                Some(id)
            }
            None => {
                self.dealloc_obj(id);
                None
            }
        }
    }

    /// An object the level has at a fixed place, plain but for its blessing
    /// (`mksobj` with `init` 0). Nothing if the ruleset leaves the type out.
    // C: mkobj.c mksobj_at
    pub(super) fn put_level_object(
        &mut self,
        otyp: ItemKindId,
        at: Coord,
        buc: Buc,
        place: Birthplace,
    ) {
        if self.ruleset.item_by_id(otyp).is_some() {
            let id = self.mksobj_in(otyp, false, false, place);
            self.arena.items[id].buc = buc;
            self.place_object(id, at);
        }
    }
}
