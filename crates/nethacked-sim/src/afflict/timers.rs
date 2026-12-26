//! The hero's three fatal timers: petrification, sliming and illness (C
//! potion.c `make_stoned`, `make_slimed`, `make_sick`; timeout.c
//! `stoned_dialogue`, `slime_dialogue`, `sickness_dialogue`,
//! `burn_away_slime` and nh_timeout's STONED, SLIMED and SICK cases).
//!
//! C keeps `Stoned` and `Slimed` in `u.uprops[]`; this engine keeps them in
//! `hero.afflictions` (`petrification`, `sliming`), as it keeps the other
//! affliction timers. `Sick` is `u.uprops[SICK]`, with `plight.usick_type`.

use nethacked_arena::MApType;
use nethacked_data::mondata::{nolimbs, type_is_pname};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_data::Prop;
use nethacked_i18n::grammar::the;
use nethacked_i18n::Messages;
use nethacked_types::{PetrificationState, SlimingState};

use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::wish::names::name_to_mon;
use crate::world::{say, SimulationWorld};

/// C `SICK_VOMITABLE` (you.h:399): food poisoning.
pub const SICK_VOMITABLE: i32 = 0x01;
/// C `SICK_NONVOMITABLE` (you.h:400): illness.
pub const SICK_NONVOMITABLE: i32 = 0x02;
/// C `SICK_ALL` (you.h:401).
pub const SICK_ALL: i32 = 0x03;

impl SimulationWorld {
    /// C `Stoned & TIMEOUT`: the turns of petrification left, 0 for none.
    pub fn stoned_left(&self) -> i64 {
        let p = self.hero.afflictions.petrification.as_ref();
        p.map_or(0, |p| i64::from(p.turns_remaining))
    }

    /// C `Slimed & TIMEOUT`.
    pub fn slimed_left(&self) -> i64 {
        let s = self.hero.afflictions.sliming.as_ref();
        s.map_or(0, |s| i64::from(s.turns_remaining))
    }

    /// C `Sick & TIMEOUT`.
    pub fn sick_left(&self) -> i64 {
        i64::from(self.uprop(Prop::Sick).intrinsic & TIMEOUT)
    }

    /// C `set_itimeout(&Stoned, t)` or `(&Slimed, t)`, for `p` either.
    pub(crate) fn set_body_timer(&mut self, p: Prop, t: i64) {
        let turns_remaining = t.clamp(0, i64::from(u8::MAX)) as u8;
        let a = &mut self.hero.afflictions;
        match p {
            Prop::Stoned => {
                a.petrification = (t > 0).then_some(PetrificationState { turns_remaining })
            }
            _ => a.sliming = (t > 0).then_some(SlimingState { turns_remaining }),
        }
    }

    /// C `nolimbs(youmonst.data)`: the hero's form has no limbs.
    fn hero_nolimbs(&self) -> bool {
        self.youmonst_data().is_some_and(nolimbs)
    }

    /// C `if (gm.multi > 0) nomul(0);`.
    pub(crate) fn stop_count(&mut self) {
        if self.moveloop.multi > 0 {
            self.nomul();
        }
    }

    /// C's `(HDeaf & TIMEOUT) > 0L && (HDeaf & TIMEOUT) < 5L` then
    /// `set_itimeout(&HDeaf, 5L)`: no "you can hear again" at the end.
    fn hold_deafness(&mut self) {
        let deaf = self.uprop(Prop::Deaf).intrinsic & TIMEOUT;
        if deaf > 0 && deaf < 5 {
            self.set_itimeout(Prop::Deaf, 5);
        }
    }

    /// C `stoned_dialogue()`: the lines of the last five turns of
    /// petrification and what they do.
    // C: timeout.c stoned_dialogue
    pub(crate) fn stoned_dialogue(&mut self, events: &mut Vec<GameEvent>) {
        let i = self.stoned_left();
        if (1..=5).contains(&i) {
            let text = Messages::stoned_text(i, self.hero_nolimbs(), self.locale);
            say(events, &text);
        }
        match i {
            5 => {
                self.hero_props.get_mut(Prop::Fast).intrinsic = 0; // C HFast = 0L
                self.stop_count();
            }
            4 => {
                if !self.Popeye(Prop::Stoned) {
                    self.stop_occupation(events);
                }
                self.stop_count();
            }
            3 => {
                self.stop_occupation(events);
                // C nomul(-3), "getting stoned", You_can_move_again
                self.nomul_wake(3, true);
                self.moveloop.multi_reason = Some(MultiReason::GettingStoned);
                // "your limbs have turned to stone"; a rider's wounded legs are her steed's
                if self.usteed().is_none() {
                    self.heal_legs(2, events);
                }
            }
            2 => {
                self.hold_deafness();
                self.make_vomiting(0, false, events);
                if self.slimed_left() != 0 {
                    self.make_slimed(0, None, events);
                }
            }
            _ => {}
        }
        self.exercise(Attr::Dex, false, events);
    }

    /// C `slime_dialogue()`: the lines of the last ten turns of sliming.
    // C: timeout.c slime_dialogue
    pub(crate) fn slime_dialogue(&mut self, events: &mut Vec<GameEvent>) {
        let t = self.slimed_left();
        let i = t / 2;
        if t == 1 {
            // display as green slime during "You have become green slime."
            let you = &mut self.arena.actors[self.player_id].mon;
            you.pose(MApType::Monster, u32::from(M::GREEN_SLIME.0));
        }
        if t % 2 != 0 && (0..5).contains(&i) {
            let what = match i {
                // not modelled: hcolor's hallucinated colour (display RNG, M8)
                4 => Messages::slime_green(self.locale).to_string(),
                // not modelled: rndmonnam under Hallucination (display RNG, M8)
                0 | 1 => nethacked_i18n::grammar::an(Messages::green_slime(self.locale)),
                _ => String::new(),
            };
            if i != 4 || !self.blind() {
                let text = Messages::slime_text(i, &what, self.hero_nolimbs(), self.locale);
                say(events, &text);
            }
        }
        match i {
            3 => {
                self.hero_props.get_mut(Prop::Fast).intrinsic = 0; // C HFast = 0L
                if !self.Popeye(Prop::Slimed) {
                    self.stop_occupation(events);
                }
                self.stop_count();
            }
            2 => self.hold_deafness(),
            1 if self.stoned_left() != 0 => self.make_stoned(0, None, 0, None, events),
            _ => {}
        }
        self.exercise(Attr::Dex, false, events);
    }

    /// C `sickness_dialogue()`: every other turn of the last six.
    // C: timeout.c sickness_dialogue
    pub(crate) fn sickness_dialogue(&mut self, events: &mut Vec<GameEvent>) {
        let j = self.sick_left();
        let i = j / 2;
        if (1..=3).contains(&i) && j % 2 != 0 {
            let food = i32::from(self.plight.usick_type) & SICK_NONVOMITABLE == 0;
            // not modelled: "  She is inviting you in." under Hallucination:
            // mhe's hallucinated pronoun is drawn on the display RNG (M8)
            let text = Messages::sickness_text(i, food, None, self.locale);
            say(events, &text);
        }
        self.exercise(Attr::Con, false, events);
    }

    /// nh_timeout's STONED case: the hero is a statue.
    // C: timeout.c nh_timeout (STONED)
    pub(crate) fn stoned_timed_out(&mut self, events: &mut Vec<GameEvent>) {
        let kptr = self.dealloc_killer(Prop::Stoned);
        let killer = kptr.filter(|k| !k.name.is_empty());
        let killer = killer.unwrap_or_else(|| Killer::bare("killed by petrification"));
        // not modelled: done_timeout's I_SPECIAL, read by the final disclosure (M8)
        events.extend(self.end_game(EndHow::Stoning, killer));
    }

    /// C `slimed_to_death(kptr)`: the hero is a green slime.
    // C: timeout.c slimed_to_death
    pub(crate) fn slimed_to_death(&mut self, events: &mut Vec<GameEvent>) {
        let kptr = self.dealloc_killer(Prop::Slimed);
        let Some(slime) = self.species_index(M::GREEN_SLIME) else {
            return;
        };
        if self.hero.upolyd() && self.hero.umonnum == slime {
            return;
        }
        let killer = kptr.filter(|k| !k.name.is_empty());
        let killer = killer.unwrap_or_else(|| Killer::bare("turned into green slime"));
        // temporarily ungenocide if necessary; the form's light needs no
        // bookkeeping here
        let genocided = self.is_genod(slime);
        let green = nethacked_data::MonsterSpeciesId::GREEN_SLIME;
        let kept = self.mvflags(green) & crate::mvitals::G_GENOD;
        self.clear_mvflags(green, kept);
        self.polymon(slime as i32, events);
        self.add_mvflags(green, kept);
        events.extend(self.end_game(EndHow::TurnedSlime, killer));
        if genocided && self.ending.game.is_none() {
            // life-saved; even so, hero still has turned into green slime
            say(events, Messages::slime_genocided(self.locale));
            // die again; no possibility of amulet this time
            events.extend(self.end_game(EndHow::Genocided, Killer::by("slimicide")));
        }
    }

    /// nh_timeout's SICK case: food poisoning may pass, illness kills.
    // C: timeout.c nh_timeout (SICK)
    pub(crate) fn sick_timed_out(&mut self, events: &mut Vec<GameEvent>) {
        let usick = i32::from(self.plight.usick_type);
        if usick & SICK_NONVOMITABLE == 0 && self.rn2(100) < self.acurr(Attr::Con) as u32 {
            say(events, Messages::illness_ends(false, self.locale));
            self.make_sick(0, None, false, SICK_ALL, events);
            self.exercise(Attr::Con, false, events);
            let (_, lines) = self.adjattrib(Attr::Con, -1, 1);
            events.extend(lines);
            return;
        }
        say(events, Messages::illness_ends(true, self.locale));
        let kptr = self.dealloc_killer(Prop::Sick);
        // done() takes deaths[POISONING] for an empty name
        let kptr = kptr.filter(|k| !k.name.is_empty()).unwrap_or_default();
        let killer = self.illness_killer(kptr);
        events.extend(self.end_game(EndHow::Poisoning, killer));
        self.plight.usick_type = 0;
    }

    /// The name of the illness's killer: a unique monster is `KILLED_BY`,
    /// with "the" unless its name is a proper one.
    // C: part of `nh_timeout` (timeout.c, SICK)
    fn illness_killer(&self, killer: Killer) -> Killer {
        let species = name_to_mon(killer.name.as_bytes(), &mut None);
        let Some(d) = species.and_then(|m| self.ruleset.monster_by_id(m)) else {
            return killer;
        };
        if type_is_pname(d) {
            Killer::by(killer.name)
        } else if d.is_unique {
            Killer::by(the(&killer.name))
        } else {
            killer
        }
    }
}
