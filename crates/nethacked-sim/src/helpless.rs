//! What C keeps beside a negative `gm.multi`: the line the hero comes round
//! with (`gn.nomovemsg`), why she is helpless (`gm.multi_reason`) and what
//! runs when it ends (`ga.afternmv`, `_on` and `_off` of armor aside). C: hack.c
//! nomul, unmul; end.c savelife; eat.c newuhs, unfaint, is_fainted.

use nethacked_arena::ActorId;
use nethacked_core::HungerState;
use nethacked_data::role_tables::race_stats;
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::{
    x_monnam, Article, SUPPRESS_HALLUCINATION, SUPPRESS_INVISIBLE, SUPPRESS_IT, SUPPRESS_NAME,
    SUPPRESS_SADDLE,
};
use nethacked_i18n::{MealLine, Messages, PrayerLine, QuaffLine};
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
    /// priest.c intemple: "You regain your composure."
    RegainComposure,
    /// dig.c use_pick_axe2: "You pull free."
    PullFree,
    /// trap.c trapeffect_landmine: "The explosion awakens you!"
    ExplosionAwakens,
    /// potion.c peffect_booze: "You awake with a headache."
    AwakeWithHeadache,
    /// pray.c dopray: "You finish your prayer."
    FinishPrayer,
    /// eat.c rottenfood: "You are conscious again."
    ConsciousAgain,
    /// eat.c lesshungry: "You're finally finished."
    FinallyFinished,
    /// eat.c eatmupdate, the hallucination over: "You now prefer mimicking
    /// yourself."
    PreferYourself,
    /// eat.c eatmupdate, the hallucination begun: "Your rind escaped intact."
    RindIntact,
    /// eat.c cpostfx's `ge.eatmbuf`, the end of mimicking: "You now prefer
    /// mimicking %s again." with the form's name, or the race's when `form`
    /// is none; `orange` when she hallucinated, so mimics an orange and not
    /// a pile of gold.
    PreferMimic {
        form: Option<nethacked_data::MonsterSpeciesId>,
        orange: bool,
    },
    /// uhitm.c gulpum: "You totally digest %s.", kept in
    /// [`crate::hero_marks::HeroMarks::digest_line`].
    TotallyDigested,
}

/// What C's one `ga.afternmv` runs when the helplessness ends, beside the
/// armor's `_on` and `_off`, `unfaint` and the thief's two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AfterNmv {
    /// pray.c `prayer_done`.
    PrayerDone,
    /// eat.c `eatmdone`: a mimic's disguise ends.
    Eatmdone,
    /// eat.c `Finish_digestion`.
    FinishDigestion,
    /// eat.c `unfaint`.
    Unfaint,
    /// timeout.c `Hear_again`.
    HearAgain,
}

impl NoMoveMsg {
    pub(crate) fn text(self, locale: Locale) -> &'static str {
        match self {
            NoMoveMsg::Survived => Messages::survived_attempt(locale),
            NoMoveMsg::RegainConsciousness => Messages::regain_consciousness(locale),
            NoMoveMsg::Silent | NoMoveMsg::FinishTakingOff => "",
            // built from its name by `mimic_line`
            NoMoveMsg::PreferMimic { .. } => "",
            NoMoveMsg::TotallyDigested => "", // `digest_line`
            NoMoveMsg::FinishDressing => Messages::finish_dressing(locale),
            NoMoveMsg::CombatAwakens => Messages::combat_awakens(locale),
            NoMoveMsg::Aggravated => Messages::aggravated_jolted(locale),
            NoMoveMsg::RegainComposure => Messages::regain_composure(locale),
            NoMoveMsg::PullFree => Messages::pull_free(locale),
            NoMoveMsg::ExplosionAwakens => Messages::explosion_awakens(locale),
            NoMoveMsg::AwakeWithHeadache => QuaffLine::AwakeWithHeadache.text(locale),
            NoMoveMsg::FinishPrayer => PrayerLine::FinishPrayer.text(locale),
            NoMoveMsg::ConsciousAgain => MealLine::ConsciousAgain.text(locale),
            NoMoveMsg::FinallyFinished => Messages::finally_finished(locale),
            NoMoveMsg::PreferYourself => MealLine::PreferYourself.text(locale),
            NoMoveMsg::RindIntact => MealLine::RindIntact.text(locale),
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
    /// potion.c potionbreathe and peffect_sleeping: the vapors of sleep.
    SleepingOffADraught,
    /// trap.c chest_trap, a trapped box's paralysis.
    FrozenByATrap,
    /// pickup.c use_container, a trapped box.
    OpeningAContainer,
    /// pickup.c tipcontainer_checks, a trapped box.
    TippingAContainer,
    /// hack.c domove_core, the ball coming after her.
    DraggingAnIronBall,
    /// artifact.c Mb_hit.
    ScaredStiff,
    /// dothrow.c hurtle.
    MovingThroughTheAir,
    /// apply.c jump.
    JumpingAround,
    /// timeout.c stoned_dialogue.
    GettingStoned,
    /// end.c fixup_death's word for a death by starving while fainted.
    Fainted,
    /// sounds.c:973, `MS_BONES`: "scared by rattling".
    ScaredByRattling,
    /// dig.c use_pick_axe2: "stuck in a spider web".
    StuckInAWeb,
    /// timeout.c do_storms.
    HidingFromThunderstorm,
    /// apply.c use_mirror, a floating eye's form.
    GazingIntoAMirror,
    /// detect.c use_crystal_ball, hallucinating.
    GazingIntoAMagicEightBall,
    /// detect.c use_crystal_ball.
    GazingIntoACrystalBall,
    /// potion.c ghost_from_bottle.
    BeingFrightened,
    /// pray.c dopray.
    Praying,
    /// pray.c sacrifice_your_race.
    TerrifiedOfDemon,
    /// pray.c doturn.
    TurningTheMonsters,
    /// eat.c rottenfood.
    RottenFood,
    /// eat.c cpostfx, a mimic's corpse.
    PretendingToBeGold,
    /// eat.c vomit.
    Vomiting,
    /// uhitm.c gulpum.
    DigestingSomething,
    /// polyself.c dogaze, a floating eye's gaze turned on her.
    FrozenByAMonstersGaze,
    /// uhitm.c dynamic_multi_reason: the text names the monster.
    Dynamic(DynamicReason),
}

impl MultiReason {
    /// C's text, as the killer's ", while ..." suffix and the logfile use it.
    pub fn text(&self) -> &str {
        match self {
            MultiReason::CheatDeath => "attempting to cheat Death",
            MultiReason::TerrifiedOfDemon => "being terrified of a demon",
            MultiReason::TurningTheMonsters => "trying to turn the monsters",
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
            MultiReason::SleepingOffADraught => "sleeping off a magical draught",
            MultiReason::FrozenByATrap => "frozen by a trap",
            MultiReason::OpeningAContainer => "opening a container",
            MultiReason::TippingAContainer => "tipping a container",
            MultiReason::DraggingAnIronBall => "dragging an iron ball",
            MultiReason::ScaredStiff => "being scared stiff",
            MultiReason::MovingThroughTheAir => "moving through the air",
            MultiReason::JumpingAround => "jumping around",
            MultiReason::GettingStoned => "getting stoned",
            MultiReason::Fainted => "fainted",
            MultiReason::ScaredByRattling => "scared by rattling",
            MultiReason::StuckInAWeb => "stuck in a spider web",
            MultiReason::HidingFromThunderstorm => "hiding from thunderstorm",
            MultiReason::GazingIntoAMirror => "gazing into a mirror",
            MultiReason::GazingIntoAMagicEightBall => "gazing into a Magic 8-Ball (tm)",
            MultiReason::GazingIntoACrystalBall => "gazing into a crystal ball",
            MultiReason::BeingFrightened => "being frightened to death",
            MultiReason::Praying => "praying",
            MultiReason::RottenFood => "unconscious from rotten food",
            MultiReason::PretendingToBeGold => "pretending to be a pile of gold",
            MultiReason::Vomiting => "vomiting",
            MultiReason::DigestingSomething => "digesting something",
            MultiReason::FrozenByAMonstersGaze => "frozen by a monster's gaze",
            MultiReason::Dynamic(why) => &why.text,
        }
    }
}

impl SimulationWorld {
    /// C `is_fainted()`: the hero fainted from hunger (C `u.uhs ==
    /// FAINTED`) and has not come round yet.
    // C: eat.c is_fainted
    pub fn fainted(&self) -> bool {
        self.uhs == HungerState::Fainted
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
        self.gods.uinvulnerable = false;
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
            self.gods.uinvulnerable = false;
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
        let fainted = self.hero.afflictions.transient.helpless > 0 && self.fainted();
        self.unconscious() || fainted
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
        let built = (self.finish_taking_off_line())
            .or_else(|| self.mimic_line())
            .or_else(|| self.digest_line());
        let wake = built.unwrap_or_else(|| wake.into());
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
        if let Some(after) = self.moveloop.afternmv.take() {
            self.run_after(after, events);
        } else if self.theft_afternmv(events) {
            // C afternmv = stealarm or unstolenarm (steal.c), the last one set
        } else if let Some(d) = dressing {
            self.run_afternmv(d, events);
        }
    }

    fn run_after(&mut self, after: AfterNmv, events: &mut Vec<GameEvent>) {
        match after {
            AfterNmv::Unfaint => self.unfaint(events),
            AfterNmv::HearAgain => self.hear_again(events),
            AfterNmv::PrayerDone => self.prayer_done(events),
            AfterNmv::Eatmdone => self.eatmdone(),
            AfterNmv::FinishDigestion => self.finish_digestion(events),
        }
    }

    /// C `unfaint`: the hero is Fainting again, not fainted, and stops
    /// what she was doing.
    // C: eat.c unfaint
    fn unfaint(&mut self, events: &mut Vec<GameEvent>) {
        self.hear_again(events);
        self.uhs = self.uhs.max(HungerState::Fainting); // C counts the other way
        self.stop_occupation(events);
    }

    /// The line of a [`NoMoveMsg::PreferMimic`].
    // C: eat.c cpostfx
    pub(crate) fn mimic_line(&self) -> Option<String> {
        let Some(NoMoveMsg::PreferMimic { form, orange }) = self.moveloop.nomovemsg else {
            return None;
        };
        let name = match form.and_then(|id| self.ruleset.monster_by_id(id)) {
            Some(def) => def.name.clone(),
            None => race_stats(self.hero_race).noun.to_string(),
        };
        Some(Messages::prefer_mimicking(&name, orange, self.locale))
    }

    /// The line of [`NoMoveMsg::TotallyDigested`], named at the swallowing.
    // C: uhitm.c gulpum
    fn digest_line(&self) -> Option<String> {
        (self.moveloop.nomovemsg == Some(NoMoveMsg::TotallyDigested))
            .then(|| self.marks.digest_line.clone())
    }

    pub(crate) fn polymorph_name(&self) -> Option<String> {
        let def = self.hero.upolyd().then(|| self.youmonst_data()).flatten()?;
        Some(def.name.clone())
    }
}
