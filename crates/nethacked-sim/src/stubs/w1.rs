//! The stubs that card W1 of M7 ports (the plan's Stubs table).

use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: detect.c:1422 do_mapping
    // not ported: do_mapping (W1)
    pub(crate) fn do_mapping(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("do_mapping");
    }

    // C: ball.c:437 move_bc
    // not ported: move_bc (W1)
    pub(crate) fn move_bc(
        &mut self,
        _before: bool,
        _control: i32,
        _ball: Coord,
        _chain: Coord,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("move_bc");
    }

    // C: ball.c:193 placebc
    // not ported: placebc (W1)
    pub(crate) fn placebc(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("placebc");
    }

    // C: zap.c:626 probe_monster
    // not ported: probe_monster (W1)
    pub(crate) fn probe_monster(&mut self, _mtmp: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("probe_monster");
    }

    // C: read.c:3019 punish
    // not ported: punish (W1)
    pub(crate) fn punish(&mut self, _sobj: Option<ItemId>, _events: &mut Vec<GameEvent>) {
        self.entered_stub("punish");
    }

    // C: read.c:1919 seffect_earth
    // not ported: seffect_earth (W1)
    pub(crate) fn seffect_earth(
        &mut self,
        _sobj: &mut Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("seffect_earth");
    }

    // C: read.c:1741 seffect_light
    // not ported: seffect_light (W1)
    pub(crate) fn seffect_light(
        &mut self,
        _sobj: &mut Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("seffect_light");
    }

    // C: read.c:2102 seffect_magic_mapping
    // not ported: seffect_magic_mapping (W1)
    pub(crate) fn seffect_magic_mapping(
        &mut self,
        _sobj: &mut Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("seffect_magic_mapping");
    }

    // C: read.c:2157 seffect_mail
    // not ported: seffect_mail (W1)
    pub(crate) fn seffect_mail(
        &mut self,
        _sobj: &mut Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("seffect_mail");
    }

    // C: read.c:1976 seffect_punishment
    // not ported: seffect_punishment (W1)
    pub(crate) fn seffect_punishment(
        &mut self,
        _sobj: &mut Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("seffect_punishment");
    }

    // C: read.c:1991 seffect_stinking_cloud
    // not ported: seffect_stinking_cloud (W1)
    pub(crate) fn seffect_stinking_cloud(
        &mut self,
        _sobj: &mut Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("seffect_stinking_cloud");
    }

    // C: ball.c:380 set_bc
    // not ported: set_bc (W1)
    pub(crate) fn set_bc(&mut self, _already_blind: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("set_bc");
    }

    // C: read.c:3066 unpunish
    // not ported: unpunish (W1)
    pub(crate) fn unpunish(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("unpunish");
    }

    // C: zap.c:6275 wish_history_menu
    // not ported: wish_history_menu (W1)
    pub(crate) fn wish_history_menu(&mut self, _buf: &mut String, _events: &mut Vec<GameEvent>) {
        self.entered_stub("wish_history_menu");
    }

    // C: invent.c display_cinventory
    // not ported: display_cinventory (W1)
    pub(crate) fn display_cinventory(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("display_cinventory");
    }
}
