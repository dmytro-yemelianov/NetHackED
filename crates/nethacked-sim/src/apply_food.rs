//! The book flipped through, the pie, the royal jelly and the unicorn horn (C apply.c).

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, Prop};
use nethacked_i18n::{FoodToolLine, Messages};
use nethacked_types::{AttackType, Buc, DamageType};

use crate::afflict::{SICK_ALL, SICK_NONVOMITABLE};
use crate::engulf::attacktype_fordmg;
use crate::events::GameEvent;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::poly_obj::MAX_SPELL_STUDY;
use crate::question::{Chosen, Getobj, GetobjOk, ItemsAsk};
use crate::shk::COST_SPLAT;
use crate::world::{say, SimulationWorld};
use crate::Attr;

/// The troubles a unicorn horn may cure, in the order C looks for them.
const HORN_CURES: [Prop; 7] = [
    Prop::Sick,
    Prop::Blinded,
    Prop::Halluc,
    Prop::Vomiting,
    Prop::Confusion,
    Prop::Stunned,
    Prop::Deaf,
];

impl SimulationWorld {
    /// C `flip_through_book(obj)`: what the pages of a book she applies are
    /// like; whether it took the move.
    // not modelled: hcolor, the colour a hallucinating hero sees (M8)
    // C: apply.c flip_through_book
    pub(crate) fn flip_through_book(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        use FoodToolLine as L;
        let loc = self.locale;
        if self.plight.uinwater {
            say(events, L::SoggyPages.text(loc));
            return false;
        }
        let book = self.thesimpleoname(obj);
        say(events, &Messages::flip_through_pages(&book, loc));
        let (blind, halluc, otyp) = (self.blind(), self.hallucination(), self.otyp(obj));
        let line = if otyp == Some(K::SPE_BOOK_OF_THE_DEAD) {
            if !self.deaf() {
                self.hear_line(|you| Messages::hears_pages(you, halluc, loc), events);
                return true;
            }
            match blind {
                false => Messages::pages_glow_red(loc),
                true => L::PagesTremble.text(loc),
            }
        } else if blind {
            match halluc {
                true => L::PagesFreshlyPicked.text(loc),
                false => L::PagesRough.text(loc),
            }
        } else if otyp == Some(K::SPE_BLANK_PAPER) {
            self.makeknown(K::SPE_BLANK_PAPER);
            match halluc {
                true => L::BlankNoPlot.text(loc),
                false => L::BlankBook.text(loc),
            }
        } else if halluc {
            L::AnimatedInitials.text(loc)
        } else if otyp == Some(K::SPE_NOVEL) {
            L::NovelInteresting.text(loc)
        } else {
            let fade = self.arena.items[obj].obj.spestudied.min(MAX_SPELL_STUDY);
            let magical = otyp.is_some_and(|k| self.oc_magic(k));
            say(events, &Messages::book_ink(magical, fade as usize, loc));
            return true;
        };
        say(events, line);
        true
    }

    /// C `use_cream_pie(obj)`: she puts her face into it. It takes no time.
    // C: apply.c use_cream_pie
    pub(crate) fn use_cream_pie(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        use FoodToolLine as L;
        let (loc, wasblind) = (self.locale, self.blind());
        let wascreamed = self.plight.ucreamed != 0;
        let several = self.arena.items[obj].quantity > 1;
        let obj = match several {
            true => self.splitobj(obj, 1),
            false => obj,
        };
        if self.hallucination() {
            say(events, L::Facial.text(loc));
        } else {
            let pie = self.xname_observe(obj);
            say(events, &Messages::immerse_face(&pie, several, loc));
        }
        if self.can_blnd_obj(self.player_id, obj) {
            let blindinc = self.rnd(25);
            self.plight.ucreamed += blindinc;
            let old = self.hero.afflictions.transient.blinded;
            self.make_blinded(old.saturating_add(blindinc), false, events);
            let line = match (self.blind() && !wasblind, wascreamed) {
                (true, _) => L::CantSeeThroughGoop,
                (false, true) => L::MoreGoop,
                (false, false) => L::Goop,
            };
            say(events, line.text(loc));
        }
        self.setnotworn(obj);
        // useup() is appropriate, but we want costly_alteration()'s message
        self.costly_alteration(obj, COST_SPLAT, events);
        self.obj_extract_self(obj);
        self.delobj(obj, events);
        false
    }

    /// C `jelly_ok(obj)`: `getobj`'s callback for what royal jelly is
    /// rubbed on.
    // C: apply.c jelly_ok
    pub fn jelly_ok(&self, obj: ItemId) -> GetobjOk {
        match self.otyp(obj) {
            Some(K::EGG) => GetobjOk::Suggest,
            _ => GetobjOk::Exclude,
        }
    }

    /// C `getobj("rub the royal jelly on", jelly_ok, GETOBJ_PROMPT)`.
    // C: part of `use_royal_jelly` (apply.c)
    fn jelly_getobj() -> Getobj {
        Getobj {
            word: "rub the royal jelly on",
            ok: Self::jelly_ok,
            gold: GetobjOk::Exclude,
            hands: GetobjOk::Exclude,
            allowcnt: false,
        }
    }

    /// Takes one lump out of the pack and asks what it is rubbed on; the
    /// answer takes the move.
    // C: apply.c use_royal_jelly
    pub(crate) fn use_royal_jelly(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let split_from = (self.arena.items[obj].quantity > 1).then_some(obj);
        let jelly = match split_from {
            Some(stack) => self.splitobj(stack, 1),
            None => obj,
        };
        // remove from inventory so that it won't be offered as a choice to
        // rub on itself
        self.freeinv(jelly, events);
        let prompt = self.getobj_question(&Self::jelly_getobj());
        let ask = ItemsAsk::JellyWhat { jelly, split_from };
        self.ask_items(ask, prompt, Vec::new());
        false
    }

    /// The answer to "What do you want to rub the royal jelly on?"; `false`:
    /// C asks again. A refusal gives a lump that was no part of a stack back.
    // C: apply.c use_royal_jelly
    pub(crate) fn jelly_picked(
        &mut self,
        jelly: ItemId,
        split_from: Option<ItemId>,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let eobj = match self.getobj_answer(&Self::jelly_getobj(), reply, events) {
            Chosen::Again => return false,
            Chosen::Object(eobj) => eobj,
            Chosen::Hands | Chosen::Nothing | Chosen::Gold => {
                match split_from {
                    // C's unsplitobj() gives up on an object that is free, as
                    // this lump is since freeinv(): it is lost
                    Some(_) => self.obfree(jelly),
                    // this lump was already separate; prevent merge
                    None => _ = self.addinv_nomerge(jelly, events),
                }
                self.applied(jelly, false, events);
                return true;
            }
        };
        let name = self.yname_observe(eobj);
        say(events, &Messages::smear_royal_jelly(&name, self.locale));
        if self.otyp(eobj) == Some(K::EGG) {
            self.jelly_on_egg(jelly, eobj, events);
        } else {
            say(events, Messages::nothing_happens(self.locale));
        }
        // not useup() because we've already done freeinv()
        self.setnotworn(jelly);
        self.obfree(jelly);
        self.applied(jelly, true, events);
        true
    }

    /// The jelly makes a killer bee's egg a queen's, and starts the time of
    /// an egg; a cursed one kills it.
    // C: part of `use_royal_jelly` (apply.c)
    fn jelly_on_egg(&mut self, jelly: ItemId, eobj: ItemId, events: &mut Vec<GameEvent>) {
        let species = self.corpsenm(eobj);
        let bee =
            species.and_then(|m| self.ruleset.monsters[m].id) == Some(MonsterSpeciesId::KILLER_BEE);
        if bee {
            let queen = self.species_index(MonsterSpeciesId::QUEEN_BEE);
            self.put_corpsenm(eobj, queen);
        }
        let egg = ObjectTimerTarget::Active(eobj);
        let egg_is_timed = |w: &Self| w.peek_timer(ObjectTimerKind::HatchEgg, egg) != 0;
        let was_timed = egg_is_timed(self);
        let buc = self.arena.items[jelly].buc;
        let quivers = if buc == Buc::Cursed {
            was_timed || bee
        } else {
            if species.is_some() {
                if !was_timed {
                    self.attach_egg_hatch_timeout(eobj, 0);
                }
                // blessed royal jelly will make the hatched creature think
                // you're the parent - but has no effect if you laid the egg
                if buc == Buc::Blessed && self.spe(eobj) == 0 {
                    self.set_spe(eobj, 2);
                }
            }
            (egg_is_timed(self) && !was_timed) || self.spe(eobj) == 2 || bee
        };
        if quivers {
            let name = self.xname_observe(eobj);
            let (many, feebly) = (self.is_plural(eobj), buc == Buc::Cursed);
            say(
                events,
                &Messages::egg_quivers(&name, many, feebly, self.locale),
            );
        } else {
            say(events, Messages::nothing_seems_to_happen(self.locale));
        }
        if buc == Buc::Cursed {
            self.kill_egg(eobj);
        }
    }

    /// C `use_unicorn_horn(optr)`: a cursed horn brings one trouble, another
    /// cures some of those that pass with time. Without `obj` it is a magic
    /// that works as an uncursed horn does.
    // C: apply.c use_unicorn_horn
    pub(crate) fn use_unicorn_horn(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let buc = obj.map(|o| self.arena.items[o].buc);
        if let (Some(obj), Some(Buc::Cursed)) = (obj, buc) {
            return self.cursed_horn(obj, events);
        }
        let mut troubles: Vec<Prop> = HORN_CURES
            .into_iter()
            .filter(|&p| self.horn_can_cure(p))
            .collect();
        if troubles.is_empty() {
            return say(events, Messages::nothing_happens(self.locale));
        }
        self.shuffle_int_array(&mut troubles);
        let sides = if buc == Some(Buc::Blessed) { 4 } else { 2 };
        let most = self.d(2, sides);
        let val_limit = (self.rn2(most) as usize).min(troubles.len());
        for &trouble in &troubles[..val_limit] {
            match trouble {
                Prop::Sick => self.make_sick(0, None, true, SICK_ALL, events),
                Prop::Blinded => self.make_blinded(self.plight.ucreamed, true, events),
                Prop::Halluc => _ = self.make_hallucinated(0, true, events),
                Prop::Vomiting => self.make_vomiting(0, true, events),
                Prop::Confusion => self.make_confused(0, true, events),
                Prop::Stunned => self.make_stunned(0, true, events),
                _ => self.make_deaf(0, true, events),
            }
        }
        if val_limit == 0 {
            say(events, Messages::nothing_seems_to_happen(self.locale));
        }
    }

    /// C `H<p> & TIMEOUT`.
    fn timeout_left(&self, p: Prop) -> u32 {
        let t = &self.hero.afflictions.transient;
        match p {
            Prop::Blinded => t.blinded,
            Prop::Halluc => t.hallucinating,
            Prop::Confusion => t.confused,
            Prop::Stunned => t.stunned,
            _ => self.uprop(p).intrinsic & TIMEOUT,
        }
    }

    /// C `TimedTrouble(P)`: a trouble that only passes with time. Goop on
    /// the face, or an engulfer that blinds, the horn does not help against.
    // C: part of `use_unicorn_horn` (apply.c)
    fn horn_can_cure(&self, p: Prop) -> bool {
        let lasting = self.uprop(p).intrinsic & !TIMEOUT != 0;
        let left = if lasting { 0 } else { self.timeout_left(p) };
        if p != Prop::Blinded {
            return left > 0;
        }
        let engulfer = self.engulfer().and_then(|m| self.mdat(m));
        let blinds = engulfer.is_some_and(|d| {
            attacktype_fordmg(d, AttackType::Engulf, Some(DamageType::Blind)).is_some()
        });
        left > self.plight.ucreamed && !blinds
    }

    /// What a cursed horn does to her.
    // C: part of `use_unicorn_horn` (apply.c)
    fn cursed_horn(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let lcount = self.rn1(90, 10) as u32;
        // case 6 is half as likely as the others
        let what = HORN_CURSES[(self.rn2(13) / 2) as usize];
        let longer = self.timeout_left(what).saturating_add(lcount);
        match what {
            Prop::Sick => {
                let time = match self.timeout_left(what) {
                    0 => self.rn1(self.acurr(Attr::Con).max(0) as u32, 20),
                    left => (left / 3 + 1) as i32,
                };
                let name = self.xname_observe(obj);
                let (time, cause) = (i64::from(time), Some(name.as_str()));
                self.make_sick(time, cause, true, SICK_NONVOMITABLE, events);
            }
            Prop::Blinded => self.make_blinded(longer, true, events),
            Prop::Confusion => {
                if !self.confusion() {
                    let line = match self.hallucination() {
                        true => FoodToolLine::SuddenlyTrippy,
                        false => FoodToolLine::SuddenlyConfused,
                    };
                    say(events, line.text(loc));
                }
                self.make_confused(longer, true, events);
            }
            Prop::Stunned => self.make_stunned(longer, true, events),
            Prop::Vomiting if self.uprop(what).intrinsic != 0 => self.vomit(events),
            Prop::Vomiting => self.make_vomiting(14, false, events),
            Prop::Halluc => _ = self.make_hallucinated(longer, true, events),
            _ => {
                if self.deaf() {
                    // make_deaf() won't give feedback when already deaf
                    say(events, Messages::nothing_seems_to_happen(loc));
                }
                self.make_deaf(longer.into(), true, events);
            }
        }
    }
}

/// The cases of a cursed horn, in C's order.
const HORN_CURSES: [Prop; 7] = [
    Prop::Sick,
    Prop::Blinded,
    Prop::Confusion,
    Prop::Stunned,
    Prop::Vomiting,
    Prop::Halluc,
    Prop::Deaf,
];
