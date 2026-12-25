//! Magicbane's own effects (C artifact.c `Mb_hit`).

use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_i18n::{MbVerb, Messages};
use nethacked_types::{AttackType, ItemClass};

use super::hit::ArtiHit;
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::mdeath::sticks;
use crate::mgear::species::attacktype;
use crate::ray::c_oclass;
use crate::world::{say, SimulationWorld};

/// C `MB_MAX_DIEROLL / 2`.
const SCARE_DIEROLL: i32 = 4;

impl SimulationWorld {
    /// C `Mb_hit`: the magic-absorbing blade probes, stuns, scares or
    /// cancels; its effects also boost the damage. Whether it told the blow.
    // C: artifact.c Mb_hit
    pub(super) fn mb_hit(
        &mut self,
        hit: ArtiHit,
        applies: bool,
        dmg: &mut i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let spe = i32::from(self.arena.items[hit.otmp].enchantment);
        // the most severe effects are less likely at higher enchantment
        let scare_dieroll = match spe {
            3.. => SCARE_DIEROLL >> (spe / 3).min(31),
            _ => SCARE_DIEROLL,
        };
        // a target that resisted the damage bonus is less likely affected
        let dieroll = hit.dieroll + i32::from(!applies);
        let mut do_stun = spe.max(0) < self.rn2(if applies { 11 } else { 7 }) as i32;
        let mut verb = MbVerb::Probe;
        *dmg += self.rnd(4) as i32;
        for (happens, worse) in [
            (do_stun, MbVerb::Stun),
            (dieroll <= scare_dieroll, MbVerb::Scare),
            (dieroll <= scare_dieroll / 2, MbVerb::Cancel),
        ] {
            if happens {
                verb = worse;
                *dmg += self.rnd(4) as i32;
            }
        }
        // give the hit message prior to inflicting the effects
        let told = hit.youattack || hit.youdefend || hit.vis;
        let mut hittee = self.hittee(hit);
        let hallu = self.hallucination();
        if told {
            let line = Messages::mb_strikes(verb, hallu, hittee.as_deref(), self.locale);
            say(events, &line);
            let m = &self.arena.actors[hit.mdef];
            if verb == MbVerb::Probe && !hit.youdefend && !self.canspotmon(m) {
                self.map_invisible(m.coord);
            }
        }
        let resisted = match verb {
            MbVerb::Cancel => !self.mb_cancels(hit, &mut hittee, dmg, events),
            MbVerb::Scare => !self.mb_scares(hit, *dmg, events),
            MbVerb::Stun => false,
            MbVerb::Probe => {
                self.mb_probes(hit, spe, events);
                false
            }
        };
        if matches!(verb, MbVerb::Cancel | MbVerb::Scare) && !resisted {
            do_stun = false;
        }
        let (stun, confuse) = self.mb_dazes(hit, do_stun, verb, events);
        if told {
            self.mb_aftermath(hittee.as_deref(), (resisted, stun, confuse), events);
        }
        told
    }

    // C: part of artifact.c Mb_hit
    fn mb_probes(&mut self, hit: ArtiHit, spe: i32, events: &mut Vec<GameEvent>) {
        let odds = 3 * spe.unsigned_abs();
        if hit.youattack && (spe == 0 || self.rn2(odds) == 0) {
            let hallu = self.hallucination();
            say(events, Messages::mb_insightful(hallu, self.locale));
            self.probe_monster(hit.mdef, events); // pre-damage status
        }
    }

    /// The stun, unless a worse effect took its place, and the confusion that
    /// all this magic may bring; which of them has still to be told.
    // C: artifact.c Mb_hit
    fn mb_dazes(
        &mut self,
        hit: ArtiHit,
        do_stun: bool,
        verb: MbVerb,
        events: &mut Vec<GameEvent>,
    ) -> (bool, bool) {
        if do_stun {
            if hit.youdefend {
                let left = self.hero.afflictions.transient.stunned;
                self.make_stunned(left + 3, false, events);
            } else {
                self.arena.actors[hit.mdef].mon.mstun = true;
            }
        }
        let confuse = self.rn2(12) == 0;
        if confuse {
            if hit.youdefend {
                let left = self.hero.afflictions.transient.confused;
                self.make_confused(left + 4, false, events);
            } else {
                self.arena.actors[hit.mdef].mon.mconf = true;
            }
        }
        // the hit's own line has told a stun it chose
        (do_stun && verb != MbVerb::Stun, confuse)
    }

    /// The lines of the side-effects.
    // C: artifact.c Mb_hit
    fn mb_aftermath(
        &self,
        hittee: Option<&str>,
        (resisted, stun, confuse): (bool, bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        if resisted {
            // not modelled: shieldeff, a display effect (M8)
            say(events, &Messages::mb_resists(hittee, self.locale));
        }
        if stun || confuse {
            say(
                events,
                &Messages::mb_dazed(hittee, stun, confuse, self.locale),
            );
        }
    }

    /// `MB_INDEX_CANCEL`: whether `mdef` was cancelled; its energy goes to
    /// the hero who strikes, hers is lost.
    // C: artifact.c Mb_hit
    fn mb_cancels(
        &mut self,
        hit: ArtiHit,
        hittee: &mut Option<String>,
        dmg: &mut i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let shape = |w: &Self| w.mdat(hit.mdef).and_then(|d| d.id);
        let old_mdat = shape(self);
        if !self.cancel_monst(hit.mdef, hit.otmp, hit.youattack, false, false, events) {
            return false;
        }
        let now = shape(self);
        if hit.youdefend {
            if now != old_mdat {
                *dmg = 0; // rehumanized, so no more damage
            }
            if self.player_max_pw > 0 {
                self.player_max_pw -= 1;
                self.player_pw = self.player_pw.saturating_sub(1);
                say(events, Messages::lose_magical_energy(self.locale));
            }
            return true;
        }
        // canceled shapeshifter/vamp may have changed forms
        if now != old_mdat {
            *hittee = self.hittee(hit);
        }
        if now == Some(Pm::CLAY_GOLEM) {
            self.arena.actors[hit.mdef].hp = 1; // cancelled clay golems will die
        }
        let caster = self
            .mdat(hit.mdef)
            .is_some_and(|d| attacktype(d, AttackType::Magic));
        if hit.youattack && caster {
            self.player_max_pw += 1;
            self.raise_uenpeak();
            self.player_pw += 1;
            say(events, Messages::absorb_magical_energy(self.locale));
        }
        true
    }

    /// `MB_INDEX_SCARE`: whether `mdef` was scared.
    // C: artifact.c Mb_hit
    fn mb_scares(&mut self, hit: ArtiHit, dmg: i32, events: &mut Vec<GameEvent>) -> bool {
        if !hit.youdefend {
            let weapon = c_oclass(ItemClass::Weapon);
            if self.rn2(2) != 0 && self.resist(hit.mdef, weapon, 0, 0, events) {
                return false;
            }
            let fleemsg = self.arena.actors[hit.mdef].hp as i32 > dmg;
            self.monflee(hit.mdef, 3, false, fleemsg, events);
            return true;
        }
        if self.antimagic() {
            return false;
        }
        self.nomul_helpless(3, NoMoveMsg::Silent, MultiReason::ScaredStiff);
        let held = hit.magr.filter(|m| self.plight.ustuck == Some(*m));
        if let Some(magr) = held.filter(|_| self.youmonst_data().is_some_and(sticks)) {
            self.set_ustuck(None);
            let line = Messages::you_release(&self.monster_view(magr), self.locale);
            say(events, &line);
        }
        true
    }
}
