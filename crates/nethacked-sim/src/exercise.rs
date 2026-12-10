//! Attribute exercise and encumbrance reports (C attrib.c exercise,
//! exerper, exerchk; pickup.c encumber_msg), split out of `world.rs`.

use nethacked_arena::ActorId;
use nethacked_core::inventory::EncumbranceTier as Cap;
use nethacked_core::nutrition::{hunger_of_nutrition, HungerState};
use nethacked_data::roles::race_stats;
use nethacked_i18n::Messages;
use rand::Rng;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `AVAL` (attrib.c:486): exercise saturation bound.
const AVAL: i32 = 50;

/// Typed result of [`SimulationWorld::exercise_str_abuse`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrExerciseOutcome {
    /// Polymorphed hero (attrib.c:496-497): no draw, no state change, no
    /// encumbrance callback.
    Polymorphed,
    /// `abs(AEXE(A_STR)) >= AVAL` (attrib.c:499): no draw, no state change;
    /// the encumbrance callback still ran.
    Saturated,
    /// Exactly one `rn2(2)` drawn; `AEXE(A_STR)` decreased by `roll`; the
    /// encumbrance callback ran.
    Drawn { roll: u32 },
}

impl SimulationWorld {
    /// C `exercise(i, inc_or_dec)`: Int and Cha are never exercised, the
    /// body not while polymorphed; below `AVAL` a gain adds `rn2(19) >
    /// ACURR(i)` and a loss takes `rn2(2)`; Str and Con then report a change
    /// of encumbrance.
    // C: attrib.c exercise
    pub fn exercise(&mut self, a: Attr, inc_or_dec: bool, events: &mut Vec<GameEvent>) {
        let i = a.index();
        let polyd = self.hero.polymorph.is_some() && a != Attr::Wis;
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
    /// body, every 5 turns confusion, hallucination and stun abuse Wis and
    /// Dex. Clairvoyance, regeneration, sickness, vomiting, wounded legs and
    /// fumbling are not modelled yet. S2a calls it each turn.
    // C: attrib.c exerper
    pub fn exerper(&mut self) -> Vec<GameEvent> {
        let mut ev = Vec::new();
        let moves = self.scheduler.turn;
        if moves % 10 == 0 {
            let monk = self.role_name.eq_ignore_ascii_case("monk");
            match hunger_of_nutrition(self.player_nutrition, self.acurr(Attr::Con)) {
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
            let t = self.hero.afflictions.transient.clone();
            if t.confused > 0 || t.hallucinating > 0 {
                self.exercise(Attr::Wis, false, &mut ev);
            }
            if t.stunned > 0 {
                self.exercise(Attr::Dex, false, &mut ev);
            }
        }
        ev
    }

    /// C `exerchk`: `exerper`, then from `next_attrib_check` on (and not
    /// while helpless) each exercised attribute may move one point toward
    /// its exercise; the counters then halve, and the next check is
    /// 800..999 turns later. S2a calls it each turn.
    // C: attrib.c exerchk
    pub fn exerchk(&mut self) -> Vec<GameEvent> {
        let mut events = self.exerper();
        let helpless = self.hero.afflictions.transient.helpless > 0;
        if self.scheduler.turn < self.progress.next_attrib_check || helpless {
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
        let polyd = self.hero.polymorph.is_some() && a != Attr::Wis;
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

    /// C `exercise(A_STR, FALSE)` (attrib.c:491-518) for the wand-backfire
    /// call site (zap.c:2649) only. Unpolymorphed with
    /// `abs(AEXE(A_STR)) < AVAL`: one `rn2(2)` from `self.rng`, subtracted
    /// from `AEXE(A_STR)`; base/current strength is never changed. Then, on
    /// every unpolymorphed path (`svm.moves > 0` always holds sim-side),
    /// `encumber_msg()`. Emits no exercise message (`debugpline` is not a
    /// gameplay log). Not wired into any gameplay path.
    pub fn exercise_str_abuse(&mut self, events: &mut Vec<GameEvent>) -> StrExerciseOutcome {
        use crate::progress::A_STR;
        // attrib.c:496-497: no physical exercise while polymorphed.
        if self.hero.polymorph.is_some() {
            return StrExerciseOutcome::Polymorphed;
        }
        let before = self.progress.attr_exercise[A_STR];
        let outcome = if i32::from(before).abs() < AVAL {
            // attrib.c:509 FALSE arm: `AEXE(i) += -rn2(2)`.
            let roll = self.rn2(2);
            self.progress.attr_exercise[A_STR] = before - i8::from(roll != 0);
            StrExerciseOutcome::Drawn { roll }
        } else {
            StrExerciseOutcome::Saturated
        };
        // attrib.c:516-517.
        self.encumber_msg(events);
        outcome
    }

    /// C `encumber_msg()` (pickup.c:1978-2019): report a change of
    /// `near_capacity()` (here [`Self::hero_encumbrance`]) since the last
    /// report, then remember the new tier. `stagger()` is the fixed verb
    /// "stagger" (the caller is never polymorphed). English only.
    pub(crate) fn encumber_msg(&mut self, events: &mut Vec<GameEvent>) {
        let newcap = self.hero_encumbrance();
        let oldcap = self.progress.last_reported_encumbrance;
        let text = if oldcap < newcap {
            Some(match newcap {
                Cap::Burdened => "Your movements are slowed slightly because of your load.",
                Cap::Stressed => "You rebalance your load.  Movement is difficult.",
                Cap::Strained => "You stagger under your heavy load.  Movement is very hard.",
                Cap::Overtaxed => "You can barely move a handspan with this load!",
                Cap::Overloaded | Cap::Unencumbered => {
                    "You can't even move a handspan with this load!"
                }
            })
        } else if oldcap > newcap {
            match newcap {
                Cap::Unencumbered => Some("Your movements are now unencumbered."),
                Cap::Burdened => Some("Your movements are only slowed slightly by your load."),
                Cap::Stressed => Some("You rebalance your load.  Movement is still difficult."),
                Cap::Strained => Some("You stagger under your load.  Movement is still very hard."),
                Cap::Overtaxed | Cap::Overloaded => None,
            }
        } else {
            None
        };
        if let Some(text) = text {
            say(events, text);
        }
        self.progress.last_reported_encumbrance = newcap;
    }
}

/// [`SimulationWorld::hero_encumbrance`] over split borrows: the same
/// ordinary-form capacity (stored Str/Con, live levitation) and top-level
/// carried weight, for callers that cannot borrow the whole World.
pub(crate) fn hero_encumbrance_parts(
    items: &nethacked_arena::ItemStorage,
    player: ActorId,
    levitating: bool,
    progress: &crate::progress::HeroProgress,
) -> nethacked_core::inventory::EncumbranceTier {
    use crate::progress::{A_CON, A_STR};
    let capacity = nethacked_core::inventory::weight_cap(
        nethacked_core::inventory::capacity_strength(progress.attr_base[A_STR]),
        progress.attr_base[A_CON].clamp(3, 25),
        levitating,
        0,
    );
    nethacked_core::inventory::encumbrance_tier(
        nethacked_arena::carried_weight(items, player),
        capacity,
    )
}

/// [`SimulationWorld::exercise_str_abuse`] over split borrows (C
/// `exercise(A_STR, FALSE)`, attrib.c:491-518, wand backfire zap.c:2649):
/// `polymorphed` is the live form after the damage, `tier` the current
/// [`hero_encumbrance_parts`] after the wand's retirement. Same draw, state
/// and events as the World method.
pub(crate) fn exercise_str_abuse_parts(
    polymorphed: bool,
    progress: &mut crate::progress::HeroProgress,
    rng: &mut impl Rng,
    tier: nethacked_core::inventory::EncumbranceTier,
    events: &mut Vec<GameEvent>,
) -> StrExerciseOutcome {
    use crate::progress::A_STR;
    // attrib.c:496-497: no physical exercise while polymorphed.
    if polymorphed {
        return StrExerciseOutcome::Polymorphed;
    }
    let before = progress.attr_exercise[A_STR];
    let outcome = if i32::from(before).abs() < AVAL {
        // attrib.c:509 FALSE arm: `AEXE(i) += -rn2(2)`.
        let roll = rng.random_range(0..2u32);
        progress.attr_exercise[A_STR] = before - i8::from(roll != 0);
        StrExerciseOutcome::Drawn { roll }
    } else {
        StrExerciseOutcome::Saturated
    };
    // attrib.c:516-517.
    encumber_msg_parts(progress, tier, events);
    outcome
}

/// `encumber_msg` (pickup.c:1978-2019) over split borrows; the message
/// table duplicates [`SimulationWorld::encumber_msg`].
fn encumber_msg_parts(
    progress: &mut crate::progress::HeroProgress,
    newcap: nethacked_core::inventory::EncumbranceTier,
    events: &mut Vec<GameEvent>,
) {
    let oldcap = progress.last_reported_encumbrance;
    let text = if oldcap < newcap {
        Some(match newcap {
            Cap::Burdened => "Your movements are slowed slightly because of your load.",
            Cap::Stressed => "You rebalance your load.  Movement is difficult.",
            Cap::Strained => "You stagger under your heavy load.  Movement is very hard.",
            Cap::Overtaxed => "You can barely move a handspan with this load!",
            Cap::Overloaded | Cap::Unencumbered => "You can't even move a handspan with this load!",
        })
    } else if oldcap > newcap {
        match newcap {
            Cap::Unencumbered => Some("Your movements are now unencumbered."),
            Cap::Burdened => Some("Your movements are only slowed slightly by your load."),
            Cap::Stressed => Some("You rebalance your load.  Movement is still difficult."),
            Cap::Strained => Some("You stagger under your load.  Movement is still very hard."),
            Cap::Overtaxed | Cap::Overloaded => None,
        }
    } else {
        None
    };
    if let Some(text) = text {
        say(events, text);
    }
    progress.last_reported_encumbrance = newcap;
}
