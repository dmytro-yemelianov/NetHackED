//! The stubs of card A1 of M7b: the card's port replaces each.

use crate::{GameEvent, SimulationWorld, WornMask};
use nethacked_arena::{ActorId, ItemId};

impl SimulationWorld {
    // C: artifact.c Sting_effects
    #[allow(non_snake_case)] // C's name
    pub(crate) fn Sting_effects(&mut self, _orc_count: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("Sting_effects");
    }

    // C: artifact.c arti_reflects
    pub(crate) fn arti_reflects(&mut self, _obj: ItemId) -> bool {
        self.entered_stub("arti_reflects");
        false
    }

    // C: artifact.c arti_speak
    pub(crate) fn arti_speak(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("arti_speak");
        0
    }

    // C: artifact.c artifact_hit
    pub(crate) fn artifact_hit(
        &mut self,
        _magr: Option<ActorId>,
        _mdef: ActorId,
        _otmp: ItemId,
        _dmgptr: &mut i32,
        _dieroll: i32,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("artifact_hit");
        false
    }

    // C: artifact.c attacks
    pub(crate) fn attacks(&mut self, _adtyp: i32, _otmp: ItemId) -> bool {
        self.entered_stub("attacks");
        false
    }

    // C: artifact.c defends
    pub(crate) fn defends(&mut self, _adtyp: i32, _otmp: ItemId) -> bool {
        self.entered_stub("defends");
        false
    }

    // C: artifact.c defends_when_carried
    pub(crate) fn defends_when_carried(&mut self, _adtyp: i32, _otmp: ItemId) -> bool {
        self.entered_stub("defends_when_carried");
        false
    }

    // C: artifact.c set_artifact_intrinsic
    pub(crate) fn set_artifact_intrinsic(
        &mut self,
        _otmp: ItemId,
        _on: bool,
        _wp_mask: WornMask,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("set_artifact_intrinsic");
    }

    // C: artifact.c find_artifact
    pub(crate) fn find_artifact(&mut self, _otmp: ItemId) {
        self.entered_stub("find_artifact");
    }

    // C: uhitm.c hmon_hitmon_msg_lightobj
    pub(crate) fn hmon_hitmon_msg_lightobj(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("hmon_hitmon_msg_lightobj");
    }

    // C: artifact.c init_artifacts
    pub(crate) fn init_artifacts(&mut self) {
        self.entered_stub("init_artifacts");
    }

    // C: artifact.c mkot_trap_warn
    pub(crate) fn mkot_trap_warn(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mkot_trap_warn");
    }

    // C: uhitm.c nohandglow
    pub(crate) fn nohandglow(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("nohandglow");
    }

    // C: mondata.c resists_blnd_by_arti
    pub(crate) fn resists_blnd_by_arti(&mut self, _mon: ActorId) -> bool {
        self.entered_stub("resists_blnd_by_arti");
        false
    }

    // C: artifact.c retouch_equipment
    pub(crate) fn retouch_equipment(&mut self, _dropflag: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("retouch_equipment");
    }

    // C: artifact.c retouch_object
    pub(crate) fn retouch_object(
        &mut self,
        _objp: &mut Option<ItemId>,
        _loseit: bool,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("retouch_object");
        1 // she can handle it
    }

    // C: artifact.c shade_glare
    pub(crate) fn shade_glare(&mut self, _obj: ItemId) -> bool {
        self.entered_stub("shade_glare");
        false
    }

    // C: artifact.c spec_abon
    pub(crate) fn spec_abon(&mut self, _otmp: ItemId, _mon: ActorId) -> i32 {
        self.entered_stub("spec_abon");
        0
    }

    // C: artifact.c spec_dbon
    pub(crate) fn spec_dbon(&mut self, _otmp: ItemId, _mon: ActorId, _tmp: i32) -> i32 {
        self.entered_stub("spec_dbon");
        0
    }

    // C: weapon.c special_dmgval
    pub(crate) fn special_dmgval(
        &mut self,
        _magr: ActorId,
        _mdef: ActorId,
        _armask: WornMask,
        _silverhit_p: &mut WornMask,
    ) -> i32 {
        self.entered_stub("special_dmgval");
        0
    }

    // C: objnam.c the_unique_obj
    pub(crate) fn the_unique_obj(&mut self, _obj: ItemId) -> bool {
        self.entered_stub("the_unique_obj");
        false
    }

    // C: artifact.c touch_artifact
    pub(crate) fn touch_artifact(
        &mut self,
        _obj: ItemId,
        _mon: ActorId,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("touch_artifact");
        0
    }

    // C: invent.c u_carried_gloves
    pub(crate) fn u_carried_gloves(&mut self) -> Option<ItemId> {
        self.entered_stub("u_carried_gloves");
        None
    }

    // C: artifact.c undiscovered_artifact
    pub(crate) fn undiscovered_artifact(&mut self, _m: i16) -> bool {
        self.entered_stub("undiscovered_artifact");
        false
    }
}
