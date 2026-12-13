//! What a monster carries (C makemon.c `m_initinv`, `mongets`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{mondata, ItemKindId as K};
use nethacked_types::{Buc, ItemClass};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `m_initinv(mon)` (makemon.c): the armor, tools and gold of a new
    /// monster, by class and species. Stub (C3): nothing.
    // C: makemon.c m_initinv
    pub fn m_initinv(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("m_initinv");
    }

    /// C `mongets(mon, otyp)`: `mon` gets a new `otyp`, changed to suit it: a
    /// demon has nothing blessed, a lawful minion nothing cursed, bad or
    /// rusty, a prince no bad gear. `None` when it merged with what `mon`
    /// carries.
    // C: makemon.c mongets
    pub fn mongets(
        &mut self,
        mon: ActorId,
        otyp: K,
        events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        let rules = Arc::clone(&self.ruleset);
        let otmp = self.mksobj(otyp, true, false);
        let def = rules.monster_for_actor(&self.arena.actors[mon]);
        if def.is_some_and(|d| d.glyph == '&') {
            if self.arena.items[otmp].buc == Buc::Blessed {
                self.curse(otmp);
            }
        } else if def.is_some_and(|d| mondata::is_minion(d) && d.maligntyp > 0) {
            // C is_lminion. not modelled: the god of an `emin` (M5b)
            let item = &mut self.arena.items[otmp];
            if item.buc == Buc::Cursed {
                item.buc = Buc::Uncursed;
            }
            item.enchantment = item.enchantment.max(0);
            (item.proofed, item.erosion, item.obj.oeroded2) = (true, 0, 0);
        } else if def.is_some_and(mondata::is_mplayer) && self.is_sword(Some(otmp)) {
            self.arena.items[otmp].enchantment = 3 + self.rn2(4) as i8;
        }
        self.unique_gear(otmp);
        // leaders don't tolerate inferior quality battle gear
        if def.is_some_and(mondata::is_prince) {
            let item = &mut self.arena.items[otmp];
            match item.class {
                ItemClass::Weapon => item.enchantment = item.enchantment.max(1),
                ItemClass::Armor => item.enchantment = item.enchantment.max(0),
                _ => {}
            }
        }
        (!self.mpickobj(mon, otmp, events)).then_some(otmp)
    }

    /// The three things of the invocation as their owners have them.
    // C: makemon.c mongets
    fn unique_gear(&mut self, otmp: ItemId) {
        let otyp = self.otyp(otmp);
        let item = &mut self.arena.items[otmp];
        match otyp {
            Some(K::CANDELABRUM_OF_INVOCATION) => {
                (item.enchantment, item.obj.age) = (0, 0);
                (item.obj.lamplit, item.buc) = (false, Buc::Uncursed);
            }
            Some(K::BELL_OF_OPENING) => item.buc = Buc::Uncursed,
            Some(K::SPE_BOOK_OF_THE_DEAD) => item.buc = Buc::Cursed,
            _ => {}
        }
    }
}
