//! A spellbook that is too hard for the hero (C `spell.c` `study_book`): what
//! it does to her (`cursed_book`), the time it takes and what is left of it.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{objclass, ItemKindId as K};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::elements::{ErodeType, EF_GREASE, EF_VERBOSE};
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// "Books are often wiser than their readers (Rus.)": a cursed book is
    /// too hard, an uncursed one by the hero's wits and luck, a blessed one
    /// never.
    // C: part of `study_book` (spell.c)
    pub(super) fn book_too_hard(&mut self, book: ItemId) -> bool {
        let Some(otyp) = self.otyp(book) else {
            return false; // a type of the ruleset's own has no level
        };
        match self.arena.items[book].buc {
            Buc::Blessed => return false,
            Buc::Cursed => return true,
            Buc::Uncursed => {}
        }
        // uncursed - chance to fail
        let lenses = self.worn.ublindf.and_then(|id| self.otyp(id)) == Some(K::LENSES);
        let level = i32::from(objclass(otyp.obj_index()).level);
        let read_ability = self.acurr(Attr::Int) + 4 + self.hero_level() as i32 / 2 - 2 * level
            + if lenses { 2 } else { 0 };
        // not modelled: y_n("This spellbook is difficult to comprehend.
        // Continue?") of a Wizard, taken as yes (M7)
        self.rnd(20) as i32 > read_ability // it's up to random luck now
    }

    /// The hero fails to learn from `book`: it does its worst, the study time
    /// passes all the same, and it may crumble.
    // C: part of `study_book` (spell.c)
    pub(super) fn study_fails(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        let Some(otyp) = self.otyp(book) else {
            return;
        };
        let level = objclass(otyp.obj_index()).level as u32;
        let gone = self.cursed_book(book, level, events);
        if self.ending.game.is_some() {
            return; // C: done() does not come back
        }
        let oc_delay = self.ruleset.item_by_id(otyp).map_or(0, |def| def.oc_delay);
        let delay = oc_delay
            * match level {
                1 | 2 => 1,
                3 | 4 => level - 1,
                5 | 6 => level,
                _ => 8,
            };
        self.nomul_wake(delay, true); // study time
        self.moveloop.multi_reason = Some(MultiReason::ReadingABook);
        if gone || self.rn2(3) == 0 {
            if !gone {
                say(events, Messages::spellbook_crumbles(self.locale));
            }
            self.trycall(book);
            self.useup(book);
        } else {
            self.arena.items[book].obj.in_use = false;
        }
    }

    /// What a book of that level does to a reader it is too hard for. True:
    /// the caller destroys it. C's last case, `rndcurse`, would need a level
    /// above 7.
    // C: spell.c cursed_book
    fn cursed_book(&mut self, book: ItemId, level: u32, events: &mut Vec<GameEvent>) -> bool {
        match self.rn2(level) {
            0 => {
                say(events, Messages::you_feel_a_wrench(self.locale));
                self.tele(events); // teleport him
            }
            1 => {
                say(events, Messages::you_feel_threatened(false, self.locale));
                self.aggravate(events);
            }
            2 => {
                self.hero.afflictions.transient.blinded += self.rn1(100, 250) as u32;
                // not modelled: the line of the Eyes of the Overworld (M7)
                if self.blind() {
                    let halluc = self.hallucination();
                    say(events, Messages::darkness_falls(halluc, self.locale));
                }
            }
            3 => self.take_gold(events),
            4 => {
                say(events, Messages::runes_too_much(self.locale));
                self.hero.afflictions.transient.confused += self.rn1(7, 16) as u32;
            }
            5 => self.contact_poison(book, events),
            _ => {
                self.book_radiates(events);
                return true;
            }
        }
        false
    }

    /// The hero's gold is gone.
    // C: sit.c take_gold
    pub(crate) fn take_gold(&mut self, events: &mut Vec<GameEvent>) {
        let mut lost_money = std::mem::take(&mut self.player_gold) > 0;
        for otmp in self.invent() {
            if self.oclass(otmp) == Some(ItemClass::Coin) {
                lost_money = true;
                self.useupall(otmp);
            }
        }
        say(events, Messages::gold_is_taken(lost_money, self.locale));
    }

    /// The fifth case of `cursed_book`.
    // C: spell.c cursed_book, attrib.c poison_strdmg
    fn contact_poison(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        say(events, Messages::book_has_contact_poison(self.locale));
        if let Some(uarmg) = self.worn_in(ArmorSlot::Gloves) {
            let flags = EF_GREASE | EF_VERBOSE;
            self.erode_obj(uarmg, Some("gloves"), ErodeType::Corrode, flags, events);
            return;
        }
        let (strloss, dmg) = if self.poison_resistance() {
            (self.rn1(2, 1), self.rnd(6))
        } else {
            (self.rn1(4, 3), self.rnd(10))
        };
        let killer = Killer::an("contact-poisoned spellbook");
        self.arena.items[book].obj.in_use = false; // death should not destroy the book
        self.poison_strdmg(strloss, dmg as i32, killer, events);
    }

    /// The sixth case of `cursed_book`, after which the book is gone.
    // C: spell.c cursed_book
    fn book_radiates(&mut self, events: &mut Vec<GameEvent>) {
        let unharmed = self.antimagic();
        say(events, Messages::book_radiates(unharmed, self.locale));
        if !unharmed {
            let dmg = 2 * self.rnd(10) as i32 + 5;
            let dmg = maybe_half_phys(dmg, self.half_physical_damage());
            self.losehp(dmg, Killer::an("exploding rune"), events);
        }
    }
}
