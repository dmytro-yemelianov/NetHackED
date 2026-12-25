//! The blows of a form's own body (C uhitm.c `hmonas`): claws, bites, kicks,
//! the hug, the explosion and the engulfing.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{has_head, haseyes, hug_throttles, humanoid, mindless};
use nethacked_data::WornMask;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{BodyBlow, EngulfLine, Grip, MealLine, Messages};
use nethacked_types::{Attack, AttackType as At};

use super::forms::{FormBlows, Step};
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mon_types::MAttk;
use crate::ray::exclam;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `hmonas`: a claw, a touch, a kick, a bite, a sting, a butt or a
    /// tentacle, without a weapon.
    // C: part of uhitm.c hmonas
    pub(super) fn form_body(
        &mut self,
        f: &mut FormBlows,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        let mattk = f.mattk;
        let swing = self.swing(mon, (&mattk, None), &mut f.attknum, 0, events);
        if !swing.hits() && !self.plight.uswallow {
            let wouldhavehit = swing.tmp + swing.penalty > swing.dieroll;
            self.missum(mon, &mattk, wouldhavehit, events);
            return Step::Answer;
        }
        let compat = match self.plight.uswallow {
            true => 0,
            false => self.could_seduce(self.player_id, mon, Some(&mattk)),
        };
        let whom = self.mon_nam(&self.arena.actors[mon]);
        if compat != 0 {
            let sees = self.arena.actors[mon].mon.mcansee && self.mdat(mon).is_some_and(haseyes);
            let line = Messages::you_approach(sees, compat == 2, &whom, self.locale);
            say(events, &line);
            // doesn't anger it; no wakeup()
            f.sum[f.i] = self.damageum(mon, &mattk, 0, events);
            return Step::Answer;
        }
        self.wakeup(mon, true, events);
        let (verb, specialdmg, silverhit) = self.form_touches(f, mon);
        if self.weapon_target(mon).shade && specialdmg == 0 {
            let clawed = mattk.at == At::Claw && self.mdat(mon).is_some_and(humanoid);
            let what = if clawed { BodyBlow::Attack } else { verb };
            say(
                events,
                &Messages::body_passes_through(what, &whom, self.locale),
            );
            return Step::Answer;
        }
        // either not a shade or no special silver/blessed damage, other
        // unsolid monsters are immune to AT_TUCH+AD_WRAP
        if self.failed_grab(self.player_id, mon, &mattk, events) {
            return Step::Answer; // miss; message already given
        }
        let whom = self.mon_nam(&self.arena.actors[mon]);
        if mattk.at == At::Tentacle {
            say(events, &Messages::your_tentacles_suck(&whom, self.locale));
        } else {
            let verb = match mattk.at {
                At::Claw => BodyBlow::Hit, // not "claws"
                _ => verb,
            };
            say(
                events,
                &Messages::you_strike_with_body(verb, &whom, self.locale),
            );
            self.silver_sears(mon, silverhit, events);
        }
        f.sum[f.i] = self.damageum(mon, &mattk, specialdmg, events);
        Step::Answer
    }

    /// `hmonas`: what touches the target, and the blessed and silver bonus of
    /// what is worn there. For more than one claw, 'even' claw or touch
    /// attacks use dominant hand or paw, 'odd' ones use non-dominant hand for
    /// ring interaction.
    // C: part of uhitm.c hmonas
    fn form_touches(&mut self, f: &mut FormBlows, mon: ActorId) -> (BodyBlow, i32, WornMask) {
        let (verb, mask) = match f.mattk.at {
            At::Claw | At::Touch => {
                f.odd_claw = !f.odd_claw;
                let mut mask = WornMask::W_ARMG;
                if f.odd_claw || !f.multi_claw {
                    mask = mask | WornMask::W_RINGL;
                }
                if !f.odd_claw || !f.multi_claw {
                    mask = mask | WornMask::W_RINGR;
                }
                let touch = f.mattk.at == At::Touch;
                let verb = if touch {
                    BodyBlow::Touch
                } else {
                    BodyBlow::Claws
                };
                (verb, mask)
            }
            At::Kick => (BodyBlow::Kick, WornMask::W_ARMF),
            At::Butt => (BodyBlow::HeadButt, WornMask::W_ARMH),
            // assumes mind flayer's tentacles-on-head rather than sea
            // monster's tentacle-as-arm
            At::Tentacle => return (BodyBlow::Tentacles, 0, WornMask(0)),
            At::Bite => return (BodyBlow::Bite, 0, WornMask(0)),
            _ => return (BodyBlow::Sting, 0, WornMask(0)),
        };
        let (specialdmg, silverhit) = self.special_dmgval(self.player_id, mon, mask);
        (verb, specialdmg, silverhit)
    }

    /// `hmonas`'s AT_HUGS: automatic if prev two attacks succeed, or if
    /// already grabbed in a previous attack.
    // C: part of uhitm.c hmonas
    pub(super) fn form_hug(
        &mut self,
        f: &mut FormBlows,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        // choking hug/throttling grab of a rope golem uses hands (gloves or
        // rings); normal hug uses outermost of cloak/suit/shirt
        let byhand = self.youmonst_data().is_some_and(hug_throttles);
        if self.cannot_hug(mon, byhand, events) {
            return Step::Next; // bypass passive counter-attack
        }
        self.wakeup(mon, true, events);
        let mask = match byhand {
            true => WornMask::W_ARMG | WornMask::W_RINGL | WornMask::W_RINGR,
            false => WornMask::W_ARMC | WornMask::W_ARM | WornMask::W_ARMU,
        };
        let (specialdmg, silverhit) = self.special_dmgval(self.player_id, mon, mask);
        let how = self.form_grip(f, mon, byhand, specialdmg);
        let mattk = f.mattk;
        if self.weapon_target(mon).shade {
            f.sum[f.i] = self.hugs_shade((mon, byhand), &mattk, (specialdmg, silverhit), events);
            return Step::Answer;
        }
        // can't grab unsolid creatures (checked after shade handling)
        if self.failed_grab(self.player_id, mon, &mattk, events) {
            return Step::Answer;
        }
        // hug attack against ordinary foe
        let held = self.plight.ustuck;
        if held == Some(mon) {
            let who = monnam_cap(&self.monster_view(mon), self.locale);
            say(events, &Messages::is_being_squeezed(&who, how, self.locale));
        } else if f.i >= 2 && f.sum[f.i - 1] != MAttk::MISS && f.sum[f.i - 2] != MAttk::MISS {
            // in case we're hugging a new target while already holding
            // something else
            if held.is_some() {
                self.uunstick(events);
            }
            let whom = self.mon_nam(&self.arena.actors[mon]);
            say(events, &Messages::you_grab(&whom, self.locale));
            self.set_ustuck(Some(mon));
        } else {
            return Step::Answer;
        }
        self.silver_sears(mon, silverhit, events);
        f.sum[f.i] = self.damageum(mon, &mattk, specialdmg, events);
        Step::Answer
    }

    /// `hmonas`: whether the victim of a choking hug minds it.
    // C: part of uhitm.c hmonas
    fn form_grip(
        &mut self,
        f: &mut FormBlows,
        mon: ActorId,
        byhand: bool,
        specialdmg: i32,
    ) -> Grip {
        let mut how = Grip {
            byhand,
            unconcerned: byhand && !self.can_be_strangled(mon),
        };
        if how.unconcerned {
            // change damage to 1d1; not strangling but still doing [minimal]
            // physical damage to victim's body
            (f.mattk.n, f.mattk.d) = (1, 1);
            // don't give 'unconcerned' feedback if there is extra damage or if
            // it is nearly destroyed or if creature doesn't have the mental
            // ability to be concerned in the first place
            let hp = self.arena.actors[mon].hp as i32;
            if specialdmg != 0
                || self.mdat(mon).is_some_and(mindless)
                || hp <= 1 + self.progress.udaminc.max(1)
            {
                how.unconcerned = false;
            }
        }
        how
    }

    /// `hmonas`: can't hold a holder due to subsequent ambiguity over who is
    /// holding whom; can't hug engulfer from inside; can't hug a worm tail;
    /// `byhand`: can't choke something that lacks a head, nor wielding a
    /// weapon.
    // C: part of uhitm.c hmonas
    fn cannot_hug(&mut self, mon: ActorId, byhand: bool, events: &mut Vec<GameEvent>) -> bool {
        let armed = byhand && self.uwep().is_some();
        let pd = self.mdat(mon);
        let headless = byhand && !pd.is_some_and(has_head);
        let holder = pd.is_some_and(sticks);
        let never = holder || self.plight.uswallow || self.attack.notonhead || armed || headless;
        if never && armed && !self.plight.uswallow {
            let held = self.plight.ustuck;
            if held.is_some_and(|m| !self.mdat(m).is_some_and(sticks)) {
                self.uunstick(events);
            }
        }
        never
    }

    /// `hmonas`: hugging a shade; successful if blessed outermost armor for
    /// normal hug, or blessed gloves or silver ring(s) for choking hug; deals
    /// damage but never grabs hold.
    // C: part of uhitm.c hmonas
    fn hugs_shade(
        &mut self,
        (mon, byhand): (ActorId, bool),
        mattk: &Attack,
        (specialdmg, silverhit): (i32, WornMask),
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let whom = self.mon_nam(&self.arena.actors[mon]);
        if specialdmg == 0 {
            say(
                events,
                &Messages::hug_passes_through(byhand, &whom, self.locale),
            );
            return MAttk::MISS;
        }
        let end = exclam(specialdmg);
        say(
            events,
            &Messages::you_hug_shade(byhand, &whom, end, self.locale),
        );
        self.silver_sears(mon, silverhit, events);
        self.damageum(mon, mattk, specialdmg, events)
    }

    /// `hmonas`'s AT_EXPL: she is dead in the current form.
    // C: part of uhitm.c hmonas
    pub(super) fn form_explodes(
        &mut self,
        f: &mut FormBlows,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        self.wakeup(mon, true, events);
        say(
            events,
            Messages::engulf_line(EngulfLine::YouExplode, self.locale),
        );
        f.sum[f.i] = self.explum(Some(mon), &f.mattk, events);
        self.form_dies(events);
        Step::Answer
    }

    /// `hmonas`'s AT_ENGL.
    // C: part of uhitm.c hmonas
    pub(super) fn form_engulfs(
        &mut self,
        f: &mut FormBlows,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Step {
        let mattk = f.mattk;
        let (tmp, _) = self.find_roll_to_hit(mon, mattk.at, None, &mut f.attknum, events);
        self.mon_maybe_unparalyze(mon);
        if tmp <= self.rnd(20 + f.i as u32) as i32 {
            self.missum(mon, &mattk, false, events);
            return Step::Answer;
        }
        self.wakeup(mon, true, events);
        // can't engulf unsolid creatures
        if self.weapon_target(mon).shade {
            // no specialdmg check needed
            let whom = self.mon_nam(&self.arena.actors[mon]);
            say(
                events,
                &Messages::surrounding_is_harmless(&whom, self.locale),
            );
            return Step::Answer;
        }
        if self.failed_grab(self.player_id, mon, &mattk, events) {
            return Step::Answer; // non-shade miss; message already given
        }
        f.sum[f.i] = self.gulpum(mon, &mattk, events);
        // S_ZOMBIE and S_MUMMY
        let rotten = self.mdat(mon).is_some_and(|d| matches!(d.glyph, 'Z' | 'M'));
        if f.sum[f.i] == MAttk::DEF_DIED && rotten && self.rn2(5) != 0 && !self.sick_resistance() {
            let very = self.sick_left() != 0;
            say(events, MealLine::Sick(very).text(self.locale));
            let hurt = self.rnd(8) as i32;
            self.mdamageu(mon, hurt, events);
        }
        Step::Answer
    }
}
