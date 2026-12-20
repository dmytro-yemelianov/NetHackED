//! The objects of a new level: the random ones of its rooms, and the ones
//! that have a fixed place.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId;
use nethacked_types::{Buc, Coord};
use rand::Rng;

use crate::mkobj::Birthplace;
use crate::world::SimulationWorld;

/// What a level script's `des.object` says of an object besides its type.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Script {
    /// `buc="not-cursed"`; without it the object keeps the blessing it drew.
    pub(super) not_cursed: bool,
    /// `quantity=`; without it, as many as were drawn.
    pub(super) quan: Option<u32>,
}

impl Script {
    /// `buc="not-cursed"` of the prizes of Sokoban (soko1-1.lua:104-108) and
    /// Mines' End (minend-1.lua:77).
    pub(super) const PRIZE: Self = Script {
        not_cursed: true,
        quan: None,
    };
    /// `quantity=1`.
    pub(super) const ONE: Self = Script {
        not_cursed: false,
        quan: Some(1),
    };
}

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

    /// C `create_object(o, croom)`: an object a level script names, made like
    /// a random one and changed by what the script says of it. As no script
    /// here gives a name (`!named`), it may be an artifact, and as none gives
    /// a wear, it has none. Nothing if the ruleset leaves the type out.
    ///
    /// Not modelled: what no object here asks for (a species, charges, locks,
    /// traps, contents; M6, with the level scripts), and the achievement of a
    /// prize, which also never merges (`nomerge`, M8).
    // C: sp_lev.c create_object
    pub(super) fn create_object(
        &mut self,
        otyp: ItemKindId,
        at: Coord,
        script: Script,
        place: Birthplace,
    ) -> Option<ItemId> {
        self.ruleset.item_by_id(otyp)?;
        let id = self.mksobj_in(otyp, true, true, place);
        if script.not_cursed {
            self.uncurse(id);
        }
        let item = &mut self.arena.items[id];
        (item.erosion, item.obj.oeroded2, item.proofed) = (0, 0, false);
        item.obj.greased = false;
        if let Some(quan) = script.quan {
            item.quantity = quan;
            self.set_own_weight(id);
        }
        self.place_object(id, at);
        Some(id)
    }

    /// The object C's `mongets(mtmp, otyp)` (makemon.c, line 2181) makes on the floor,
    /// never an artifact. Nothing if the ruleset leaves the type out.
    ///
    /// Not modelled: its owner (the nemesis, Vlad, Moloch's high priest),
    /// without whom it lies on the floor and what `mongets` does for demons,
    /// lawful minions, princes and players' doubles does not apply (M6). So
    /// this one is not cited as `mongets` (makemon/belongings.rs).
    pub(super) fn mongets_on_floor(
        &mut self,
        otyp: ItemKindId,
        at: Coord,
        place: Birthplace,
    ) -> Option<ItemId> {
        self.ruleset.item_by_id(otyp)?;
        let id = self.mksobj_in(otyp, true, false, place);
        let item = &mut self.arena.items[id];
        if otyp == ItemKindId::CANDELABRUM_OF_INVOCATION {
            (item.enchantment, item.obj.age) = (0, 0);
            (item.obj.lamplit, item.buc) = (false, Buc::Uncursed);
        } else if otyp == ItemKindId::BELL_OF_OPENING {
            item.buc = Buc::Uncursed;
        }
        self.place_object(id, at);
        Some(id)
    }
}
