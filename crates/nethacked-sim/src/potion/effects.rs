//! What the potions do to who drinks them (C `peffects`), but for those whose
//! effect has a file of its own.

use nethacked_arena::ItemRecord;
use nethacked_data::props::intrinsic::{FROMOUTSIDE, INTRINSIC};
use nethacked_data::{ItemKindId as K, Prop, RoleId};
use nethacked_i18n::{CastLine, Messages, QuaffLine};
use nethacked_types::Buc;

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::identify::Quaffed;
use crate::mkobj::buc::buc_sign;
use crate::monmove::lined::M_SEEN_SLEEP;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    // C: potion.c peffect_hallucination
    pub(crate) fn peffect_hallucination(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        if self.halluc_resistance() {
            return Quaffed::Nothing;
        }
        let quaffed = match self.hallucination() {
            true => Quaffed::Nothing,
            false => Quaffed::Shown,
        };
        let more = self.rn1(200, 600 - 300 * buc_sign(otmp.buc)) as u32;
        let old = self.hero.afflictions.transient.hallucinating;
        self.make_hallucinated(old + more, true, events);
        let (blessed, cursed) = (otmp.buc == Buc::Blessed, otmp.buc == Buc::Cursed);
        if (blessed && self.rn2(3) == 0) || (!cursed && self.rn2(6) == 0) {
            say(events, QuaffLine::PerceiveYourself.text(self.locale));
            // not modelled: the window of enlightenment() (M8)
            say(events, QuaffLine::AwarenessNormal.text(self.locale));
            self.exercise(Attr::Wis, true, events);
        }
        quaffed
    }

    // C: potion.c peffect_booze
    pub(crate) fn peffect_booze(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let diluted = otmp.obj.odiluted;
        let line = Messages::tastes_like_booze(diluted, self.hallucination(), self.locale);
        say(events, &line);
        if otmp.buc != Buc::Blessed {
            // booze hits harder if drinking on an empty stomach
            let more = self.d(2 + self.c_uhs(), 8);
            let old = self.hero.afflictions.transient.confused;
            self.make_confused(old + more, false, events);
        }
        // the whiskey makes us feel better
        if !diluted {
            self.healup(1, 0, false, false, events);
        }
        self.player_nutrition += 10 * (2 + buc_sign(otmp.buc));
        self.newuhs(false, events);
        self.exercise(Attr::Wis, false, events);
        if otmp.buc == Buc::Cursed {
            say(events, QuaffLine::PassOut.text(self.locale));
            // C writes `gm.multi` itself: not `nomul`, which would keep a
            // longer helplessness (the faint of `newuhs`)
            self.hero.afflictions.transient.helpless = self.rnd(15);
            let ml = &mut self.moveloop;
            (ml.multi, ml.can_move_again) = (0, false);
            ml.nomovemsg = Some(NoMoveMsg::AwakeWithHeadache);
        }
        Quaffed::Unknown
    }

    // C: potion.c peffect_enlightenment
    pub(crate) fn peffect_enlightenment(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        if otmp.buc == Buc::Cursed {
            say(events, Messages::enlightenment_uneasy(self.locale));
            self.exercise(Attr::Wis, false, events);
            return Quaffed::Unknown;
        }
        if otmp.buc == Buc::Blessed {
            self.adjattrib_into(Attr::Int, 1, 0, events);
            self.adjattrib_into(Attr::Wis, 1, 0, events);
        }
        self.do_enlightenment_effect(events);
        Quaffed::Shown
    }

    /// See invisible, and fruit juice, which only feeds.
    // C: potion.c peffect_see_invisible
    pub(crate) fn peffect_see_invisible(
        &mut self,
        juice: bool,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let msg = self.invisible() && !self.blind();
        let held = |w: &Self, p, n: u32| if w.uprop(p).intrinsic != 0 { n } else { 0 };
        let permchance = 10 - held(self, Prop::Invis, 3) - held(self, Prop::SeeInvis, 6);
        let (cursed, diluted) = (otmp.buc == Buc::Cursed, otmp.obj.odiluted);
        let halluc = self.hallucination();
        let line = Messages::tastes_like_juice(cursed, diluted, halluc, self.locale);
        say(events, &line);
        if juice {
            let food = if diluted { 5 } else { 10 };
            self.player_nutrition += food * (2 + buc_sign(otmp.buc));
            self.newuhs(false, events);
            return Quaffed::Unknown;
        }
        if !cursed {
            // tell them they can see again immediately, which will help them
            // identify the potion
            self.make_blinded(0, true, events);
        }
        if otmp.buc == Buc::Blessed && self.rn2(permchance) == 0 {
            self.set_intrinsic(Prop::SeeInvis, FROMOUTSIDE);
        } else {
            let more = self.rn1(100, 750);
            self.incr_itimeout(Prop::SeeInvis, more);
        }
        // not modelled: set_mimic_blocking, see_monsters and newsym (display, M8)
        if msg && !self.blind() {
            say(
                events,
                QuaffLine::ThroughYourselfButVisible.text(self.locale),
            );
            return Quaffed::Shown;
        }
        Quaffed::Unknown
    }

    // C: potion.c peffect_paralysis
    pub(crate) fn peffect_paralysis(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if self.free_action() {
            return say(events, Messages::you_stiffen(loc));
        }
        if self.levitation() || self.is_airlevel() || self.is_waterlevel() {
            say(events, QuaffLine::MotionlesslySuspended.text(loc));
        } else if self.usteed().is_some() {
            say(events, Messages::cast_line(CastLine::FrozenInPlace, loc));
        } else {
            let foot = self.body_part(self.player_id, Part::Foot);
            let surface = self.surface(self.hero_coord());
            say(events, &Messages::feet_are_frozen(foot, surface, loc));
        }
        let turns = self.rn1(10, 25 - 12 * buc_sign(otmp.buc)) as u32;
        self.nomul_wake(turns, true);
        self.moveloop.multi_reason = Some(MultiReason::FrozenByAPotion);
        self.exercise(Attr::Dex, false, events);
    }

    // C: potion.c peffect_sleeping
    pub(crate) fn peffect_sleeping(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        if self.sleep_resistance() || self.free_action() {
            self.monstseesu(M_SEEN_SLEEP);
            return say(events, Messages::you_yawn(self.locale));
        }
        say(events, QuaffLine::SuddenlyFallAsleep.text(self.locale));
        self.monstunseesu(M_SEEN_SLEEP);
        let turns = self.rn1(10, 25 - 12 * buc_sign(otmp.buc)) as u32;
        self.fall_asleep(turns, true, events);
    }

    /// Sickness; `fromsink` is C's `otmp->fromsink`.
    // C: potion.c peffect_sickness
    pub(crate) fn peffect_sickness(
        &mut self,
        otmp: &ItemRecord,
        fromsink: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let healer = self.role_is(RoleId::Healer);
        say(events, Messages::tastes_like_poison(loc));
        if otmp.buc == Buc::Blessed {
            say(events, &Messages::in_fact_it_was(true, loc));
            if !healer {
                // a blessed potion from the sink is not possible
                self.losehp(1, Killer::an("mildly contaminated potion"), events);
            }
        } else {
            if self.poison_resistance() {
                say(events, &Messages::in_fact_it_was(false, loc));
            }
            if healer {
                say(events, QuaffLine::Immunized.text(loc));
            } else {
                self.potion_poisons(otmp.buc == Buc::Cursed, fromsink, events);
            }
        }
        if self.ending.game.is_none() && self.hallucination() {
            say(events, QuaffLine::BackToYourSenses.text(loc));
            self.make_hallucinated(0, false, events);
        }
    }

    /// The poison of an unblessed potion takes an attribute and hit points.
    // C: part of `peffect_sickness` (potion.c)
    fn potion_poisons(&mut self, cursed: bool, fromsink: bool, events: &mut Vec<GameEvent>) {
        let resists = self.poison_resistance();
        let typ = self.rn2(6) as usize;
        let contaminant = match (resists, fromsink) {
            (true, true) => Killer::by("mildly contaminated tap water"),
            (true, false) => Killer::an("mildly contaminated potion"),
            (false, true) => Killer::by("contaminated tap water"),
            (false, false) => Killer::an("contaminated potion"),
        };
        if !self.fixed_abil() {
            say(events, &self.poisontell(typ, false));
            let loss = if resists { 1 } else { self.rn1(4, 3) };
            self.adjattrib_into(Attr::ALL[typ], -loss, 1, events);
        }
        let damage = match resists {
            false => self.rnd(10) + if cursed { 5 } else { 0 },
            // random loss is so that unblessed is poorer than blessed
            true => 1 + self.rn2(2),
        };
        if !self.losehp(damage as i32, contaminant, events) {
            self.exercise(Attr::Con, false, events);
        }
    }

    // C: potion.c peffect_confusion
    pub(crate) fn peffect_confusion(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let quaffed = if self.confusion() {
            Quaffed::Nothing
        } else if self.hallucination() {
            say(events, QuaffLine::TrippyFeeling.text(self.locale));
            Quaffed::Unknown
        } else {
            say(events, QuaffLine::WhereAmI.text(self.locale));
            Quaffed::Shown
        };
        let more = self.rn1(7, 16 - 8 * buc_sign(otmp.buc)) as u32;
        let old = self.hero.afflictions.transient.confused;
        self.make_confused(old + more, false, events);
        quaffed
    }

    /// A potion of speed: fast for a while, and a little faster for good
    /// unless it is cursed, or her legs heal; the spell for a while only.
    // C: potion.c peffect_speed
    pub(crate) fn peffect_speed(
        &mut self,
        is_speed: bool,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let cursed = otmp.buc == Buc::Cursed;
        // skip when mounted; heal_legs() would heal steed's legs
        if is_speed && self.wounded_legs() && !cursed && self.usteed().is_none() {
            self.heal_legs(0, events);
            return Quaffed::Unknown;
        }
        let duration = self.rn1(10, 100 + 60 * buc_sign(otmp.buc));
        self.speed_up(duration, events);
        // non-cursed potion grants intrinsic speed
        let intrinsic = self.uprop(Prop::Fast).intrinsic & INTRINSIC != 0;
        if is_speed && !cursed && !intrinsic {
            say(events, Messages::quickness_feels_natural(self.locale));
            self.set_intrinsic(Prop::Fast, FROMOUTSIDE);
        }
        Quaffed::Shown
    }

    // C: potion.c peffect_blindness
    pub(crate) fn peffect_blindness(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let blind = self.blind();
        let w = self.uprop(Prop::Blinded);
        let timed = self.hero.afflictions.transient.blinded > 0;
        let overridden = (timed || w.intrinsic != 0 || w.extrinsic != 0) && w.blocked != 0;
        let more = self.rn1(200, 250 - 125 * buc_sign(otmp.buc)) as u32;
        let old = self.hero.afflictions.transient.blinded;
        self.make_blinded(old + more, !blind, events);
        match blind || overridden {
            true => Quaffed::Nothing,
            false => Quaffed::Shown,
        }
    }

    // C: potion.c peffect_healing
    pub(crate) fn peffect_healing(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        let feel = Messages::feel_better_by_spell(self.you_feel(), false, self.locale);
        say(events, &feel);
        let (blessed, cursed) = (otmp.buc == Buc::Blessed, otmp.buc == Buc::Cursed);
        let hp = 8 + self.d((4 + 2 * buc_sign(otmp.buc)) as u32, 4) as i32;
        self.healup(hp, i32::from(!cursed), blessed, !cursed, events);
        self.exercise(Attr::Con, true, events);
    }

    // C: potion.c peffect_extra_healing
    pub(crate) fn peffect_extra_healing(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        let feel = Messages::feel_better_by_spell(self.you_feel(), true, self.locale);
        say(events, &feel);
        let hp = 16 + self.d((4 + 2 * buc_sign(otmp.buc)) as u32, 8) as i32;
        let nxtra = match otmp.buc {
            Buc::Blessed => 5,
            Buc::Uncursed => 2,
            Buc::Cursed => 0,
        };
        self.healup(hp, nxtra, otmp.buc != Buc::Cursed, true, events);
        self.make_hallucinated(0, true, events);
        self.exercise(Attr::Con, true, events);
        self.exercise(Attr::Str, true, events);
        // a steed's legs are not hers
        if otmp.buc == Buc::Blessed && self.usteed().is_none() {
            self.heal_legs(0, events);
        }
    }

    // C: potion.c peffect_full_healing
    pub(crate) fn peffect_full_healing(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        let (blessed, cursed) = (otmp.buc == Buc::Blessed, otmp.buc == Buc::Cursed);
        let feel = Messages::healed_or_lackluster(self.you_feel(), true, self.locale);
        say(events, &feel);
        self.healup(400, 4 + 4 * buc_sign(otmp.buc), !cursed, true, events);
        // restore one lost level if blessed: of several, half come back
        if blessed && self.hero_level() < self.progress.level_max {
            self.progress.level_max -= 1;
            self.pluslvl(false, events);
        }
        self.make_hallucinated(0, true, events);
        self.exercise(Attr::Str, true, events);
        self.exercise(Attr::Con, true, events);
        // a blessed potion heals also a steed's legs
        if blessed || (!cursed && self.usteed().is_none()) {
            self.heal_legs(0, events);
        }
    }

    // C: potion.c peffect_gain_energy
    pub(crate) fn peffect_gain_energy(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        let cursed = otmp.buc == Buc::Cursed;
        if cursed {
            let feel = Messages::healed_or_lackluster(self.you_feel(), false, self.locale);
            say(events, &feel);
        } else {
            say(events, QuaffLine::MagicalEnergies.text(self.locale));
        }
        let dice = (2 + buc_sign(otmp.buc)) as u32;
        let num = self.d(dice, 6) as i32 * if cursed { -1 } else { 1 };
        let max = (self.player_max_pw as i32 + num).max(0);
        self.player_max_pw = max as u32;
        self.raise_uenpeak();
        self.player_pw = (self.player_pw as i32 + 3 * num).clamp(0, max) as u32;
        self.exercise(Attr::Wis, true, events);
    }

    /// C `u.uhs`: 0 `SATIATED` to 6 `STARVED`.
    fn c_uhs(&self) -> u32 {
        6 - self.uhs as u32
    }

    /// The effect of a potion, and what it shows. `fromsink` is C's
    /// `otmp->fromsink`.
    // C: potion.c peffects
    pub(crate) fn peffects(
        &mut self,
        otyp: K,
        otmp: &ItemRecord,
        fromsink: bool,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        match otyp {
            K::POT_HALLUCINATION => return self.peffect_hallucination(otmp, events),
            K::POT_BOOZE => return self.peffect_booze(otmp, events),
            K::POT_ENLIGHTENMENT => return self.peffect_enlightenment(otmp, events),
            K::POT_INVISIBILITY => return self.peffect_invisibility(otmp, events),
            K::POT_SEE_INVISIBLE => return self.peffect_see_invisible(false, otmp, events),
            K::POT_FRUIT_JUICE => return self.peffect_see_invisible(true, otmp, events),
            K::POT_MONSTER_DETECTION => return self.peffect_monster_detection(otmp, events),
            K::POT_OBJECT_DETECTION => return self.peffect_object_detection(otmp, events),
            K::POT_CONFUSION => return self.peffect_confusion(otmp, events),
            K::POT_SPEED => return self.peffect_speed(true, otmp, events),
            K::POT_BLINDNESS => return self.peffect_blindness(otmp, events),
            K::POT_LEVITATION => return self.peffect_levitation(otmp, events),
            K::POT_WATER => return self.peffect_water(otmp, events),
            K::POT_PARALYSIS => self.peffect_paralysis(otmp, events),
            K::POT_SLEEPING => self.peffect_sleeping(otmp, events),
            K::POT_SICKNESS => self.peffect_sickness(otmp, fromsink, events),
            K::POT_HEALING => self.peffect_healing(otmp, events),
            K::POT_EXTRA_HEALING => self.peffect_extra_healing(otmp, events),
            K::POT_FULL_HEALING => self.peffect_full_healing(otmp, events),
            K::POT_GAIN_ENERGY => self.peffect_gain_energy(otmp, events),
            K::POT_POLYMORPH => self.peffect_polymorph(otmp, events),
            K::POT_OIL => {
                // not modelled: burning oil, and what exercise says of it (M7)
                let line = Messages::oil_goes_down(otmp.buc == Buc::Cursed, self.locale);
                say(events, line);
            }
            K::POT_ACID => {
                self.peffect_acid(otmp.buc, events);
                return Quaffed::Unknown;
            }
            K::POT_RESTORE_ABILITY => {
                self.peffect_restore_ability(otmp.buc, true, events);
                return Quaffed::Unknown;
            }
            K::POT_GAIN_ABILITY => return self.peffect_gain_ability(otmp.buc, events),
            K::POT_GAIN_LEVEL => {
                self.peffect_gain_level(otmp.buc, events);
                if otmp.buc == Buc::Cursed {
                    return Quaffed::Unknown;
                }
            }
            _ => return Quaffed::Nothing,
        }
        Quaffed::Shown
    }
}
