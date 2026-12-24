//! The stubs that card C1 of M7 ports (the plan's Stubs table).

use nethacked_arena::{ActorId, ItemId};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: mondata.c:591 can_be_strangled
    // not ported: can_be_strangled (C1)
    pub(crate) fn can_be_strangled(&self, _mon: ActorId) -> bool {
        self.entered_stub("can_be_strangled");
        false
    }

    // C: timeout.c:1193 learn_egg_type
    // not ported: learn_egg_type (C1)
    pub(crate) fn learn_egg_type(&mut self, _mnum: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("learn_egg_type");
    }

    // C: mkobj.c:1704 maybe_adjust_light
    // not ported: maybe_adjust_light (C1)
    pub(crate) fn maybe_adjust_light(
        &mut self,
        _obj: ItemId,
        _old_range: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("maybe_adjust_light");
    }

    // C: potion.c:1318 peffect_polymorph
    // not ported: peffect_polymorph (C1)
    pub(crate) fn peffect_polymorph(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_polymorph");
    }

    // C: polyself.c:735 polymon
    // not ported: polymon (C1)
    pub(crate) fn polymon(&mut self, _mntmp: i32, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("polymon");
        0
    }

    // C: polyself.c:469 polyself
    // not ported: polyself (C1)
    pub(crate) fn polyself(&mut self, _psflags: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("polyself");
    }

    // C: polyself.c:38 set_uasmon
    // not ported: set_uasmon (C1)
    pub(crate) fn set_uasmon(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("set_uasmon");
    }

    // C: mkobj.c:1500 shrink_glob
    // not ported: shrink_glob (C1)
    pub(crate) fn shrink_glob(
        &mut self,
        _glob: ItemId,
        _expire_time: i64,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("shrink_glob");
    }

    // C: polyself.c:1954 skinback
    // not ported: skinback (C1)
    pub(crate) fn skinback(&mut self, _silently: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("skinback");
    }

    // C: mkobj.c:1473 start_glob_timeout
    // not ported: start_glob_timeout (C1)
    pub(crate) fn start_glob_timeout(
        &mut self,
        _obj: ItemId,
        _when: i64,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("start_glob_timeout");
    }

    // C: polyself.c:1077 uasmon_maxStr
    // not ported: uasmon_maxStr (C1)
    #[allow(non_snake_case)]
    pub(crate) fn uasmon_maxStr(&self) -> i32 {
        self.entered_stub("uasmon_maxStr");
        0
    }

    // C: polyself.c:2160 ugolemeffects
    // not ported: ugolemeffects (C1)
    pub(crate) fn ugolemeffects(&mut self, _damtype: i32, _dam: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("ugolemeffects");
    }

    // C: polyself.c:1941 uunstick
    // not ported: uunstick (C1)
    pub(crate) fn uunstick(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("uunstick");
    }

    // C: were.c:213 you_unwere
    // not ported: you_unwere (C1)
    pub(crate) fn you_unwere(&mut self, _purify: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("you_unwere");
    }

    // C: were.c:192 you_were
    // not ported: you_were (C1)
    pub(crate) fn you_were(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("you_were");
    }
}
