//! A spellbook that is too hard for the hero (C `spell.c` `study_book`): what
//! it does to her (`cursed_book`), the time it takes and what is left of it.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::objclass;
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use crate::attributes::Attr;
use crate::elements::{ErodeType, EF_GREASE, EF_VERBOSE};
use crate::end::Killer;
use crate::events::GameEvent;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// How well she reads the uncursed `book`.
    // C: part of `study_book` (spell.c)
    pub(crate) fn read_ability(&self, book: ItemId) -> i32 {
        let level = self
            .otyp(book)
            .map_or(0, |k| i32::from(objclass(k.obj_index()).level));
        let lenses = if self.wears_lenses() { 2 } else { 0 };
        self.acurr(Attr::Int) + 4 + self.hero_level() as i32 / 2 - 2 * level + lenses
    }

    /// The hero fails to learn from `book`: it does its worst, the study time
    /// passes all the same, and it may crumble.
    // C: part of `study_book` (spell.c)
    pub(crate) fn book_too_hard(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        let gone = self.cursed_book(book, events);
        if self.ending.game.is_some() {
            return; // C: done() does not come back
        }
        self.rest_of_study_passes();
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
    pub(crate) fn cursed_book(&mut self, book: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let level = self
            .otyp(book)
            .map_or(1, |k| objclass(k.obj_index()).level as u32);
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
                let blinded = self.hero.afflictions.transient.blinded;
                let more = self.rn1(100, 250) as u32;
                self.make_blinded(blinded + more, true, events);
            }
            3 => self.take_gold(events),
            4 => {
                say(events, Messages::runes_too_much(self.locale));
                let confused = self.hero.afflictions.transient.confused;
                let more = self.rn1(7, 16) as u32;
                self.make_confused(confused + more, false, events);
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
        // death should not destroy the book
        let was_in_use = std::mem::take(&mut self.arena.items[book].obj.in_use);
        self.poison_strdmg(strloss, dmg as i32, killer, events);
        self.arena.items[book].obj.in_use = was_in_use;
    }

    /// The sixth case of `cursed_book`, after which the book is gone.
    // C: spell.c cursed_book
    fn book_radiates(&mut self, events: &mut Vec<GameEvent>) {
        let unharmed = self.antimagic();
        let face = self.body_part(self.player_id, Part::Face);
        say(
            events,
            &Messages::book_radiates(unharmed, face, self.locale),
        );
        if !unharmed {
            let dmg = 2 * self.rnd(10) as i32 + 5;
            let dmg = maybe_half_phys(dmg, self.half_physical_damage());
            self.losehp(dmg, Killer::an("exploding rune"), events);
        }
    }
}
