//! A god mends the hero's troubles (pray.c `fix_worst_trouble`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::{eyecount, nohands};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::{GlowingRing, Messages, PrayerLine};

use super::trouble::*;
use crate::afflict::SICK_ALL;
use crate::attack_state::PlnMsg;
use crate::attributes::Attr;
use crate::end::EndHow;
use crate::events::GameEvent;
use crate::sight::UTrapType;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// A line of the prayer, as it is.
    pub(super) fn pray_say(&self, line: PrayerLine, events: &mut Vec<GameEvent>) {
        say(events, line.text(self.locale));
    }

    /// C "%s %s." of `Yobjnam2(obj, "softly glow")` and amber.
    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    pub(super) fn softly_glows(&mut self, obj: ItemId, repair: bool, events: &mut Vec<GameEvent>) {
        let who = self.yobjnam2_observe(obj, None);
        let line = Messages::softly_glows_amber(&who, self.is_plural(obj), repair, self.locale);
        self.say_flagged(events, &line, PlnMsg::ObjGlows);
    }

    /// C `fix_curse_trouble(otmp, what)`: `ring` is `what`, the ring's hand.
    // C: pray.c fix_curse_trouble
    fn fix_curse_trouble(
        &mut self,
        otmp: Option<ItemId>,
        ring: Option<GlowingRing>,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(otmp) = otmp else {
            return; // C impossible: nothing to uncurse
        };
        if Some(otmp) == self.worn.uarmg && self.glib() {
            self.make_glib(0, events);
            let gloves = self.gloves_simple_name(Some(otmp));
            say(events, &Messages::slippery(gloves, false, self.locale));
            if !self.is_cursed(otmp) {
                return;
            }
        }
        // C Blindfolded_only: nothing but the blindfold blinds her
        let own = self.uprop(Prop::Blinded).intrinsic != 0;
        let only = self.blindfolded() && !own && self.hero.afflictions.transient.blinded == 0;
        if !self.blind() || (Some(otmp) == self.worn.ublindf && only) {
            match ring {
                Some(ring) => {
                    let line = Messages::ring_softly_glows(ring, self.locale);
                    self.say_flagged(events, line, PlnMsg::ObjGlows);
                }
                None => self.softly_glows(otmp, false, events),
            }
            let bknown = !self.hallucination();
            self.set_bknown(otmp, bknown);
        }
        self.uncurse(otmp);
    }

    /// `leftglow` or `rightglow` when `otmp` is one of her rings.
    fn glowing_ring(&self, otmp: Option<ItemId>) -> Option<GlowingRing> {
        match otmp {
            None => None,
            _ if otmp == self.worn.uright => Some(GlowingRing::Right),
            _ if otmp == self.worn.uleft => Some(GlowingRing::Left),
            _ => None,
        }
    }

    /// `fix_curse_trouble` of `otmp`, named by its hand if it is a ring.
    fn fix_cursed(&mut self, otmp: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let ring = self.glowing_ring(otmp);
        self.fix_curse_trouble(otmp, ring, events);
    }

    /// C `fix_worst_trouble(trouble)`.
    // C: pray.c fix_worst_trouble
    pub(super) fn fix_worst_trouble(&mut self, trouble: i32, events: &mut Vec<GameEvent>) {
        let limber = PrayerLine::MoreLimber.text(self.locale);
        let slime = PrayerLine::SlimeDisappears.text(self.locale);
        match trouble {
            STONED => self.make_stoned(0, Some(limber), 0, None, events),
            SLIMED => self.make_slimed(0, Some(slime), events),
            STRANGLED => self.fix_strangled(events),
            LAVA => {
                // teleport should always succeed, but if not, just untrap them
                if !self.safe_teleds(false, events) {
                    self.reset_utrap(true, events);
                }
                // Dissolved: the pending cause of death had it not been cured
                self.rescued_from_terrain(EndHow::Dissolved, events);
            }
            STARVING | HUNGRY => {
                let stomach = self.body_part(self.player_id, Part::Stomach);
                say(
                    events,
                    &Messages::stomach_feels_content(stomach, self.locale),
                );
                self.init_uhunger(events);
            }
            SICK => {
                self.pray_say(PrayerLine::Better, events);
                self.make_sick(0, None, false, SICK_ALL, events);
            }
            // stinking cloud, with hero vulnerable to HP loss
            REGION => self.region_safety(events),
            HIT => self.fix_low_hp(events),
            COLLAPSING => self.fix_collapsing(events),
            STUCK_IN_WALL => self.fix_stuck_in_wall(events),
            CURSED_LEVITATION => self.fix_cursed(self.levitation_item(), events),
            UNUSEABLE_HANDS => self.fix_hands(events),
            CURSED_BLINDFOLD => self.fix_curse_trouble(self.worn.ublindf, None, events),
            LYCANTHROPE => self.you_unwere(true, events),
            _ => self.fix_minor_trouble(trouble, events),
        }
    }

    /// `fix_worst_trouble`'s minor troubles.
    fn fix_minor_trouble(&mut self, trouble: i32, events: &mut Vec<GameEvent>) {
        match trouble {
            PUNISHED => {
                self.pray_say(PrayerLine::ChainDisappears, events);
                if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
                    self.buried_ball_to_freedom(events);
                } else {
                    self.unpunish(events);
                }
            }
            FUMBLING => self.fix_curse_trouble(self.fumbling_item(), None, events),
            CURSED_ITEMS => self.fix_cursed(self.worst_cursed_item(), events),
            POISONED => self.fix_poisoned(events),
            BLIND => self.fix_blind(events),
            WOUNDED_LEGS => self.heal_legs(0, events),
            STUNNED => self.make_stunned(0, true, events),
            CONFUSED => self.make_confused(0, true, events),
            HALLUCINATION => {
                self.pray_say(PrayerLine::BackInKansas, events);
                self.make_hallucinated(0, false, events);
            }
            SADDLE => {
                let steed = self.usteed();
                let saddle = steed.and_then(|s| self.which_armor(s, WornMask::W_SADDLE));
                let Some(otmp) = saddle else {
                    return;
                };
                if !self.blind() {
                    self.softly_glows(otmp, false, events);
                    self.set_bknown(otmp, true);
                }
                self.uncurse(otmp);
            }
            _ => {}
        }
    }

    // C: part of `fix_worst_trouble` (pray.c)
    fn fix_strangled(&mut self, events: &mut Vec<GameEvent>) {
        let amul = self.uamul();
        if let Some(amul) = amul.filter(|&o| self.otyp(o) == Some(K::AMULET_OF_STRANGULATION)) {
            say(events, Messages::amulet_vanishes(self.locale));
            self.useup(amul);
        }
        self.pray_say(PrayerLine::BreatheAgain, events);
        self.clear_intrinsic(Prop::Strangled, u32::MAX);
    }

    /// "Fix all troubles" keeps trying at 5 hit points or fewer, so the
    /// maximum is always boosted to be more than that.
    // C: part of `fix_worst_trouble` (pray.c)
    fn fix_low_hp(&mut self, events: &mut Vec<GameEvent>) {
        self.pray_say(PrayerLine::MuchBetter, events);
        if self.hero.upolyd() {
            let mhmax = self.arena.actors[self.player_id].max_hp as i32 + self.rnd(5) as i32;
            self.setuhpmax(mhmax.max(5 + 1), false); // acts as setmhmax()
            let you = &mut self.arena.actors[self.player_id];
            you.hp = you.max_hp;
        }
        let mut maxhp = self.uhp().1;
        if maxhp < self.hero_level() as i32 * 5 + 11 {
            maxhp += self.rnd(5) as i32;
        }
        // true: update u.uhpmax even if currently poly'd
        self.setuhpmax(maxhp.max(5 + 1), true);
        let max = self.uhp().1;
        self.set_uhp(max, max);
    }

    /// Overrides `Fixed_abil`; uncurses that if feasible.
    // C: part of `fix_worst_trouble` (pray.c)
    fn fix_collapsing(&mut self, events: &mut Vec<GameEvent>) {
        let (now, max) = self.strength_lost();
        say(events, Messages::feel_stronger(max - now > 6, self.locale));
        self.progress.attr_base[Attr::Str as usize] = max;
        if !self.fixed_abil() {
            return;
        }
        let left = self.stuck_ring(self.worn.uleft, K::RIN_SUSTAIN_ABILITY);
        let otmp = left.or_else(|| self.stuck_ring(self.worn.uright, K::RIN_SUSTAIN_ABILITY));
        if otmp.is_some() {
            self.fix_cursed(otmp, events);
        }
    }

    // C: part of `fix_worst_trouble` (pray.c)
    fn fix_stuck_in_wall(&mut self, events: &mut Vec<GameEvent>) {
        // no control, but works on no-teleport levels
        if self.safe_teleds(false, events) {
            self.pray_say(PrayerLine::SurroundingsChange, events);
            return;
        }
        // perhaps the level is completely full: as a last resort, confer
        // intrinsic wall/rock-phazing. Hero might get stuck again fairly soon.
        let turns = self.d(4, 4) + 4;
        self.set_itimeout(Prop::PassesWalls, i64::from(turns)); // 8..20
        self.pray_say(PrayerLine::MuchSlimmer, events);
    }

    // C: part of `fix_worst_trouble` (pray.c)
    fn fix_hands(&mut self, events: &mut Vec<GameEvent>) {
        if self.welded(self.uwep()) {
            return self.fix_curse_trouble(self.uwep(), None, events);
        }
        if self.hero.upolyd() && self.youmonst_data().is_some_and(nohands) {
            if !self.unchanging() {
                self.pray_say(PrayerLine::ShapeUncertain, events);
                self.rehumanize(events); // "You return to {normal} form."
            } else if let Some(amul) = self.unchanger().filter(|&o| self.is_cursed(o)) {
                // an amulet of unchanging
                self.fix_curse_trouble(Some(amul), None, events);
            }
        }
    }

    /// Overrides `Fixed_abil`; ignores items which confer that.
    // C: part of `fix_worst_trouble` (pray.c)
    fn fix_poisoned(&mut self, events: &mut Vec<GameEvent>) {
        let line = match self.hallucination() {
            true => PrayerLine::TigerInYourTank,
            false => PrayerLine::GoodHealth,
        };
        self.pray_say(line, events);
        let p = &mut self.progress;
        for (base, &max) in p.attr_base.iter_mut().zip(&p.attr_max) {
            *base = (*base).max(max);
        }
        self.encumber_msg(events);
    }

    /// Handles deafness as well as blindness.
    // C: part of `fix_worst_trouble` (pray.c)
    fn fix_blind(&mut self, events: &mut Vec<GameEvent>) {
        let cure_deaf = self.uprop(Prop::Deaf).intrinsic & TIMEOUT != 0;
        let blinded = self.hero.afflictions.transient.blinded != 0
            || self.uprop(Prop::Blinded).intrinsic != 0;
        let eye = self.body_part(self.player_id, Part::Eye);
        let one = self.youmonst_data().is_some_and(|p| eyecount(p) == 1);
        if blinded {
            self.plight.ucreamed = 0;
            self.make_blinded(0, false, events);
        }
        if cure_deaf {
            self.make_deaf(0, false, events);
        }
        let hears = cure_deaf && !self.deaf();
        let eyes = blinded.then_some((eye, one));
        if let Some(line) = Messages::eyes_and_ears(eyes, hears, self.locale) {
            say(events, &line);
        }
    }
}
