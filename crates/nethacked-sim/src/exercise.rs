//! Attribute exercise and encumbrance reports (C attrib.c exercise,
//! pickup.c encumber_msg), split out of `world.rs`.

use nethacked_arena::ActorId;
use rand::Rng;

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
    /// of encumbrance. `ACURR` is the stored value until S1b.
    // C: attrib.c exercise
    pub(crate) fn exercise(&mut self, i: usize, inc_or_dec: bool, events: &mut Vec<GameEvent>) {
        use crate::progress::{A_CHA, A_CON, A_INT, A_STR, A_WIS};
        if i == A_INT || i == A_CHA || (self.hero.polymorph.is_some() && i != A_WIS) {
            return;
        }
        let aexe = self.progress.attr_exercise[i];
        if i32::from(aexe).abs() < AVAL {
            let step = if inc_or_dec {
                i8::from(self.rn2(19) as i32 > self.hero_attr(i))
            } else {
                -(self.rn2(2) as i8)
            };
            self.progress.attr_exercise[i] = aexe + step;
        }
        if i == A_STR || i == A_CON {
            self.encumber_msg(events);
        }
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
    fn encumber_msg(&mut self, events: &mut Vec<GameEvent>) {
        use nethacked_core::inventory::EncumbranceTier as Cap;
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
    use nethacked_core::inventory::EncumbranceTier as Cap;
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
