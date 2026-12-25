//! What the marker writes on blank paper (C write.c `dowrite`, from the name
//! she gives on).

use nethacked_arena::ItemId;
use nethacked_core::conducts::record_read;
use nethacked_data::{ItemKindId as K, ObjIdx, RoleId};
use nethacked_i18n::{MarkerLine, Messages, Paper};
use nethacked_types::{Buc, ItemClass, Locale, MAXULEV};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::naming::mungspaces;
use crate::spell::SpellKnowledge;
use crate::world::{say, SimulationWorld};

/// The type she names, and C `by_descr`: by its label or by her own name for
/// it.
#[derive(Clone, Copy)]
struct Wanted {
    otyp: K,
    by_descr: bool,
}

/// `s` without `prefix`, in any case.
fn without<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &s[prefix.len()..])
}

/// The name in what she typed: "scroll of light" is "light", and armour armor.
// C: part of `dowrite` (write.c)
fn typed_name(text: &str) -> String {
    let line = mungspaces(text);
    let nm = without(&line, "scroll ").or_else(|| without(&line, "spellbook "));
    let nm = nm.unwrap_or(&line);
    let nm = without(nm, "of ").unwrap_or(nm);
    match nm.to_ascii_lowercase().find(" armour") {
        Some(at) => mungspaces(&format!("{} armor {}", &nm[..at], &nm[at + 7..])),
        None => nm.to_string(),
    }
}

impl SimulationWorld {
    /// She writes `text` on the blank `paper`; whether it takes the move, as
    /// everything does from here on.
    // not modelled: livelog of the first thing she writes (M8)
    // C: write.c dowrite
    pub(super) fn write_on(
        &mut self,
        pen: ItemId,
        paper: ItemId,
        text: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        let line = mungspaces(text);
        if line.is_empty() || line.starts_with('\u{1b}') {
            return true;
        }
        let book = self.oclass(paper) == Some(ItemClass::Spellbook);
        let word = match book {
            true => Paper::Spellbook,
            false => Paper::Scroll,
        };
        let Some(wanted) = self.type_to_write(&typed_name(text), book) else {
            say(events, &Messages::no_such_paper(word, loc));
            return true;
        };
        if self.cannot_write(wanted, paper, events) {
            return true;
        }
        record_read(&mut self.conducts);
        let new_obj = self.mksobj(wanted.otyp, false, false);
        let bknown = |w: &Self, o: ItemId| w.arena.items[o].obj.bknown;
        let both = bknown(self, paper) && bknown(self, pen);
        self.arena.items[new_obj].obj.bknown = both;
        // shk imposes a flat rate per use, not based on actual charges used
        self.check_unpaid(pen, events);

        let curseval = self.bcsign(pen) + self.bcsign(paper);
        if !self.spends_ink(wanted, pen, paper, events) {
            self.obfree(new_obj);
            return true;
        }
        if !self.writes_it(wanted, book) {
            self.fails_to_write(wanted, paper, book, events);
            self.obfree(new_obj);
            return true;
        }
        // can write scrolls when blind, but requires luck too
        if self.blind() && self.rnl(3) != 0 {
            say(events, MarkerLine::FailBlind.text(loc));
            self.useup(paper);
            self.obfree(new_obj);
            return true;
        }
        self.useup(paper); // use up old scroll / spellbook
        self.has_written(wanted, new_obj, curseval, events);
        true
    }

    /// Whether the marker `pen` has the ink for it, which is spent.
    // C: part of `dowrite` (write.c)
    fn spends_ink(
        &mut self,
        wanted: Wanted,
        pen: ItemId,
        paper: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        let book = self.oclass(paper) == Some(ItemClass::Spellbook);
        // see if there's enough ink
        let basecost = self.write_cost(wanted.otyp);
        if self.spe(pen) < basecost / 2 {
            say(events, MarkerLine::TooDry.text(loc));
            return false;
        }
        let half = basecost / 2;
        let actualcost = self.rn1(half as u32, half);
        self.exercise(Attr::Wis, true, events);
        if self.spe(pen) < actualcost {
            self.marker_dries_out(pen, paper, book, events);
            return false;
        }
        self.set_spe(pen, self.spe(pen) - actualcost);
        true
    }

    /// The scroll or book type called `nm`: by its name or its label, else by
    /// the name she gave a type (one of several at random).
    // C: part of `dowrite` (write.c)
    fn type_to_write(&mut self, nm: &str, book: bool) -> Option<Wanted> {
        let class = match book {
            true => ItemClass::Spellbook,
            false => ItemClass::Scroll,
        };
        // the extra labels that are of no real object have no kind
        let of_class = ObjIdx::all().filter(|i| nethacked_data::objclass(*i).class == class);
        let types: Vec<K> = of_class.filter_map(ObjIdx::kind).collect();
        let mut real = None;
        for &otyp in &types {
            if self.oc_name(otyp).eq_ignore_ascii_case(nm) {
                // spellbooks can only be written by name, so no need to hold
                // out for a better match by description
                if self.oc_name_known(otyp) || book {
                    let by_descr = false;
                    return Some(Wanted { otyp, by_descr });
                }
                real = Some(otyp);
                break;
            }
            let descr = self.oc_descr(otyp);
            if descr.is_some_and(|d| d.eq_ignore_ascii_case(nm)) {
                let by_descr = true;
                return Some(Wanted { otyp, by_descr });
            }
        }
        let mut found = real.map(|otyp| Wanted {
            otyp,
            by_descr: false,
        });
        let mut deferralchance = 0;
        for &otyp in &types {
            let hers = self
                .oc_uname(otyp)
                // typed: what the player wrote (write.c dowrite)
                .is_some_and(|name| name.eq_ignore_ascii_case(nm));
            // the real type is preferred where her name for this one is known
            // to be wrong
            if !hers || (real.is_some() && self.oc_name_known(otyp)) {
                continue;
            }
            deferralchance += 1;
            if self.rn2(deferralchance) == 0 {
                let by_descr = true;
                found = Some(Wanted { otyp, by_descr });
            }
        }
        found
    }

    /// What no marker writes, with what she makes of it.
    // C: part of `dowrite` (write.c)
    fn cannot_write(
        &mut self,
        Wanted { otyp, by_descr }: Wanted,
        paper: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        match otyp {
            K::SCR_BLANK_PAPER | K::SPE_BLANK_PAPER => {
                say(events, MarkerLine::CantWriteThat.text(loc));
                say(events, MarkerLine::Obscene.text(loc));
            }
            K::SPE_NOVEL => {
                let (fanfic, tearup) = (self.rn2(3) == 0, self.rn2(3) == 0);
                let hallu = self.hallucination();
                let line = match fanfic {
                    true => Messages::fan_fiction(tearup, hallu, loc),
                    false => Messages::great_novel(tearup, hallu, loc),
                };
                say(events, line);
                if tearup {
                    say(events, MarkerLine::TearItUp.text(loc));
                    self.useup(paper);
                } else {
                    say(events, MarkerLine::GiveUp.text(loc));
                }
            }
            K::SPE_BOOK_OF_THE_DEAD => say(events, MarkerLine::NoMereAdventurer.text(loc)),
            _ => {
                // can't write unknown spellbooks by description
                let book = self.oclass(paper) == Some(ItemClass::Spellbook);
                if !(by_descr && book && !self.oc_name_known(otyp)) {
                    return false;
                }
                say(events, MarkerLine::NotEnoughInformation.text(loc));
            }
        }
        true
    }

    /// Scrolls disappear, spellbooks don't.
    // C: part of `dowrite` (write.c)
    fn marker_dries_out(
        &mut self,
        pen: ItemId,
        paper: ItemId,
        book: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        self.set_spe(pen, 0);
        say(events, MarkerLine::DriesOut.text(loc));
        if book {
            say(events, MarkerLine::BookLeftUnfinished.text(loc));
        } else {
            say(events, MarkerLine::ScrollUseless.text(loc));
            self.useup(paper);
        }
    }

    /// Whether she knows how to write it: by its name a type she knows, by its
    /// label a scroll she has met, a spell fresh in her mind, or by luck.
    // C: part of `dowrite` (write.c)
    fn writes_it(&mut self, Wanted { otyp, by_descr }: Wanted, book: bool) -> bool {
        let knowledge = match book {
            true => self.known_spell(otyp),
            false => SpellKnowledge::Unknown,
        };
        if self.oc_name_known(otyp)
            || (by_descr && self.oc_encountered(otyp))
            || knowledge == SpellKnowledge::Fresh
        {
            return true;
        }
        let easy =
            (self.role_is(RoleId::Wizard) && !book) || knowledge == SpellKnowledge::GoingStale;
        self.rnl(if easy { 5 } else { 15 }) == 0
    }

    // C: part of `dowrite` (write.c)
    fn fails_to_write(
        &mut self,
        Wanted { otyp, by_descr }: Wanted,
        paper: ItemId,
        book: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let line = match by_descr {
            true => MarkerLine::FailToWrite,
            false => MarkerLine::DontKnowHow,
        };
        say(events, line.text(loc));
        if book {
            say(events, MarkerLine::MyDiary.text(loc));
            return;
        }
        let written = match by_descr {
            true => {
                let descr = self.oc_descr(otyp).unwrap_or_default();
                let cnt = (6 + MAXULEV - self.hero_level()) / 6;
                self.wipeout_text(descr, cnt, 0)
            }
            false => {
                let name = self.arena.actors[self.player_id].name.clone();
                Messages::was_here(&name, loc)
            }
        };
        say(events, &Messages::scroll_disappears(&written, loc));
        self.useup(paper);
    }

    /// The new scroll or book, in her pack.
    // C: part of `dowrite` (write.c)
    fn has_written(
        &mut self,
        Wanted { otyp, by_descr }: Wanted,
        new_obj: ItemId,
        curseval: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        if self.oclass(new_obj) == Some(ItemClass::Spellbook) {
            // acknowledge the change in the object's description
            let descr = self.oc_descr(otyp).unwrap_or_default();
            say(events, &Messages::spellbook_warps(descr, loc));
        }
        self.arena.items[new_obj].buc = match curseval {
            1.. => Buc::Blessed,
            0 => Buc::Uncursed,
            _ => Buc::Cursed,
        };
        if otyp == K::SCR_MAIL {
            self.set_spe(new_obj, 2); // written with marker
        }
        // she knows what she wrote even if blind, but not the label of an
        // undiscovered scroll she wrote by luck
        self.arena.items[new_obj].obj.dknown = false;
        if self.oc_name_known(otyp) || by_descr {
            self.observe_object(new_obj);
        }
        let the = self.aobjnam_observe(new_obj, (loc == Locale::En).then_some("slip"));
        let drop_line = Messages::slips_out_of_grasp(&the, loc);
        self.hold_another_object(new_obj, Some(drop_line), None, events);
    }
}
