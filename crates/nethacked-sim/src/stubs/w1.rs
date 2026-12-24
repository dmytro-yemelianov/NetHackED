//! The stubs that card W1 of M7 ports (the plan's Stubs table).

use nethacked_arena::{ActorId, ItemId};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: zap.c:1367 blank_novel
    // not ported: blank_novel (W1)
    pub(crate) fn blank_novel(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("blank_novel");
    }

    // C: worn.c:1119 bypass_obj
    // not ported: bypass_obj (W1)
    pub(crate) fn bypass_obj(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("bypass_obj");
    }

    // C: zap.c:3150 cancel_monst
    // not ported: cancel_monst (W1)
    pub(crate) fn cancel_monst(
        &mut self,
        _mdef: ActorId,
        _obj: ItemId,
        _youattack: bool,
        _allow_cancel_kill: bool,
        _self_cancel: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("cancel_monst");
        false
    }

    // C: worn.c:1070 clear_bypasses
    // not ported: clear_bypasses (W1)
    pub(crate) fn clear_bypasses(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("clear_bypasses");
    }

    // C: zap.c:1546 create_polymon
    // not ported: create_polymon (W1)
    pub(crate) fn create_polymon(
        &mut self,
        _obj: ItemId,
        _okind: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("create_polymon");
    }

    // C: apply.c:3909 do_break_wand
    // not ported: do_break_wand (W1)
    pub(crate) fn do_break_wand(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("do_break_wand");
        0
    }

    // C: detect.c:1422 do_mapping
    // not ported: do_mapping (W1)
    pub(crate) fn do_mapping(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("do_mapping");
    }

    // C: light.c:376 find_mid
    // not ported: find_mid (W1)
    pub(crate) fn find_mid(&self, _nid: u32, _fmflags: u32) -> Option<ActorId> {
        self.entered_stub("find_mid");
        None
    }

    // C: apply.c:3897 maybe_dunk_boulders
    // not ported: maybe_dunk_boulders (W1)
    pub(crate) fn maybe_dunk_boulders(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("maybe_dunk_boulders");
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

    // C: potion.c:471 self_invis_message
    // not ported: self_invis_message (W1)
    pub(crate) fn self_invis_message(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("self_invis_message");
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

    // C: zap.c:1156 unturn_dead
    // not ported: unturn_dead (W1)
    pub(crate) fn unturn_dead(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("unturn_dead");
        0
    }

    // C: zap.c:1225 unturn_you
    // not ported: unturn_you (W1)
    pub(crate) fn unturn_you(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("unturn_you");
    }

    // C: apply.c:1018 use_mirror
    // not ported: use_mirror (W1)
    pub(crate) fn use_mirror(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("use_mirror");
        0
    }

    // C: zap.c:6275 wish_history_menu
    // not ported: wish_history_menu (W1)
    pub(crate) fn wish_history_menu(&mut self, _buf: &mut String, _events: &mut Vec<GameEvent>) {
        self.entered_stub("wish_history_menu");
    }

    // C: zap.c:1258 cancel_item
    // not ported: cancel_item (W1)
    pub(crate) fn cancel_item(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("cancel_item");
    }

    // C: invent.c display_cinventory
    // not ported: display_cinventory (W1)
    pub(crate) fn display_cinventory(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("display_cinventory");
    }

    // C: zap.c do_osshock
    // not ported: do_osshock (W1)
    pub(crate) fn do_osshock(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("do_osshock");
    }

    // C: zap.c stone_to_flesh_obj
    // not ported: stone_to_flesh_obj (W1)
    pub(crate) fn stone_to_flesh_obj(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("stone_to_flesh_obj");
        0
    }
}
