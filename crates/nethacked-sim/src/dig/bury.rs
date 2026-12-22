//! Buried, thrown about and travelling objects, card D2.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `add_to_buried`.
    // C: mkobj.c add_to_buried
    // not modelled: all of it (D2)
    pub(crate) fn add_to_buried(&mut self, _obj: ItemId) {
        self.entered_stub("add_to_buried");
    }

    /// C `add_to_migration`.
    // C: mkobj.c add_to_migration
    // not modelled: all of it (D2)
    pub(crate) fn add_to_migration(&mut self, _obj: ItemId) {
        self.entered_stub("add_to_migration");
    }

    /// C `buried_ball`.
    // C: dig.c buried_ball
    // not modelled: all of it (D2)
    pub(crate) fn buried_ball(&self, _at: Coord) -> Option<(ItemId, Coord)> {
        self.entered_stub("buried_ball");
        None
    }

    /// C `buried_ball_to_freedom`.
    // C: dig.c buried_ball_to_freedom
    // not modelled: all of it (D2)
    pub(crate) fn buried_ball_to_freedom(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("buried_ball_to_freedom");
    }

    /// C `buried_ball_to_punishment`.
    // C: dig.c buried_ball_to_punishment
    // not modelled: all of it (D2)
    pub(crate) fn buried_ball_to_punishment(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("buried_ball_to_punishment");
    }

    /// C `bury_an_obj`.
    // C: dig.c bury_an_obj
    // not modelled: all of it (D2)
    pub(crate) fn bury_an_obj(
        &mut self,
        _obj: ItemId,
        _events: &mut Vec<GameEvent>,
    ) -> (Option<ItemId>, bool) {
        self.entered_stub("bury_an_obj");
        (None, false)
    }

    /// C `bury_objs`.
    // C: dig.c bury_objs
    // not modelled: all of it (D2)
    pub(crate) fn bury_objs(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("bury_objs");
    }

    /// C `container_impact_dmg`.
    // C: dokick.c container_impact_dmg
    // not modelled: all of it (D2)
    pub(crate) fn container_impact_dmg(
        &mut self,
        _obj: ItemId,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("container_impact_dmg");
    }

    /// C `deliver_obj_to_mon`.
    // C: dokick.c deliver_obj_to_mon
    // not modelled: all of it (D2)
    pub(crate) fn deliver_obj_to_mon(&mut self, _mon: ActorId, _cnt: i32, _deliverflags: u32) {
        self.entered_stub("deliver_obj_to_mon");
    }

    /// C `dissolve_bars`.
    // C: zap.c dissolve_bars
    // not modelled: all of it (D2)
    pub(crate) fn dissolve_bars(&mut self, _at: Coord) {
        self.entered_stub("dissolve_bars");
    }

    /// C `disturb_buried_zombies`.
    // C: dig.c disturb_buried_zombies
    // not modelled: all of it (D2)
    pub(crate) fn disturb_buried_zombies(&mut self, _at: Coord) {
        self.entered_stub("disturb_buried_zombies");
    }

    /// C `domove_fight_ironbars`.
    // C: hack.c domove_fight_ironbars
    // not modelled: all of it (D2)
    pub(crate) fn domove_fight_ironbars(
        &mut self,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("domove_fight_ironbars");
        false
    }

    /// C `hits_bars`.
    // C: mthrowu.c hits_bars
    // not modelled: all of it (D2)
    pub(crate) fn hits_bars(
        &mut self,
        _obj: &mut Option<ItemId>,
        _at: Coord,
        _bars: Coord,
        _always_hit: i32,
        _whodidit: i32,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("hits_bars");
        false
    }

    /// C `impact_disturbs_zombies`.
    // C: dokick.c impact_disturbs_zombies
    // not modelled: all of it (D2)
    pub(crate) fn impact_disturbs_zombies(&mut self, _obj: ItemId, _violent: bool) {
        self.entered_stub("impact_disturbs_zombies");
    }

    /// C `moverock`: `(dx, dy)` are C's `u.dx` and `u.dy`.
    // C: hack.c moverock
    // not modelled: all of it (D2)
    pub(crate) fn moverock(&mut self, (_dx, _dy): (i32, i32), _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("moverock");
        0
    }

    /// C `movobj`.
    // C: hack.c movobj
    // not modelled: all of it (D2)
    pub(crate) fn movobj(&mut self, _obj: ItemId, _to: Coord) {
        self.entered_stub("movobj");
    }

    /// C `obj_delivery`.
    // C: dokick.c obj_delivery
    // not modelled: all of it (D2)
    pub(crate) fn obj_delivery(&mut self, _near_hero: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("obj_delivery");
    }

    /// C `scatter`.
    // C: explode.c scatter
    // not modelled: all of it (D2)
    pub(crate) fn scatter(
        &mut self,
        _at: Coord,
        _blastforce: i32,
        _scflags: u32,
        _obj: Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) -> i64 {
        self.entered_stub("scatter");
        0
    }

    /// C `ship_object`.
    // C: dokick.c ship_object
    // not modelled: all of it (D2)
    pub(crate) fn ship_object(
        &mut self,
        _obj: ItemId,
        _at: Coord,
        _shop_floor_obj: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("ship_object");
        false
    }

    /// C `unearth_objs`.
    // C: dig.c unearth_objs
    // not modelled: all of it (D2)
    pub(crate) fn unearth_objs(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("unearth_objs");
    }
}
