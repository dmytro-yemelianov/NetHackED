//! Water, lava, ice and fire on the floor, card W1.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ItemId;
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `drown`.
    // C: trap.c drown
    // not modelled: all of it (W1)
    pub(crate) fn drown(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("drown");
        false
    }

    /// C `fire_damage`.
    // C: trap.c fire_damage
    // not modelled: all of it (W1)
    pub(crate) fn fire_damage(
        &mut self,
        _obj: ItemId,
        _force: bool,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("fire_damage");
        false
    }

    /// C `fire_damage_chain`.
    // C: trap.c fire_damage_chain
    // not modelled: all of it (W1)
    pub(crate) fn fire_damage_chain(
        &mut self,
        _chain: &[ItemId],
        _force: bool,
        _here: bool,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("fire_damage_chain");
        0
    }

    /// C `flooreffects`.
    // C: do.c flooreffects
    // not modelled: all of it (W1)
    pub(crate) fn flooreffects(
        &mut self,
        _obj: ItemId,
        _at: Coord,
        _verb: &str,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("flooreffects");
        false
    }

    /// C `ignite_items`.
    // C: trap.c ignite_items
    // not modelled: all of it (W1)
    pub(crate) fn ignite_items(&mut self, _chain: &[ItemId], _events: &mut Vec<GameEvent>) {
        self.entered_stub("ignite_items");
    }

    /// C `lava_effects`.
    // C: trap.c lava_effects
    // not modelled: all of it (W1)
    pub(crate) fn lava_effects(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("lava_effects");
        false
    }

    /// C `melt_ice`.
    // C: zap.c melt_ice
    // not modelled: all of it (W1)
    pub(crate) fn melt_ice(
        &mut self,
        _at: Coord,
        _msg: Option<&str>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("melt_ice");
    }

    /// C `melt_ice_away`.
    // C: zap.c melt_ice_away
    // not modelled: all of it (W1)
    pub(crate) fn melt_ice_away(
        &mut self,
        _at: Coord,
        _timeout: i64,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("melt_ice_away");
    }

    /// C `obj_ice_effects`.
    // C: mkobj.c obj_ice_effects
    // not modelled: all of it (W1)
    pub(crate) fn obj_ice_effects(&mut self, _at: Coord, _do_buried: bool) {
        self.entered_stub("obj_ice_effects");
    }

    /// C `pooleffects`.
    // C: hack.c pooleffects
    // not modelled: all of it (W1)
    pub(crate) fn pooleffects(&mut self, _newspot: bool, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("pooleffects");
        false
    }

    /// C `sink_into_lava`.
    // C: trap.c sink_into_lava
    // not modelled: all of it (W1)
    pub(crate) fn sink_into_lava(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("sink_into_lava");
    }

    /// C `slippery_ice_fumbling`.
    // C: hack.c slippery_ice_fumbling
    // not modelled: all of it (W1)
    pub(crate) fn slippery_ice_fumbling(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("slippery_ice_fumbling");
    }

    /// C `start_melt_ice_timeout`.
    // C: zap.c start_melt_ice_timeout
    // not modelled: all of it (W1)
    pub(crate) fn start_melt_ice_timeout(&mut self, _at: Coord, _min_time: i64) {
        self.entered_stub("start_melt_ice_timeout");
    }

    /// C `swim_move_danger`.
    // C: hack.c swim_move_danger
    // not modelled: all of it (W1)
    pub(crate) fn swim_move_danger(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("swim_move_danger");
        false
    }

    /// C `switch_terrain`.
    // C: hack.c switch_terrain
    // not modelled: all of it (W1)
    pub(crate) fn switch_terrain(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("switch_terrain");
    }

    /// C `water_damage`.
    // C: trap.c water_damage
    // not modelled: all of it (W1)
    pub(crate) fn water_damage(
        &mut self,
        _obj: Option<ItemId>,
        _ostr: Option<&str>,
        _force: bool,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("water_damage");
        0
    }

    /// C `water_damage_chain`.
    // C: trap.c water_damage_chain
    // not modelled: all of it (W1)
    pub(crate) fn water_damage_chain(
        &mut self,
        _chain: &[ItemId],
        _here: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("water_damage_chain");
    }
}
