//! Reading (C `read.c` `doread`, `spell.c` `study_book` and `learn`): what
//! the hero is told as she reads, the scroll of remove curse, and what a
//! spellbook teaches.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::{conducts::record_read, SpellKind};
use nethacked_data::{objclass, ItemKindId as K, Skill, WornMask};
use nethacked_i18n::{Messages, Unreadable};
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::{PositionPurpose, TeleportAfter};
use crate::sight::UTrapType;
use crate::u_init::{book_spell, KEEN};
use crate::world::{say, SimulationWorld};

/// C `spellet(spell)`: the spell's letter, `a`-`z`, then `A`-`Z`.
// C: spell.c spellet
fn spellet(spell: usize) -> char {
    let letters = ('a'..='z').chain('A'..='Z');
    letters.into_iter().nth(spell).unwrap_or('?')
}

impl SimulationWorld {
    /// C `Confusion`.
    // C: youprop.h Confusion
    pub(crate) fn confusion(&self) -> bool {
        self.hero.afflictions.transient.confused > 0
    }

    /// `doread` refuses a blind hero what she cannot make out: any spellbook
    /// but the Book of the Dead, and a scroll she never saw. It takes no time.
    // C: read.c doread
    pub(crate) fn cannot_read_blind(&self, obj: &ItemRecord, events: &mut Vec<GameEvent>) -> bool {
        if !self.blind() {
            return false;
        }
        let what = match (obj.class, self.kind_of(obj)) {
            (_, Some(K::SPE_BOOK_OF_THE_DEAD)) => return false,
            (_, Some(K::SPE_NOVEL)) => Unreadable::Novel,
            (ItemClass::Spellbook, _) => Unreadable::Spellbook,
            (ItemClass::Scroll, _) if !obj.obj.dknown => Unreadable::Scroll,
            _ => return false,
        };
        say(events, Messages::blind_cannot_read(what, self.locale));
        true
    }

    /// `can_chant` of the hero. Not modelled: a form without a voice (M7).
    // C: mondata.c can_chant
    fn can_chant(&self) -> bool {
        !self.strangled()
    }

    /// The command `r`: refused under too great a load; what she reads is no
    /// longer just picked up.
    // C: part of `doread` (read.c)
    pub(crate) fn doread(&mut self, idx: usize, events: &mut Vec<GameEvent>) {
        if self.check_capacity(events) {
            return;
        }
        if let Some(&id) = self.invent().get(idx) {
            self.arena.items[id].obj.pickup_prev = false;
        }
        events.extend(self.handle_read(idx));
    }

    /// `doread` up to the effect of the scroll `id`, whose copy is `scroll`:
    /// the hero is literate, the scroll goes, and she is told so. Blank paper
    /// stays, and is all there is to it. Returns C's `gk.known` so far.
    // C: read.c doread, seffect_blank_paper
    pub(crate) fn doread_scroll(
        &mut self,
        id: ItemId,
        scroll: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (blind, otyp) = (self.blind(), self.kind_of(scroll));
        if otyp == Some(K::SCR_BLANK_PAPER) {
            say(events, Messages::scroll_is_blank(blind, self.locale));
            return true;
        }
        record_read(&mut self.conducts);
        let silently = !self.can_chant();
        // "a few scroll feedback messages describe something happening to the
        // scroll itself, so avoid "it disappears" for those"
        let cursed = scroll.buc == Buc::Cursed;
        let stays = otyp == Some(K::SCR_FIRE) || (otyp == Some(K::SCR_REMOVE_CURSE) && cursed);
        let line = Messages::scroll_is_read(blind, stays, silently, self.locale);
        say(events, &line);
        if self.confusion() {
            let halluc = self.hallucination();
            let line = Messages::confused_reading(halluc, silently, self.locale);
            say(events, line);
        }
        // the engine uses the scroll up before its effect, C after it
        self.useup(id);
        false
    }

    /// A scroll of teleportation: to another level if it is cursed or she is
    /// confused. C's `gk.known`; the answer to `level_tele`'s question makes
    /// the type known by itself.
    // C: read.c seffect_teleportation
    pub(crate) fn seffect_teleportation(
        &mut self,
        sobj: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.exercise(Attr::Wis, true, events); // seffects, just for trying
        if self.confusion() || sobj.buc == Buc::Cursed {
            return !self.level_tele(TeleportAfter::Scroll, events);
        }
        // learnscroll is scrolltele's
        self.scrolltele(Some(sobj), PositionPurpose::Teleport, events);
        false
    }

    /// `seffect_remove_curse`: the curses of what the hero uses lift, or with
    /// a blessed scroll those of the whole pack. An object known to be
    /// cursed, and now known not to be, gives the scroll away.
    // C: read.c seffect_remove_curse
    pub(crate) fn seffect_remove_curse(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) {
        let confused = self.confusion();
        let halluc = self.hallucination();
        let line = Messages::remove_curse_feels(halluc, confused, self.locale);
        say(events, line);
        if sobj.buc == Buc::Cursed {
            say(events, Messages::scroll_disintegrates(self.locale));
            return;
        }
        for obj in self.invent() {
            let coin = self.oclass(obj) == Some(ItemClass::Coin);
            if coin || !(sobj.buc == Buc::Blessed || self.remove_curse_finds(obj)) {
                continue;
            }
            // water price varies by curse/bless status
            let water = self.otyp(obj) == Some(K::POT_WATER);
            let shop_h2o = water && self.arena.items[obj].obj.unpaid;
            if confused {
                self.blessorcurse(obj, 2);
                // lose knowledge of this object's curse/bless state
                self.set_bknown(obj, false);
                // blessorcurse() only affects uncursed items so no need to
                // worry about price of water going down
                if shop_h2o && self.arena.items[obj].buc != Buc::Uncursed {
                    self.alter_cost(obj, 0); // price goes up
                }
            } else if self.arena.items[obj].buc == Buc::Cursed {
                if shop_h2o {
                    self.costly_alteration(obj, crate::shk::COST_UNCURS, events);
                }
                self.uncurse(obj);
                if self.bknown(obj) {
                    self.learnscrolltyp(K::SCR_REMOVE_CURSE);
                }
            }
        }
        // not modelled: the steed's saddle (M7), unpunish (M7)
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
            self.buried_ball_to_freedom(events);
            say(events, Messages::clasp_vanishes(self.locale));
        }
    }

    /// Whether `seffect_remove_curse` counts `obj` as in use: worn or
    /// wielded, the alternate weapon in two-weapon combat, what the quiver
    /// is for, or a loadstone.
    // C: read.c seffect_remove_curse
    fn remove_curse_finds(&self, obj: ItemId) -> bool {
        let Some(otyp) = self.otyp(obj) else {
            return self.owornmask(obj).bits() != 0;
        };
        let aside = WornMask::W_BALL.bits() | WornMask::W_ART.bits() | WornMask::W_ARTI.bits();
        let worn = self.owornmask(obj).bits() & !aside != 0;
        let counts = if self.uswapwep() == Some(obj) {
            self.worn.twoweap()
        } else if self.uquiver() == Some(obj) {
            match self.oclass(obj) {
                // mergeable weapon test covers ammo, missiles, spears,
                // daggers & knives
                Some(ItemClass::Weapon) => objclass(otyp.obj_index()).merge,
                Some(ItemClass::Gem) => self.uslinging(),
                _ => false,
            }
        } else {
            true
        };
        // not modelled: a leash in use, obj->leashmon (M7)
        (worn && counts) || otyp == K::LOADSTONE
    }

    /// C `uslinging()`: a sling is wielded. Gems, flint and rocks have the
    /// negated skill, `-P_SLING`.
    // C: obj.h uslinging
    pub(crate) fn uslinging(&self) -> bool {
        let uwep = self.uwep().and_then(|id| self.weapon_obj(id));
        uwep.is_some_and(|w| w.skill == Some((Skill::Sling, false)))
    }

    /// `study_book`, with `learn` at once: the engine has no study time.
    // C: part of `study_book` (spell.c)
    pub(crate) fn study_book(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        // not modelled: a dull book (M7)
        let otyp = self.otyp(book);
        match otyp {
            Some(K::SPE_BLANK_PAPER) => {
                say(events, Messages::spellbook_is_blank(self.locale));
                self.makeknown(K::SPE_BLANK_PAPER);
                return;
            }
            // not modelled: read_tribute, whose passage teaches a novel,
            // and its check_unpaid (M7)
            Some(K::SPE_NOVEL) => return,
            _ => {}
        }
        record_read(&mut self.conducts);
        // not modelled: the spells the engine lacks; one it has stands in (M7)
        let spell = otyp.and_then(book_spell);
        let spell = spell.unwrap_or(SpellKind::CureLightWounds);
        let known = self.known_spells.iter().find(|(s, _)| *s == spell);
        if known.is_some_and(|(_, know)| *know > KEEN / 10) {
            let name = self.spell_of_book(book);
            say(events, &Messages::you_know_spell_well(&name, self.locale));
            self.makeknown_obj(book);
            // not modelled: y_n("Refresh your memory anyway?"), taken as yes
        }
        if self.book_too_hard(book) {
            return self.study_fails(book, events);
        }
        // not modelled: confused_book, for a confused reader (M7)
        say(events, Messages::you_begin_the_runes(false, self.locale));
        self.learn(book, spell, events);
    }

    /// C `OBJ_NAME(objects[booktype])`: "force bolt".
    fn spell_of_book(&self, book: ItemId) -> String {
        let actual = self.obj_view_unobserved(book).typ.actual;
        actual.unwrap_or_else(|| self.arena.items[book].name.clone())
    }

    /// `learn`: the studied book's spell is known, or known better, and so is
    /// the book's type.
    // C: part of `learn` (spell.c)
    fn learn(&mut self, book: ItemId, spell: SpellKind, events: &mut Vec<GameEvent>) {
        self.exercise(Attr::Wis, true, events); // you're studying
        let name = self.spell_of_book(book);
        let known = self.otyp(book).is_none_or(|otyp| self.oc_name_known(otyp));
        // not modelled: a book too faint to read, spestudied (M7)
        match self.known_spells.iter().position(|(s, _)| *s == spell) {
            Some(i) => {
                let keener = self.known_spells[i].1 > 0;
                let line = Messages::your_knowledge_of_spell(&name, known, keener, self.locale);
                say(events, &line);
                self.known_spells[i].1 = KEEN;
                self.exercise(Attr::Wis, true, events); // extra study
            }
            None => {
                // first is always 'a', so no need to mention the letter
                let i = self.known_spells.len();
                let letter = (i > 0).then(|| spellet(i));
                let line = Messages::you_learn_spell(&name, known, letter, self.locale);
                say(events, &line);
                self.known_spells.push((spell, KEEN));
            }
        }
        self.makeknown_obj(book);
        self.check_unpaid(book, events); // C costly
    }

    /// The Book of the Dead is opened: `study_book`'s and `learn`'s lines for
    /// it and the start of `deadbook`, after which the hero knows it.
    // C: part of `deadbook` (spell.c)
    pub(crate) fn deadbook_opens(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        say(events, Messages::you_begin_the_runes(true, self.locale));
        self.exercise(Attr::Wis, true, events); // you're studying
        say(events, Messages::you_turn_the_dead_pages(self.locale));
        self.makeknown(K::SPE_BOOK_OF_THE_DEAD);
        self.observe_object(book); // in case blind now and hasn't been seen yet
        self.set_known(book); // to avoid "_a_ Book of the Dead"
    }
}
