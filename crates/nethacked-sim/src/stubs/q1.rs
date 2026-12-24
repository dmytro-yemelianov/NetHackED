//! The stubs that card Q1 of M7 ports (the plan's Stubs table).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::ItemKindId;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: potion.c:1498 H2Opotion_dip
    // not ported: H2Opotion_dip (Q1)
    #[allow(non_snake_case)]
    pub(crate) fn H2Opotion_dip(
        &mut self,
        _potion: ItemId,
        _targobj: ItemId,
        _useeit: bool,
        _objphrase: &str,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("H2Opotion_dip");
        false
    }

    // C: potion.c:1488 bottlename
    // not ported: bottlename (Q1)
    pub(crate) fn bottlename(&self) -> &'static str {
        self.entered_stub("bottlename");
        ""
    }

    // C: potion.c:505 drink_ok
    // not ported: drink_ok (Q1)
    pub(crate) fn drink_ok(&self, _obj: Option<ItemId>) -> i32 {
        self.entered_stub("drink_ok");
        0
    }

    // C: explode.c:974 explode_oil
    // not ported: explode_oil (Q1)
    pub(crate) fn explode_oil(&mut self, _obj: ItemId, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("explode_oil");
    }

    // C: potion.c:443 make_deaf
    // not ported: make_deaf (Q1)
    pub(crate) fn make_deaf(&mut self, _xtime: i64, _talk: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("make_deaf");
    }

    // C: potion.c:243 make_vomiting
    // not ported: make_vomiting (Q1)
    pub(crate) fn make_vomiting(&mut self, _xtime: i64, _talk: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("make_vomiting");
    }

    // C: mondata.c:533 mon_hates_blessings
    // not ported: mon_hates_blessings (Q1)
    pub(crate) fn mon_hates_blessings(&self, _mon: ActorId) -> bool {
        self.entered_stub("mon_hates_blessings");
        false
    }

    // C: apply.c:711 o_unleash
    // not ported: o_unleash (Q1)
    pub(crate) fn o_unleash(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("o_unleash");
    }

    // C: zap.c:1678 obj_unpolyable
    // not ported: obj_unpolyable (Q1)
    pub(crate) fn obj_unpolyable(&self, _obj: ItemId) -> bool {
        self.entered_stub("obj_unpolyable");
        false
    }

    // C: zap.c:1702 poly_obj
    // not ported: poly_obj (Q1)
    pub(crate) fn poly_obj(
        &mut self,
        obj: ItemId,
        _id: Option<ItemKindId>,
        _events: &mut Vec<GameEvent>,
    ) -> ItemId {
        self.entered_stub("poly_obj");
        obj
    }

    // C: potion.c:1932 potionbreathe
    // not ported: potionbreathe (Q1)
    pub(crate) fn potionbreathe(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("potionbreathe");
    }

    // C: potion.c:1625 potionhit
    // not ported: potionhit (Q1)
    pub(crate) fn potionhit(
        &mut self,
        _mon: ActorId,
        _obj: ItemId,
        _how: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("potionhit");
    }

    // C: artifact.c:1131 undiscovered_artifact
    // not ported: undiscovered_artifact (Q1)
    pub(crate) fn undiscovered_artifact(&self, _m: usize) -> bool {
        self.entered_stub("undiscovered_artifact");
        false
    }
}
