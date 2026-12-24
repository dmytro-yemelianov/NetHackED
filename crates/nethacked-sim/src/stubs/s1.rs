//! The stubs that card S1 of M7 ports (the plan's Stubs table).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: spell.c:343 book_cursed
    // not ported: book_cursed (S1)
    pub(crate) fn book_cursed(&mut self, _book: ItemId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("book_cursed");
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
}
