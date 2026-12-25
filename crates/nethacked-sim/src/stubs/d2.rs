//! The stubs of card D2 of M7b: the card's port replaces each.

use crate::{Coord, GameEvent, SimulationWorld};
use nethacked_arena::{ActorId, ItemId};

impl SimulationWorld {
    // C: read.c cap_spe
    pub(crate) fn cap_spe(&mut self, _obj: ItemId) {
        self.entered_stub("cap_spe");
    }

    // C: do_wear.c count_worn_stuff
    pub(crate) fn count_worn_stuff(&mut self, _which: &mut Option<ItemId>, _accessorizing: bool) {
        self.entered_stub("count_worn_stuff");
    }

    // C: read.c do_class_genocide
    pub(crate) fn do_class_genocide(
        &mut self,
        _tries: u8,
        _typed: Option<&str>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("do_class_genocide");
    }

    // C: read.c do_genocide
    pub(crate) fn do_genocide(
        &mut self,
        _how: i32,
        _tries: u8,
        _typed: Option<&str>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("do_genocide");
    }

    // The blessed scroll's chosen armor; `None`: nothing was named.
    // C: part of read.c seffect_destroy_armor
    pub(crate) fn destroy_chosen_armor(
        &mut self,
        _scroll: ItemId,
        _armor: Option<ItemId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("destroy_chosen_armor");
    }

    // The blessed scroll's explosion at `at`; `None`: Escape.
    // C: part of read.c seffect_fire
    pub(crate) fn fire_explodes(
        &mut self,
        _scroll: ItemId,
        _at: Option<Coord>,
        _dam: i32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("fire_explodes");
    }

    // C: potion.c ghost_from_bottle
    pub(crate) fn ghost_from_bottle(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("ghost_from_bottle");
    }

    // C: mon.c kill_genocided_monsters
    pub(crate) fn kill_genocided_monsters(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("kill_genocided_monsters");
    }

    // C: insight.c list_genocided
    pub(crate) fn list_genocided(
        &mut self,
        _defquery: char,
        _ask: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("list_genocided");
    }

    // C: potion.c mongrantswish
    pub(crate) fn mongrantswish(
        &mut self,
        _monp: &mut Option<ActorId>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mongrantswish");
    }

    // C: potion.c peffect_blindness
    pub(crate) fn peffect_blindness(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_blindness");
    }

    // C: potion.c peffect_booze
    pub(crate) fn peffect_booze(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_booze");
    }

    // C: potion.c peffect_confusion
    pub(crate) fn peffect_confusion(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_confusion");
    }

    // C: potion.c peffect_enlightenment
    pub(crate) fn peffect_enlightenment(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_enlightenment");
    }

    // C: potion.c peffect_extra_healing
    pub(crate) fn peffect_extra_healing(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_extra_healing");
    }

    // C: potion.c peffect_full_healing
    pub(crate) fn peffect_full_healing(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_full_healing");
    }

    // C: potion.c peffect_gain_energy
    pub(crate) fn peffect_gain_energy(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_gain_energy");
    }

    // C: potion.c peffect_hallucination
    pub(crate) fn peffect_hallucination(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_hallucination");
    }

    // C: potion.c peffect_healing
    pub(crate) fn peffect_healing(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_healing");
    }

    // C: potion.c peffect_paralysis
    pub(crate) fn peffect_paralysis(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_paralysis");
    }

    // C: potion.c peffect_see_invisible
    pub(crate) fn peffect_see_invisible(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_see_invisible");
    }

    // C: potion.c peffect_sickness
    pub(crate) fn peffect_sickness(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_sickness");
    }

    // C: potion.c peffect_sleeping
    pub(crate) fn peffect_sleeping(&mut self, _otmp: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("peffect_sleeping");
    }

    // C: read.c read_ok
    pub(crate) fn read_ok(&mut self, _obj: Option<ItemId>) -> i32 {
        self.entered_stub("read_ok");
        0
    }

    // C: read.c seffect_amnesia
    pub(crate) fn seffect_amnesia(&mut self, _sobj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("seffect_amnesia");
    }

    // C: read.c seffect_confuse_monster
    pub(crate) fn seffect_confuse_monster(&mut self, _sobj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("seffect_confuse_monster");
    }

    // C: read.c seffect_create_monster
    pub(crate) fn seffect_create_monster(&mut self, _sobj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("seffect_create_monster");
    }

    // C: read.c seffect_destroy_armor
    pub(crate) fn seffect_destroy_armor(&mut self, _sobj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("seffect_destroy_armor");
    }

    // C: read.c seffect_fire
    pub(crate) fn seffect_fire(&mut self, _sobj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("seffect_fire");
    }

    // C: read.c seffect_scare_monster
    pub(crate) fn seffect_scare_monster(&mut self, _sobj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("seffect_scare_monster");
    }

    // C: read.c seffect_taming
    pub(crate) fn seffect_taming(&mut self, _sobj: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("seffect_taming");
    }
}
