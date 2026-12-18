//! What a monster carries (C makemon.c `m_initinv`, `mongets`,
//! `mkmonmoney`). The things of each class are in `things`.

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{mondata, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_types::{Buc, ItemClass};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `m_initinv(mon)`: the armor, tools and gold of a new monster, by
    /// class and species, and now and then something to help itself with.
    // not modelled: the Rogue level, where nobody has anything (M6)
    // C: makemon.c m_initinv
    pub fn m_initinv(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.outfit(mon, events, |kit| {
            match kit.def.glyph {
                '@' => kit.human_things(),
                'n' => {
                    kit.get_sometimes(2, K::MIRROR);
                    kit.get_sometimes(2, K::POT_OBJECT_DETECTION);
                }
                'H' => kit.giant_things(),
                'W' if kit.is(M::NAZGUL) => {
                    let ring = kit.w.mksobj(K::RIN_INVISIBILITY, false, false);
                    kit.w.curse(ring);
                    kit.take(ring);
                }
                'L' => kit.lich_things(),
                'M' => kit.get_mostly(7, K::MUMMY_WRAPPING),
                'Q' => kit.schroedingers_box(),
                'l' => {
                    let depth = kit.w.hero_level_difficulty();
                    let amount = kit.w.d(depth as u32, 30);
                    kit.purse(amount);
                }
                '&' => kit.demon_things(),
                'G' => kit.gnome_candle(),
                _ => {}
            }
            // ordinary soldiers rarely have access to magic (or gold :-)
            if !(kit.is(M::SOLDIER) && kit.rn2(13) != 0) {
                kit.magic_and_gold();
            }
        });
    }

    /// C `mkmonmoney(mon, amount)`: a new purse in its pack, none for nothing.
    // C: makemon.c mkmonmoney
    pub(crate) fn mkmonmoney(&mut self, mon: ActorId, amount: u32, events: &mut Vec<GameEvent>) {
        if amount > 0 {
            let gold = self.mksobj(K::GOLD_PIECE, false, false);
            self.arena.items[gold].quantity = amount;
            self.set_own_weight(gold);
            // C add_to_minv, the part of mpickobj that does not ask who sees it
            let mut pack = self.arena.items_carried_by(mon).into_iter();
            if !pack.any(|otmp| self.merged(otmp, gold, events)) {
                let at = ItemLocation::CarriedBy(mon);
                self.arena.set_location(gold, at);
            }
        }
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
