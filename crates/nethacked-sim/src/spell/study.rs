//! Reading a spellbook (C spell.c `study_book`, `learn`): it takes several
//! turns, teaches a spell or refreshes one, and wears the book out.

use nethacked_arena::ItemId;
use nethacked_core::conducts::record_read;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::eyecount;
use nethacked_data::{objclass, ItemKindId as K};
use nethacked_i18n::{makeplural, Messages};
use nethacked_types::Buc;

use super::{Spell, SpellKnowledge, KEEN};
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::occupation::Occupation;
use crate::poly_obj::MAX_SPELL_STUDY;
use crate::question::MagicAsk;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `spellet(spell)`: the spell's letter, `a`-`z`, then `A`-`Z`.
// C: spell.c spellet
pub(crate) fn spellet(spell: usize) -> char {
    let letters = ('a'..='z').chain('A'..='Z');
    letters.into_iter().nth(spell).unwrap_or('?')
}

/// C `objects[otyp].oc_level` of a book.
pub fn book_level(otyp: K) -> u32 {
    objclass(otyp.obj_index()).level as u32
}

impl SimulationWorld {
    /// C `study_book(spellbook)`: she begins with the book or goes on with
    /// it. Whether it takes time.
    // C: spell.c study_book
    pub(crate) fn study_book(&mut self, book: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let Some(otyp) = self.otyp(book) else {
            return false; // a type of the ruleset's own has no spell
        };
        let resumes = self.spells.spbook.delay != 0 && self.spells.spbook.book == Some(book);
        if self.dull_book_bores(book, otyp, resumes, events) {
            return true;
        }
        if resumes && !self.confusion() && otyp != K::SPE_BLANK_PAPER {
            let novel = otyp == K::SPE_NOVEL;
            say(events, Messages::continue_your_efforts(novel, self.locale));
            self.starts_studying(book);
            return true;
        }
        if otyp == K::SPE_BLANK_PAPER {
            say(events, Messages::spellbook_is_blank(self.locale));
            self.makeknown(otyp);
            return true;
        }
        if otyp == K::SPE_NOVEL {
            self.noveltitle(None); // not modelled: novelidx, which novel it is (M8)
                                   // not ported: read_tribute, the novel's text, and what the first
                                   // one she reads teaches (files.c, M8)
            self.entered_stub("read_tribute");
            return true;
        }
        self.spells.spbook.delay = -self.study_time(otyp);
        // check to see if we already know it and want to refresh our memory
        if self.known_spell(otyp) == SpellKnowledge::Fresh {
            let name = self.spell_of_book(book);
            say(events, &Messages::you_know_spell_well(&name, self.locale));
            self.makeknown(otyp);
            let prompt = Messages::refresh_memory(self.locale).into();
            self.ask_magic(MagicAsk::RefreshSpell { book }, prompt, Vec::new());
            return false; // the answer goes on
        }
        self.study_new_book(book, events)
    }

    /// The turns the book `otyp` takes to read.
    // C: part of spell.c study_book
    fn study_time(&self, otyp: K) -> i8 {
        let level = book_level(otyp);
        let oc_delay = self.ruleset.item_by_id(otyp).map_or(0, |def| def.oc_delay);
        let times = match level {
            0..=2 => 1,
            3 | 4 => level - 1,
            5 | 6 => level,
            _ => 8,
        };
        (times * oc_delay) as i8
    }

    /// Attempting to read a dull book may make the hero fall asleep.
    // C: part of spell.c study_book
    fn dull_book_bores(
        &mut self,
        book: ItemId,
        otyp: K,
        resumes: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.confusion() || self.sleep_resistance() || !self.objdescr_is(book, "dull") {
            return false;
        }
        let level = book_level(otyp);
        let mut dullbook = self.rnd(25) as i32 - self.acurr(Attr::Wis);
        // adjust chance if hero stayed awake, got interrupted, retries
        if resumes {
            dullbook -= self.rnd(level) as i32;
        }
        if dullbook <= 0 {
            return false;
        }
        let mut eyes = self.body_part(self.player_id, Part::Eye).to_string();
        if self.youmonst_data().is_some_and(|you| eyecount(you) > 1) {
            eyes = makeplural(&eyes);
        }
        say(events, &Messages::book_is_so_dull(&eyes, self.locale));
        dullbook += self.rnd(2 * level) as i32;
        self.fall_asleep(dullbook as u32, true, events);
        true
    }

    /// `study_book` once she wants the spell of `book`: "Books are often
    /// wiser than their readers (Rus.)". Whether it takes time.
    // C: part of spell.c study_book
    pub(super) fn study_new_book(&mut self, book: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let dead = self.otyp(book) == Some(K::SPE_BOOK_OF_THE_DEAD);
        self.arena.items[book].obj.in_use = true;
        match self.arena.items[book].buc {
            Buc::Cursed if !dead => self.book_too_hard(book, events),
            Buc::Uncursed if !dead => {
                // only wizards know if a spell is too difficult
                let ability = self.read_ability(book);
                let wizard = self.role_is(nethacked_data::RoleId::Wizard);
                if wizard && ability < 20 && !self.confusion() {
                    let very = ability < 12;
                    let prompt = Messages::difficult_book(very, self.locale);
                    self.ask_magic(MagicAsk::DifficultBook { book, very }, prompt, Vec::new());
                    return false; // the answer goes on
                }
                self.study_by_luck(book, events);
            }
            _ => self.study_begins(book, events),
        }
        true
    }

    /// `study_book` of an uncursed book: it's up to random luck now.
    // C: part of spell.c study_book
    pub(super) fn study_by_luck(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        if self.rnd(20) as i32 > self.read_ability(book) {
            self.book_too_hard(book, events);
        } else {
            self.study_begins(book, events);
        }
    }

    /// `study_book`'s end: a confused hero fails, another begins to read.
    // C: spell.c study_book
    fn study_begins(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        if self.confusion() {
            if !self.confused_book(book, events) {
                self.arena.items[book].obj.in_use = false;
            }
            self.rest_of_study_passes();
            return;
        }
        self.arena.items[book].obj.in_use = false;
        let dead = self.otyp(book) == Some(K::SPE_BOOK_OF_THE_DEAD);
        say(events, Messages::you_begin_the_runes(dead, self.locale));
        self.starts_studying(book);
    }

    fn starts_studying(&mut self, book: ItemId) {
        self.spells.spbook.book = Some(book);
        self.moveloop.occupation = Some(Occupation::Studying);
    }

    /// The study time passes with nothing learned: `nomul(delay)`.
    // C: part of spell.c study_book, learn
    pub(crate) fn rest_of_study_passes(&mut self) {
        let delay = std::mem::take(&mut self.spells.spbook.delay);
        self.nomul_wake(delay.unsigned_abs().into(), true);
        self.moveloop.multi_reason = Some(MultiReason::ReadingABook);
    }

    /// C `confused_book(spellbook)`: study while confused. Whether the book
    /// is destroyed.
    // C: spell.c confused_book
    pub(crate) fn confused_book(&mut self, book: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let dead = self.otyp(book) == Some(K::SPE_BOOK_OF_THE_DEAD);
        if self.rn2(3) == 0 && !dead {
            self.arena.items[book].obj.in_use = true; // in case called from learn()
            say(events, Messages::confused_difficulties(self.locale));
            say(events, Messages::tear_the_spellbook(self.locale));
            self.trycall(book);
            self.useup(book);
            return true;
        }
        let next = self.spells.spbook.book == Some(book);
        say(events, Messages::reading_a_line_over(next, self.locale));
        false
    }

    /// C `book_cursed(book)`: `book` has just become cursed; if she reads it,
    /// it interrupts her.
    // C: spell.c book_cursed
    pub(crate) fn book_cursed(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        let cursed = self.arena.items[book].buc == Buc::Cursed;
        let studying = self.moveloop.occupation == Some(Occupation::Studying);
        if cursed && !self.hero_helpless() && studying && self.spells.spbook.book == Some(book) {
            let book_slams = self.tobjnam_en(book, "slam");
            say(events, &Messages::book_slams_shut(&book_slams, self.locale));
            self.set_bknown(book, true);
            self.stop_occupation(events);
        }
    }

    /// C `book_disappears(obj)`: the book she studies is no more.
    // C: spell.c book_disappears
    pub(crate) fn book_disappears(&mut self, obj: ItemId) {
        if self.spells.spbook.book == Some(obj) {
            self.spells.spbook.book = None;
        }
    }

    /// C `learn()`, the occupation of study: whether she is still busy.
    // C: spell.c learn
    pub(crate) fn learn(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let known = |id: &ItemId| self.arena.items.contains_key(*id);
        let Some(book) = self.spells.spbook.book.filter(known) else {
            return false;
        };
        // lenses give 50% faster reading; 33% smaller read time
        if self.spells.spbook.delay != 0 && self.wears_lenses() && self.rn2(2) != 0 {
            self.spells.spbook.delay += 1;
        }
        if self.confusion() {
            // became confused while learning
            self.confused_book(book, events);
            self.spells.spbook.book = None; // no longer studying
            self.rest_of_study_passes();
            return false;
        }
        if self.spells.spbook.delay != 0 {
            self.spells.spbook.delay += 1;
            return true; // still busy
        }
        self.exercise(Attr::Wis, true, events); // you're studying
        let Some(otyp) = self.otyp(book) else {
            return false;
        };
        if otyp == K::SPE_BOOK_OF_THE_DEAD {
            self.deadbook(book, events);
            return false;
        }
        self.learn_spell(book, otyp, events);
        // maybe a demon cursed it
        if self.arena.items[book].buc == Buc::Cursed {
            let gone = self.cursed_book(book, events);
            if self.ending.game.is_some() {
                return false; // C: done() does not come back
            }
            if gone {
                self.useup(book);
                self.spells.spbook.book = None;
                return false;
            }
        }
        self.check_unpaid(book, events); // C costly
        self.spells.spbook.book = None;
        false
    }

    /// Whether her eyewear is a pair of lenses.
    pub(crate) fn wears_lenses(&self) -> bool {
        self.worn.ublindf.and_then(|id| self.otyp(id)) == Some(K::LENSES)
    }

    /// `learn`: the studied book's spell is known, or known better, and so is
    /// the book's type; or the book is too faint and goes blank.
    // C: part of spell.c learn
    fn learn_spell(&mut self, book: ItemId, otyp: K, events: &mut Vec<GameEvent>) {
        let name = self.spell_of_book(book);
        let known = self.oc_name_known(otyp);
        let studied = self.arena.items[book].obj.spestudied;
        let at = self.spell_idx(otyp);
        let faint = match at {
            // a normal book can be read and re-read a total of 4 times
            Some(_) => studied > MAX_SPELL_STUDY,
            // pre-used due to being the product of polymorph
            None => studied >= MAX_SPELL_STUDY,
        };
        if faint {
            say(events, Messages::book_too_faint(at.is_none(), self.locale));
            self.set_otyp(book, K::SPE_BLANK_PAPER);
            // as if polymorph had taken place
            self.arena.items[book].obj.spestudied = self.rn2(studied);
            self.makeknown(K::SPE_BLANK_PAPER);
            return;
        }
        if let Some(i) = at {
            let keener = self.spells.spl_book[i].sp_know != 0;
            let line = Messages::your_knowledge_of_spell(&name, known, keener, self.locale);
            say(events, &line);
            self.spells.spl_book[i].sp_know = KEEN + 1; // incrnknow
            self.arena.items[book].obj.spestudied += 1;
            self.exercise(Attr::Wis, true, events); // extra study
        } else {
            let i = self.spells.spl_book.len();
            self.spells.spl_book.push(Spell {
                sp_id: otyp,
                sp_lev: book_level(otyp),
                sp_know: KEEN + 1,
            });
            self.arena.items[book].obj.spestudied += 1;
            // first is always 'a', so no need to mention the letter
            let letter = (i > 0).then(|| spellet(i));
            let line = Messages::you_learn_spell(&name, known, letter, self.locale);
            say(events, &line);
        }
        self.makeknown(otyp);
    }

    /// C `OBJ_NAME(objects[booktype])`: "force bolt".
    fn spell_of_book(&self, book: ItemId) -> String {
        let actual = self.obj_view_unobserved(book).typ.actual;
        actual.unwrap_or_else(|| self.arena.items[book].name.clone())
    }

    /// The answers to `study_book`'s two questions, and their time.
    // C: part of spell.c study_book
    pub(crate) fn answer_study(&mut self, ask: &MagicAsk, yes: bool, ev: &mut Vec<GameEvent>) {
        let took = match *ask {
            MagicAsk::RefreshSpell { book } => yes && self.study_new_book(book, ev),
            MagicAsk::DifficultBook { book, .. } => {
                if yes {
                    self.study_by_luck(book, ev);
                } else {
                    self.arena.items[book].obj.in_use = false;
                }
                true
            }
            _ => false,
        };
        if took {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// `doread` of a spellbook she can see.
    // C: part of read.c doread
    pub(crate) fn doread_book(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        // Actions required to win the game aren't counted towards conduct;
        // novel conduct is handled in read_tribute
        let aside = [K::SPE_BOOK_OF_THE_DEAD, K::SPE_NOVEL, K::SPE_BLANK_PAPER];
        if self.otyp(book).is_none_or(|otyp| !aside.contains(&otyp)) {
            record_read(&mut self.conducts);
        }
        if self.study_book(book, events) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }
}
