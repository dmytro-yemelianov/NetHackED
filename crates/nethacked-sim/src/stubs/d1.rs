//! The stubs of card D1 of M7b: the card's port replaces each.

use crate::{Coord, GameEvent, SimulationWorld};
use nethacked_arena::{ActorId, ItemId};

impl SimulationWorld {
    // C: zap.c get_mon_location
    pub(crate) fn get_mon_location(&mut self, _mon: ActorId, _locflags: i32) -> Option<Coord> {
        self.entered_stub("get_mon_location");
        None
    }

    // C: detect.c map_monst
    pub(crate) fn map_monst(&mut self, _mtmp: ActorId, _showtail: bool) {
        self.entered_stub("map_monst");
    }

    // C: detect.c monster_detect
    pub(crate) fn monster_detect(
        &mut self,
        _otmp: Option<ItemId>,
        _mclass: i32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("monster_detect");
        0
    }

    // C: detect.c object_detect
    pub(crate) fn object_detect(
        &mut self,
        _detector: Option<ItemId>,
        _class: i32,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("object_detect");
        0
    }

    // The symbol looked for; `None`: Escape.
    // C: part of detect.c use_crystal_ball
    pub(crate) fn crystal_ball_looks(
        &mut self,
        _obj: ItemId,
        _symbol: Option<char>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("crystal_ball_looks");
    }

    // C: detect.c reveal_terrain
    pub(crate) fn reveal_terrain(&mut self, _ter_typ: Option<u32>, _events: &mut Vec<GameEvent>) {
        self.entered_stub("reveal_terrain");
    }

    // C: read.c seffect_food_detection
    pub(crate) fn seffect_food_detection(&mut self, _sobj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("seffect_food_detection");
    }

    // C: read.c seffect_gold_detection
    pub(crate) fn seffect_gold_detection(&mut self, _sobj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("seffect_gold_detection");
    }

    // C: detect.c trapped_chest_at
    pub(crate) fn trapped_chest_at(&mut self, _ttyp: i32, _at: Coord) -> bool {
        self.entered_stub("trapped_chest_at");
        false
    }

    // C: detect.c trapped_door_at
    pub(crate) fn trapped_door_at(&mut self, _ttyp: i32, _at: Coord) -> bool {
        self.entered_stub("trapped_door_at");
        false
    }

    // C: detect.c use_crystal_ball
    pub(crate) fn use_crystal_ball(
        &mut self,
        _obj: &mut Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("use_crystal_ball");
    }
}
