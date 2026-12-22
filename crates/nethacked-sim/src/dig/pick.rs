//! Digging (dig.c), card D1.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ItemId;
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `dig_typ`.
    // C: dig.c dig_typ
    // not modelled: all of it (D1)
    pub(crate) fn dig_typ(&self, _obj: ItemId, _at: Coord) -> i32 {
        self.entered_stub("dig_typ");
        0
    }

    /// C `fillholetyp`.
    // C: dig.c fillholetyp
    // not modelled: all of it (D1)
    pub(crate) fn fillholetyp(&mut self, _at: Coord, _fill_if_any: bool) -> i32 {
        self.entered_stub("fillholetyp");
        nethacked_types::Tile::Room.typ().into()
    }

    /// C `holetime`.
    // C: dig.c holetime
    // not modelled: all of it (D1)
    pub(crate) fn holetime(&self) -> i32 {
        self.entered_stub("holetime");
        -1
    }

    /// C `is_digging`.
    // C: dig.c is_digging
    // not modelled: all of it (D1)
    pub(crate) fn is_digging(&self) -> bool {
        self.entered_stub("is_digging");
        false
    }

    /// C `liquid_flow`.
    // C: dig.c liquid_flow
    // not modelled: all of it (D1)
    pub(crate) fn liquid_flow(
        &mut self,
        _at: Coord,
        _typ: i32,
        _trap: Option<Coord>,
        _fillmsg: Option<&str>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("liquid_flow");
    }

    /// C `rnd_treefruit_at`.
    // C: mkobj.c rnd_treefruit_at
    // not modelled: all of it (D1)
    pub(crate) fn rnd_treefruit_at(&mut self, _at: Coord) -> Option<ItemId> {
        self.entered_stub("rnd_treefruit_at");
        None
    }

    /// C `use_pick_axe`.
    // C: dig.c use_pick_axe
    // not modelled: all of it (D1)
    pub(crate) fn use_pick_axe(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("use_pick_axe");
        false
    }

    /// C `use_pick_axe2`: `(dx, dy, dz)` are C's `u.dx`, `u.dy` and `u.dz`,
    /// which the engine has no field for; `dodown` digs with `(0, 0, 1)`.
    // C: dig.c use_pick_axe2
    // not modelled: all of it (D1)
    pub(crate) fn use_pick_axe2(
        &mut self,
        _obj: ItemId,
        (_dx, _dy, _dz): (i32, i32, i32),
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("use_pick_axe2");
        false
    }
}
