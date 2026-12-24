//! Attribute exercise and encumbrance reports (C attrib.c exercise,
//! exerper, exerchk; pickup.c encumber_msg), split out of `world.rs`.

use nethacked_core::inventory::EncumbranceTier as Cap;
use nethacked_core::nutrition::HungerState;
use nethacked_data::props::intrinsic::{INTRINSIC, TIMEOUT};
use nethacked_data::roles::race_stats;
use nethacked_data::{Prop, RoleId};
use nethacked_i18n::Messages;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `AVAL` (attrib.c:486): exercise saturation bound.
pub(crate) const AVAL: i32 = 50;

impl SimulationWorld {
    /// C `exercise(i, inc_or_dec)`: Int and Cha are never exercised, the
    /// body not while polymorphed; below `AVAL` a gain adds `rn2(19) >
    /// ACURR(i)` and a loss takes `rn2(2)`; Str and Con then report a change
    /// of encumbrance.
    // C: attrib.c exercise
    pub fn exercise(&mut self, a: Attr, inc_or_dec: bool, events: &mut Vec<GameEvent>) {
        let i = a.index();
        let polyd = self.hero.upolyd() && a != Attr::Wis;
        if matches!(a, Attr::Int | Attr::Cha) || polyd {
            return;
        }
        let aexe = self.progress.attr_exercise[i];
        if i32::from(aexe).abs() < AVAL {
            let step = if inc_or_dec {
                i8::from(self.rn2(19) as i32 > self.acurr(a))
            } else {
                -(self.rn2(2) as i8)
            };
            self.progress.attr_exercise[i] = aexe + step;
        }
        if matches!(a, Attr::Str | Attr::Con) {
            self.encumber_msg(events);
        }
    }

    /// C `exerper`: every 10 turns hunger and burden exercise or abuse the
    /// body, every 5 turns the status checks do. Called each turn.
    // C: attrib.c exerper
    pub fn exerper(&mut self) -> Vec<GameEvent> {
        let mut ev = Vec::new();
        let moves = self.scheduler.turn;
        if moves % 10 == 0 {
            let monk = self.role_is(RoleId::Monk);
            match crate::hunger::newhs(self.player_nutrition) {
                HungerState::Satiated => {
                    self.exercise(Attr::Dex, false, &mut ev);
                    if monk {
                        self.exercise(Attr::Wis, false, &mut ev);
                    }
                }
                HungerState::Normal => self.exercise(Attr::Con, true, &mut ev),
                HungerState::Hungry => {}
                HungerState::Weak => {
                    self.exercise(Attr::Str, false, &mut ev);
                    if monk {
                        self.exercise(Attr::Wis, true, &mut ev);
                    }
                }
                HungerState::Fainting | HungerState::Starved => {
                    self.exercise(Attr::Con, false, &mut ev);
                }
            }
            let burden: &[(Attr, bool)] = match self.hero_encumbrance() {
                Cap::Stressed => &[(Attr::Str, true)],
                Cap::Strained => &[(Attr::Str, true), (Attr::Dex, false)],
                Cap::Overtaxed => &[(Attr::Dex, false), (Attr::Con, false)],
                _ => &[],
            };
            for &(a, up) in burden {
                self.exercise(a, up, &mut ev);
            }
        }
        if moves % 5 == 0 {
            self.exerper_status(&mut ev);
        }
        ev
    }

    /// `exerper`'s status checks: clairvoyance that is the hero's own
    /// exercises Wis and her own regeneration Str; sickness or vomiting
    /// abuses Con, confusion or hallucination Wis, and wounded legs (on
    /// foot), fumbling or stun Dex. C's `HClairvoyant`, `HRegeneration`,
    /// `Sick` and `Vomiting` are the intrinsic word alone; `Wounded_legs`
    /// and `Fumbling` are either word.
    // C: attrib.c exerper
    fn exerper_status(&mut self, ev: &mut Vec<GameEvent>) {
        let clairvoyant = self.uprop(Prop::Clairvoyant);
        if clairvoyant.intrinsic & (INTRINSIC | TIMEOUT) != 0 && clairvoyant.blocked == 0 {
            self.exercise(Attr::Wis, true, ev);
        }
        if self.uprop(Prop::Regeneration).intrinsic != 0 {
            self.exercise(Attr::Str, true, ev);
        }
        // not modelled: make_sick and make_vomiting setting these words (M7)
        let intrinsic = |p| self.uprop(p).intrinsic != 0;
        if intrinsic(Prop::Sick) || intrinsic(Prop::Vomiting) {
            self.exercise(Attr::Con, false, ev);
        }
        if self.hero.afflictions.transient.confused > 0 || self.hallucination() {
            self.exercise(Attr::Wis, false, ev);
        }
        // not modelled: HStun's FROMFORM, a form that is always stunned (M7)
        let stunned = self.hero.afflictions.transient.stunned > 0;
        let on_foot = self.hero.mount.is_none();
        if (self.wounded_legs() && on_foot) || self.fumbling() || stunned {
            self.exercise(Attr::Dex, false, ev);
        }
    }

    /// C `exerchk`: `exerper`, then from `next_attrib_check` on (and not
    /// while helpless or a count runs, C `!gm.multi`) each exercised
    /// attribute may move one point toward its exercise; the counters then
    /// halve, and the next check is 800..999 turns later. Called each turn.
    // C: attrib.c exerchk
    pub fn exerchk(&mut self) -> Vec<GameEvent> {
        let mut events = self.exerper();
        let multi = self.hero.afflictions.transient.helpless > 0 || self.moveloop.multi > 0;
        if self.scheduler.turn < self.progress.next_attrib_check || multi {
            return events;
        }
        for a in Attr::ALL {
            let ax = i32::from(self.progress.attr_exercise[a.index()]);
            if ax != 0 {
                self.exerchk_attr(a, ax, &mut events);
            }
        }
        self.progress.next_attrib_check += self.rn1(200, 800) as u64;
        events
    }

    /// One attribute of `exerchk`: no test at the limit (18 at most for a
    /// gain) or for the body while polymorphed; else `rn2(AVAL)` against
    /// 2/3 of the counter (all of it for Wis).
    // C: attrib.c exerchk
    fn exerchk_attr(&mut self, a: Attr, mut ax: i32, events: &mut Vec<GameEvent>) {
        let i = a.index();
        let mod_val = ax.signum();
        let race = race_stats(self.hero_race);
        let (lolim, hilim) = (race.attr_min[i], race.attr_max[i].min(18));
        let base = self.progress.attr_base[i];
        let at_limit = if ax < 0 { base <= lolim } else { base >= hilim };
        let polyd = self.hero.upolyd() && a != Attr::Wis;
        if !at_limit && !polyd {
            let bound = if a == Attr::Wis {
                ax.abs()
            } else {
                ax.abs() * 2 / 3
            };
            if self.rn2(AVAL as u32) as i32 <= bound && self.adjattrib_into(a, mod_val, -1, events)
            {
                ax = 0;
                let text = Messages::attr_exercised(i, mod_val > 0, self.locale);
                say(events, &text);
            }
        }
        self.progress.attr_exercise[i] = ((ax.abs() / 2) * mod_val) as i8;
    }

    /// C `encumber_msg()` (pickup.c:1978-2019): report a change of
    /// `near_capacity()` (here [`Self::hero_encumbrance`]) since the last
    /// report, then remember the new tier.
    pub(crate) fn encumber_msg(&mut self, events: &mut Vec<GameEvent>) {
        let newcap = self.hero_encumbrance();
        let oldcap = self.progress.last_reported_encumbrance;
        if oldcap != newcap {
            let worse = oldcap < newcap;
            if let Some(text) = Messages::encumbrance(newcap as usize, worse, self.locale) {
                say(events, text);
            }
        }
        self.progress.last_reported_encumbrance = newcap;
    }
}

/// The weight of `gold` gold pieces (C `inv_weight`): a hundred weigh 1.
// C: hack.c inv_weight
pub(crate) fn gold_weight(gold: u32) -> u32 {
    gold.saturating_add(50) / 100
}
