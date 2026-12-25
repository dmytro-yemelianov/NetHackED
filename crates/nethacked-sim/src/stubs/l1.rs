//! The stubs of card L1 of M7b: the card's port replaces each.

use crate::{Coord, GameEvent, SimulationWorld};
use nethacked_arena::{ActorId, ItemId};

impl SimulationWorld {
    // C: timeout.c begin_burn
    pub(crate) fn begin_burn(
        &mut self,
        _obj: ItemId,
        _already_lit: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("begin_burn");
    }

    // C: timeout.c burn_object
    pub(crate) fn burn_object(
        &mut self,
        _obj: ItemId,
        _timeout: u64,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("burn_object");
    }

    // C: apply.c catch_lit
    pub(crate) fn catch_lit(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("catch_lit");
        false
    }

    // C: apply.c do_blinding_ray
    pub(crate) fn do_blinding_ray(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("do_blinding_ray");
    }

    // C: uhitm.c flash_hits_mon
    pub(crate) fn flash_hits_mon(
        &mut self,
        _mtmp: ActorId,
        _otmp: ItemId,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("flash_hits_mon");
        0
    }

    // C: apply.c light_cocktail
    pub(crate) fn light_cocktail(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("light_cocktail");
    }

    // C: light.c obj_is_burning
    pub(crate) fn obj_is_burning(&mut self, _obj: ItemId) -> bool {
        self.entered_stub("obj_is_burning");
        false
    }

    // C: light.c obj_merge_light_sources
    pub(crate) fn obj_merge_light_sources(&mut self, _src: ItemId, _dest: ItemId) {
        self.entered_stub("obj_merge_light_sources");
    }

    // C: light.c obj_sheds_light
    pub(crate) fn obj_sheds_light(&mut self, _obj: ItemId) -> bool {
        self.entered_stub("obj_sheds_light");
        false
    }

    // C: light.c obj_split_light_source
    pub(crate) fn obj_split_light_source(&mut self, _src: ItemId, _dest: ItemId) {
        self.entered_stub("obj_split_light_source");
    }

    // C: potion.c peffect_oil
    pub(crate) fn peffect_oil(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_oil");
    }

    // C: dothrow.c release_camera_demon
    pub(crate) fn release_camera_demon(
        &mut self,
        _obj: ItemId,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("release_camera_demon");
    }

    // C: light.c show_transient_light
    pub(crate) fn show_transient_light(
        &mut self,
        _obj: Option<ItemId>,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("show_transient_light");
    }

    // C: apply.c snuff_candle
    pub(crate) fn snuff_candle(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("snuff_candle");
        false
    }

    // C: light.c snuff_light_source
    pub(crate) fn snuff_light_source(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("snuff_light_source");
    }

    // C: apply.c snuff_lit
    pub(crate) fn snuff_lit(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("snuff_lit");
        false
    }

    // C: apply.c splash_lit
    pub(crate) fn splash_lit(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("splash_lit");
        false
    }

    // C: light.c transient_light_cleanup
    pub(crate) fn transient_light_cleanup(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("transient_light_cleanup");
    }

    // C: apply.c use_camera
    pub(crate) fn use_camera(&mut self, _obj: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("use_camera");
        0
    }
}
