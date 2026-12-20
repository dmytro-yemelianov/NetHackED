//! What C keeps beside a negative `gm.multi`: the line the hero comes round
//! with (`gn.nomovemsg`), why she is helpless (`gm.multi_reason`) and what
//! runs when it ends (`ga.afternmv`, here only eat.c `unfaint`). C: hack.c
//! nomul, unmul; end.c savelife; eat.c newuhs, unfaint, is_fainted.

use nethacked_arena::ActorId;
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::{
    x_monnam, Article, SUPPRESS_HALLUCINATION, SUPPRESS_INVISIBLE, SUPPRESS_IT, SUPPRESS_NAME,
    SUPPRESS_SADDLE,
};
use nethacked_i18n::Messages;
use nethacked_types::Locale;
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `gn.nomovemsg` when it is neither "You wake up." nor
/// `You_can_move_again`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoMoveMsg {
    /// end.c savelife: "You survived that attempt on your life."
    Survived,
    /// eat.c newuhs: "You regain consciousness."
    RegainConsciousness,
    /// timeout.c nh_timeout (FUMBLING): `""`, no line (C `unmul`).
    Silent,
    /// do_wear.c accessory_or_armor_on: "You finish your dressing maneuver."
    FinishDressing,
    /// do_wear.c armoroff: "You finish taking off your %s." (the armor's
    /// simple name, read from the dressing when the line is said).
    FinishTakingOff,
    /// mhitu.c mattacku: "The combat suddenly awakens you."
    CombatAwakens,
    /// muse.c you_aggravate: "Aggravated, you are jolted into full
    /// consciousness."
    Aggravated,
}

impl NoMoveMsg {
    pub(crate) fn text(self, locale: Locale) -> &'static str {
        match self {
            NoMoveMsg::Survived => Messages::survived_attempt(locale),
            NoMoveMsg::RegainConsciousness => Messages::regain_consciousness(locale),
            NoMoveMsg::Silent | NoMoveMsg::FinishTakingOff => "",
            NoMoveMsg::FinishDressing => Messages::finish_dressing(locale),
            NoMoveMsg::CombatAwakens => Messages::combat_awakens(locale),
            NoMoveMsg::Aggravated => Messages::aggravated_jolted(locale),
        }
    }
}

/// C `gm.multireasonbuf` as `dynamic_multi_reason` fills it: the monster's
/// `m_id`, which `done_in_by` reads, and the text past the colon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicReason {
    /// C `mon->m_id` of the monster that caused it.
    pub m_id: u32,
    /// "paralyzed by a gelatinous cube", "frozen by a floating eye's gaze".
    pub text: String,
}

/// C `gm.multi_reason` for the helplessness the engine names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultiReason {
    /// end.c savelife, any role but the Tourist.
    CheatDeath,
    /// end.c savelife, a Tourist.
    ToyedWithByFate,
    /// eat.c newuhs.
    FaintedFromHunger,
    /// timeout.c fall_asleep.
    Sleeping,
    /// timeout.c nh_timeout (FUMBLING).
    Fumbling,
    /// do_wear.c accessory_or_armor_on.
    DressingUp,
    /// do_wear.c armoroff.
    Disrobing,
    /// spell.c, the study time of a book that was too hard.
    ReadingABook,
    /// steal.c steal, armor the hero takes off for a thief.
    TakingOffClothes,
    /// mcastu.c mcast_paralyze, a monster's paralysis spell (C1).
    ParalyzedByAMonster,
    /// potion.c peffect_paralysis and potionbreathe, a potion of paralysis.
    FrozenByAPotion,
    /// trap.c chest_trap, a trapped box's paralysis (M6).
    FrozenByATrap,
    /// dothrow.c hurtle.
    MovingThroughTheAir,
    /// timeout.c stoned_dialogue.
    GettingStoned,
    /// end.c fixup_death's word for a death by starving while fainted.
    Fainted,
    /// uhitm.c dynamic_multi_reason: the text names the monster.
    Dynamic(DynamicReason),
}

impl MultiReason {
    /// C's text, as the killer's ", while ..." suffix and the logfile use it.
    pub fn text(&self) -> &str {
        match self {
            MultiReason::CheatDeath => "attempting to cheat Death",
            MultiReason::ToyedWithByFate => "being toyed with by Fate",
            MultiReason::FaintedFromHunger => "fainted from lack of food",
            MultiReason::Sleeping => "sleeping",
            MultiReason::Fumbling => "fumbling",
            MultiReason::DressingUp => "dressing up",
            MultiReason::Disrobing => "disrobing",
            MultiReason::ReadingABook => "reading a book",
            MultiReason::TakingOffClothes => "taking off clothes",
            MultiReason::ParalyzedByAMonster => "paralyzed by a monster",
            MultiReason::FrozenByAPotion => "frozen by a potion",
            MultiReason::FrozenByATrap => "frozen by a trap",
            MultiReason::MovingThroughTheAir => "moving through the air",
            MultiReason::GettingStoned => "getting stoned",
            MultiReason::Fainted => "fainted",
            MultiReason::Dynamic(why) => &why.text,
        }
    }
}

impl SimulationWorld {
    /// C `is_fainted()`: the hero fainted from hunger (C `u.uhs ==
    /// FAINTED`) and has not come round yet.
    // C: eat.c is_fainted
    pub fn fainted(&self) -> bool {
        self.moveloop.fainted
    }

    /// C `gm.multi_reason` while the hero is helpless, when the engine
    /// names it (life saving, fainting, sleep, paralysis); `None` otherwise.
    pub fn multi_reason(&self) -> Option<&str> {
        let helpless = self.hero.afflictions.transient.helpless > 0;
        let why = self.moveloop.multi_reason.as_ref();
        why.filter(|_| helpless).map(MultiReason::text)
    }

    /// C `dynamic_multi_reason(mon, verb, by_gaze)`: "<verb> by a <monster>"
    /// or "<verb> by a <monster>'s gaze", named whatever the hero sees, with
    /// the monster's `m_id` for `done_in_by`.
    // C: uhitm.c dynamic_multi_reason
    pub(crate) fn dynamic_multi_reason(&mut self, mon: ActorId, verb: &str, by_gaze: bool) {
        let suppress = SUPPRESS_IT
            | SUPPRESS_INVISIBLE
            | SUPPRESS_HALLUCINATION
            | SUPPRESS_SADDLE
            | SUPPRESS_NAME;
        let view = self.monster_view(mon);
        let who = x_monnam(&view, Article::A, None, suppress, false, Locale::En);
        let text = match by_gaze {
            false => format!("{verb} by {who}"),
            true => format!("{verb} by {} gaze", s_suffix(&who)),
        };
        let m_id = self.arena.actors[mon].mon.m_id;
        self.moveloop.multi_reason = Some(MultiReason::Dynamic(DynamicReason { m_id, text }));
    }

    /// C `done_in_by`'s fixup of `gm.multi_reason`: when the killer caused
    /// the dynamic reason, it is cut at its first space, so the death reads
    /// "killed by a ghoul, while paralyzed".
    // C: end.c done_in_by
    pub(crate) fn fix_multi_reason_for(&mut self, killer_m_id: u32) {
        if let Some(MultiReason::Dynamic(why)) = self.moveloop.multi_reason.as_mut() {
            if why.m_id == killer_m_id {
                let cut = why.text.find(' ').unwrap_or(why.text.len());
                why.text.truncate(cut);
            }
        }
    }

    /// C `fixup_death(how)`: the helplessness the death itself caused is
    /// not its ", while ..." (end.c `death_fixups`): a death by stoning
    /// drops "getting stoned" and hides the helplessness, a death by
    /// starving says "fainted" for "fainted from lack of food".
    // C: end.c fixup_death
    pub(crate) fn fixup_death(&mut self, how: crate::end::EndHow) {
        use crate::end::EndHow;
        let ml = &mut self.moveloop;
        match (how, ml.multi_reason.as_ref()) {
            (EndHow::Stoning, Some(MultiReason::GettingStoned)) => {
                ml.multi_reason = None;
                ml.multi = 0;
                self.hero.afflictions.transient.helpless = 0;
            }
            (EndHow::Starving, Some(MultiReason::FaintedFromHunger)) => {
                ml.multi_reason = Some(MultiReason::Fainted);
            }
            _ => {}
        }
    }

    /// C `nomul(-turns)` with its `nomovemsg` and `multi_reason`: the
    /// helplessness replaces the one under way.
    pub(crate) fn nomul_helpless(&mut self, turns: u32, msg: NoMoveMsg, why: MultiReason) {
        self.hero.afflictions.transient.helpless = turns;
        self.moveloop.multi = 0;
        self.moveloop.can_move_again = false;
        self.moveloop.nomovemsg = Some(msg);
        self.moveloop.multi_reason = Some(why);
    }

    /// C `nomul(-turns)`, then the caller's `nomovemsg`: "You wake up." or,
    /// with `can_move_again`, `You_can_move_again`. A longer helplessness
    /// under way (C `multi < nval`) makes `nomul` return at once; else
    /// `multi = -turns` ends a count, as the interruption it is, and sleep
    /// (`u.usleep = 0`). Only `nomul(0)` clears the reason (hack.c:4161-4173);
    /// the caller sets its own, and `nomovemsg`, either way.
    // C: hack.c nomul
    pub(crate) fn nomul_wake(&mut self, turns: u32, can_move_again: bool) {
        let ml = &mut self.moveloop;
        let helpless = &mut self.hero.afflictions.transient.helpless;
        if *helpless <= turns {
            *helpless = turns;
            (ml.multi, ml.interrupted, ml.usleep) = (0, true, 0);
            if turns == 0 {
                ml.multi_reason = None;
            }
        }
        ml.can_move_again = can_move_again;
        ml.nomovemsg = None;
    }

    /// C `fall_asleep(-turns, wakeup_msg)`: the hero stops, sleeps (a
    /// longer helplessness stays, as C `nomul`) and wakes with "You wake
    /// up." or, without `wakeup_msg`, `You_can_move_again`. Deafness is
    /// not modelled.
    // C: timeout.c fall_asleep
    pub(crate) fn fall_asleep(
        &mut self,
        turns: u32,
        wakeup_msg: bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.stop_occupation(events);
        self.nomul_wake(turns, !wakeup_msg);
        self.moveloop.multi_reason = Some(MultiReason::Sleeping);
        self.moveloop.usleep = self.scheduler.turn;
    }

    /// C `Unaware` (youprop.h:399): helpless and unconscious (asleep, or
    /// coming to as nomovemsg tells) or fainted.
    // C: trap.c unconscious; eat.c is_fainted
    pub(crate) fn unaware(&self) -> bool {
        let fainted = self.hero.afflictions.transient.helpless > 0 && self.moveloop.fainted;
        self.unconscious() || fainted
    }

    /// The legacy owner runtime's countdown of the hero's transient
    /// afflictions; the game's is `nh_timeout_props` (props/timeout.rs),
    /// in C's order of the properties (F162). The helplessness is not one
    /// of them: it runs down last in the turn ([`Self::advance_multi`]).
    #[cfg(all(test, feature = "owner-runtime"))]
    pub(crate) fn tick_timeouts(
        &mut self,
        events: &mut Vec<GameEvent>,
    ) -> nethacked_core::afflictions::AfflictionTickResult {
        let (sight, was_blind) = (self.blinded_timeout_line(), self.blind());
        let helpless = std::mem::take(&mut self.hero.afflictions.transient.helpless);
        let (result, cleared, recovery) =
            crate::passive_afflictions::recovery_with(&mut self.hero.afflictions, "", sight);
        self.hero.afflictions.transient.helpless = helpless;
        events.extend(recovery);
        // C timeout.c BLINDED: make_blinded ends in toggle_blindness; sight
        // regained stops the occupation
        if cleared && was_blind && !self.blind() {
            self.toggle_blindness();
            self.stop_occupation(events);
        }
        result
    }

    /// C `make_blinded(0L, TRUE)`'s line as the BLINDED timeout runs out,
    /// asked before it does: "You can see again." when sight comes back,
    /// else under a blindfold "Your eyes momentarily itch."; none while
    /// `Unaware`.
    #[cfg(all(test, feature = "owner-runtime"))]
    fn blinded_timeout_line(&self) -> Option<&'static str> {
        if self.unaware() {
            return None;
        }
        let w = self.uprop(nethacked_data::Prop::Blinded);
        let can_see_now = !((w.intrinsic != 0 || w.extrinsic != 0) && w.blocked == 0);
        if !can_see_now && !self.blindfolded() {
            // not modelled: PermaBlind's strange_feeling (the blind option)
            // and the Eyes of the Overworld's "vision seems to brighten" (M7)
            return None;
        }
        // not modelled: u_could_see under the Eyes of the Overworld (M7)
        let hallu = self.hallucination();
        Some(nethacked_i18n::Messages::blinded_timeout(
            can_see_now,
            hallu,
            self.locale,
        ))
    }

    /// C `moveloop_core`'s "when immobile, count is in turns": last in the
    /// turn the helplessness runs down; when it ends, C `unmul` with its
    /// `nomovemsg` (an empty one prints nothing).
    // C: allmain.c moveloop_core, hack.c unmul
    pub(crate) fn advance_multi(&mut self, events: &mut Vec<GameEvent>) {
        self.apply_cancel_don();
        if self.hero.afflictions.transient.helpless == 0 {
            return;
        }
        let wake = self.wake_line();
        let wake = self.finish_taking_off_line().unwrap_or_else(|| wake.into());
        let helpless = &mut self.hero.afflictions.transient.helpless;
        *helpless -= 1;
        let left = *helpless;
        if let Some(d) = self.worn.dressing.as_mut() {
            d.turns_left = left;
        }
        if left == 0 {
            if !wake.is_empty() {
                say(events, &wake);
            }
            self.after_unmul(events);
        }
    }

    /// The legacy owner runtime's whole affliction step.
    #[cfg(all(test, feature = "owner-runtime"))]
    pub(crate) fn tick_hero_afflictions(
        &mut self,
        events: &mut Vec<GameEvent>,
    ) -> nethacked_core::afflictions::AfflictionTickResult {
        let result = self.tick_timeouts(events);
        self.advance_multi(events);
        result
    }

    /// C `unmul` after its message, once the helplessness ran out: after
    /// life saving a polymorphed hero is told her form; the message and the
    /// reason are forgotten; `afternmv` (`unfaint`, or the armor's `_on` or
    /// `_off`) is cleared, then runs.
    // C: hack.c unmul
    pub(crate) fn after_unmul(&mut self, events: &mut Vec<GameEvent>) {
        let ml = &mut self.moveloop;
        let survived = ml.nomovemsg.take() == Some(NoMoveMsg::Survived);
        (ml.multi_reason, ml.usleep) = (None, 0);
        if survived {
            if let Some(form) = self.polymorph_name() {
                say(events, &Messages::you_are_form(&form, self.locale));
            }
        }
        // C has one afternmv: fainting set after the armor replaced its _on or _off
        let dressing = self.worn.dressing.take();
        if self.theft_afternmv(events) {
            // C afternmv = stealarm or unstolenarm (steal.c), the last one set
        } else if self.moveloop.fainted {
            self.unfaint(events);
        } else if let Some(d) = dressing {
            self.run_afternmv(d, events);
        }
    }

    /// C `unfaint`: the hero is Fainting again, not fainted, and stops
    /// what she was doing.
    // C: eat.c unfaint
    fn unfaint(&mut self, events: &mut Vec<GameEvent>) {
        self.moveloop.fainted = false;
        self.stop_occupation(events);
    }

    pub(crate) fn polymorph_name(&self) -> Option<String> {
        let id = self.hero.polymorph.as_ref()?.monster_id;
        let mut defs = self.ruleset.monsters.iter();
        let def = defs.find(|d| d.id.is_some_and(|i| usize::from(i.0) == id))?;
        Some(def.name.clone())
    }
}
