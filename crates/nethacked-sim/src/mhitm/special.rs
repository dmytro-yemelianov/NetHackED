//! The attacks of `mattackm` that are not blows by hand: the hug, the
//! gaze, the explosion, engulfing, breath and spit (C mhitm.c `mattackm`).

use nethacked_arena::ActorId;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::monnam::mon_nam;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, AttackType as At};

use super::attack::{Round, Slot};
use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C mattackm: the attacks that are not blows by hand: the hug, the
    /// gaze, the explosion, engulfing, breath and spit.
    // C: mhitm.c mattackm
    pub(super) fn mattackm_special(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        i: usize,
        mattk: &Attack,
        r: &mut Round,
        events: &mut Vec<GameEvent>,
    ) -> Slot {
        let made = |strike: bool, attk: bool| Slot::Made {
            strike,
            attk,
            mwep: None,
        };
        match mattk.at {
            // automatic if the previous two attacks succeed
            At::Hug => {
                let mut strike = i >= 2 && r.res[i - 1] == MAttk::HIT && r.res[i - 2] == MAttk::HIT;
                if strike {
                    if self.failed_grab(magr, mdef, mattk, events) {
                        strike = false;
                    } else {
                        r.res[i] = self.hitmm(magr, mdef, mattk, None, 0, events);
                    }
                }
                made(strike, true)
            }
            At::Gaze => {
                r.res[i] = self.gazemm(magr, mattk, mdef, events);
                made(false, true)
            }
            // no explosions from a distance
            At::Explode if self.distmin_mm(magr, mdef) > 1 => Slot::Skip,
            At::Explode => {
                r.res[i] = self.explmm(magr, mdef, mattk, events);
                // a cancelled one makes no attack; else an automatic hit
                let hit = r.res[i] != MAttk::MISS;
                made(hit, hit)
            }
            At::Engulf => self.mattackm_engulf(magr, mdef, i, mattk, r, events),
            At::Breath | At::Spit => self.mattackm_breath(magr, mdef, i, mattk, r, events),
            _ => made(false, false), // no attack
        }
    }

    /// C mattackm, `AT_ENGL`: a shade cannot be swallowed, nor a defender
    /// out of reach; an engulfer of the hero keeps her.
    // C: mhitm.c mattackm
    fn mattackm_engulf(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        i: usize,
        mattk: &Attack,
        r: &mut Round,
        events: &mut Vec<GameEvent>,
    ) -> Slot {
        let made = |strike: bool| Slot::Made {
            strike,
            attk: true,
            mwep: None,
        };
        if self.mdat(mdef).and_then(|d| d.id) == Some(M::SHADE) {
            // no silver teeth...
            if self.attack.vis {
                let whom = mon_nam(&self.monster_view(mdef), self.locale);
                let line = Messages::engulf_futile(&self.monster_view(magr), &whom, self.locale);
                say(events, &line);
            }
            return made(false);
        }
        if self.is_usteed(mdef) {
            return made(false);
        }
        if self.distmin_mm(magr, mdef) > 1 {
            return Slot::Skip;
        }
        // engulfing attacks are directed at the hero if possible
        if self.engulfing_u(magr) {
            return made(false);
        }
        if r.tmp <= self.rnd(20 + i as u32) as i32 {
            self.missmm(magr, mdef, mattk, events);
            return made(false);
        }
        // a purple worm can't swallow an unsolid monster
        if self.failed_grab(magr, mdef, mattk, events) {
            return made(false);
        }
        r.res[i] = self.gulpmm(magr, mattk, mdef, events);
        made(true)
    }

    /// C mattackm, `AT_BREA` and `AT_SPIT`: ranged attacks are not made at
    /// point blank range.
    // C: mhitm.c mattackm
    fn mattackm_breath(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        i: usize,
        mattk: &Attack,
        r: &mut Round,
        events: &mut Vec<GameEvent>,
    ) -> Slot {
        if self.monnear(magr, self.arena.actors[mdef].coord) {
            return Slot::Made {
                strike: false,
                attk: false,
                mwep: None,
            };
        }
        let mm = match mattk.at {
            At::Breath => self.breamm(magr, mattk, mdef, events),
            _ => self.spitmm(magr, mattk, mdef, events),
        };
        let strike = self.mattackm_ranged(magr, mdef, mm, &mut r.res[i]);
        Slot::Made {
            strike,
            attk: true,
            mwep: None,
        }
    }
}
