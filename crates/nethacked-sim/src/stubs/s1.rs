//! The stubs that card S1 of M7 ports (the plan's Stubs table).

use nethacked_arena::ItemId;
use nethacked_core::engraving::Engraving;
use nethacked_data::ItemKindId;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: spell.c:669 age_spells
    // not ported: age_spells (S1)
    pub(crate) fn age_spells(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("age_spells");
    }

    // C: spell.c:343 book_cursed
    // not ported: book_cursed (S1)
    pub(crate) fn book_cursed(&mut self, _book: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("book_cursed");
    }

    // C: detect.c:106 browse_map
    // not ported: browse_map (S1)
    pub(crate) fn browse_map(
        &mut self,
        _ter_typ: u32,
        _ter_explain: &str,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("browse_map");
    }

    // C: spell.c:189 confused_book
    // not ported: confused_book (S1)
    pub(crate) fn confused_book(
        &mut self,
        _spellbook: ItemId,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("confused_book");
        false
    }

    // C: detect.c:1448 do_vicinity_map
    // not ported: do_vicinity_map (S1)
    pub(crate) fn do_vicinity_map(&mut self, _sobj: Option<ItemId>, _events: &mut Vec<GameEvent>) {
        self.entered_stub("do_vicinity_map");
    }

    // C: engrave.c:231 engr_at
    // not ported: engr_at (S1)
    pub(crate) fn engr_at(&self, _at: Coord) -> Option<&Engraving> {
        self.entered_stub("engr_at");
        None
    }

    // C: potion.c:1428 healup
    // not ported: healup (S1)
    pub(crate) fn healup(
        &mut self,
        _nhp: i32,
        _nxtra: i32,
        _curesick: bool,
        _cureblind: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("healup");
    }

    // C: do.c:2408 legs_in_no_shape
    // not ported: legs_in_no_shape (S1)
    pub(crate) fn legs_in_no_shape(
        &mut self,
        _for_what: &str,
        _by_steed: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("legs_in_no_shape");
    }

    // C: spell.c:2417 num_spells
    // not ported: num_spells (S1)
    pub(crate) fn num_spells(&self) -> i32 {
        self.entered_stub("num_spells");
        0
    }

    // C: detect.c:85 reconstrain_map
    // not ported: reconstrain_map (S1)
    pub(crate) fn reconstrain_map(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("reconstrain_map");
    }

    // C: detect.c:1372 show_map_spot
    // not ported: show_map_spot (S1)
    pub(crate) fn show_map_spot(&mut self, _at: Coord, _cnf: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("show_map_spot");
    }

    // C: zap.c:3480 spell_damage_bonus
    // not ported: spell_damage_bonus (S1)
    pub(crate) fn spell_damage_bonus(&self, dmg: i32) -> i32 {
        self.entered_stub("spell_damage_bonus");
        dmg
    }

    // C: zap.c:3509 spell_hit_bonus
    // not ported: spell_hit_bonus (S1)
    pub(crate) fn spell_hit_bonus(&self, _skill: i32) -> i32 {
        self.entered_stub("spell_hit_bonus");
        0
    }

    // C: spell.c:1385 spelleffects
    // not ported: spelleffects (S1)
    pub(crate) fn spelleffects(
        &mut self,
        _spell_otyp: ItemKindId,
        _atme: bool,
        _force: bool,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("spelleffects");
        0
    }

    // C: steed.c:878 stucksteed
    // not ported: stucksteed (S1)
    pub(crate) fn stucksteed(&mut self, _checkfeeding: bool, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("stucksteed");
        false
    }

    // C: detect.c:70 unconstrain_map
    // not ported: unconstrain_map (S1)
    pub(crate) fn unconstrain_map(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("unconstrain_map");
        false
    }
}
