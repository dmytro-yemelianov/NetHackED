//! Riding (C steed.c). The saddle is in `saddle`, getting on in `mount`,
//! getting off in `dismount`, the steed below a wand in `zap`.

mod dismount;
mod hazards;
mod mount;
mod saddle;
mod zap;

pub(crate) use dismount::Dismount;

use nethacked_arena::ActorId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{bigmonst, humanoid, is_swimmer, verysmall};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{MonsterSpeciesId, Prop};
use nethacked_i18n::monnam::{mon_nam, monnam_cap, x_monnam, Article, Sex, SUPPRESS_SADDLE};
use nethacked_i18n::{DismountLine, KickSteed, Messages, MonGender, RiderLine};
use nethacked_types::{Direction, Skill, SkillLevel};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::mtravel::levels::helpless;
use crate::world::{say, SimulationWorld};

/// C `MAXULEV / 2 + 5`: her level and its tameness against this.
const RIDER_ROLL: u32 = 30 / 2 + 5;

impl SimulationWorld {
    /// C `doride`: `#ride` towards `dir`, or off the steed when there is none.
    // not modelled: the wizard's "Force the mount to succeed?" and `mount_steed`'s
    // "Heal your leg(s)?" (M8)
    // C: steed.c doride
    pub(crate) fn doride(&mut self, dir: Option<Direction>, events: &mut Vec<GameEvent>) {
        if self.usteed().is_some() {
            self.dismount_steed(Dismount::ByChoice, events);
            return self.scheduler.hero_act(NORMAL_SPEED);
        }
        let Some(dir) = dir.and_then(|dir| self.getdir(dir, events)) else {
            return;
        };
        let (u, (dx, dy)) = (self.hero_coord(), dir.delta());
        if let Some(at) = isok(u.x as i32 + dx as i32, u.y as i32 + dy as i32) {
            let took = self.mount_steed(self.m_at(at), at, events);
            self.command_time(took);
        }
    }

    /// C `can_ride(mtmp)`: whether she can ride it; `can_saddle` as well.
    // C: steed.c can_ride
    pub(crate) fn can_ride(&self, mon: ActorId) -> bool {
        let tame = self.arena.actors.get(mon).is_some_and(|m| m.is_tame);
        let fits = |d| humanoid(d) && !verysmall(d) && !bigmonst(d);
        tame && self.youmonst_data().is_some_and(fits)
            && (!self.plight.uinwater || self.mdat(mon).is_some_and(is_swimmer))
    }

    /// C `u.usteed && P_SKILL(P_RIDING) < P_BASIC`: the steed of a rider who
    /// cannot reach down from it.
    pub(crate) fn unskilled_rider(&self) -> Option<ActorId> {
        let unskilled = self.hero.skills.level(Skill::Riding) < SkillLevel::Basic;
        self.usteed().filter(|_| unskilled)
    }

    /// C `exercise_steed()`: she and her steed have moved; many turns of
    /// riding exercise the skill.
    // C: steed.c exercise_steed
    pub(crate) fn exercise_steed(&mut self, events: &mut Vec<GameEvent>) {
        if self.usteed().is_none() {
            return;
        }
        self.hero.urideturns += 1;
        if self.hero.urideturns >= 100 {
            self.hero.urideturns = 0;
            self.use_skill(Some(Skill::Riding), 1, events);
        }
    }

    /// C `mhe(mon)` and its gender: `pronoun_gender(mon, PRONOUN_HALLU)`.
    pub(crate) fn mhe(&mut self, mon: ActorId) -> &'static str {
        self.pronoun_sex(mon).he(self.locale)
    }

    fn pronoun_sex(&mut self, mon: ActorId) -> Sex {
        match self.mon_gender(mon) {
            MonGender::Male => Sex::Male,
            MonGender::Female => Sex::Female,
            MonGender::Neuter => Sex::Neuter,
            MonGender::Group => Sex::Group,
        }
    }

    /// C `kick_steed()`: she kicks or whips her steed. One that is helpless
    /// may wake; one that is not gallops, or throws her.
    // C: steed.c kick_steed
    pub(crate) fn kick_steed(&mut self, events: &mut Vec<GameEvent>) {
        let Some(steed) = self.usteed() else {
            return;
        };
        if helpless(&self.arena.actors[steed]) {
            return self.kick_helpless(steed, events);
        }
        // make the steed less tame and check if it resists
        let tame = self.arena.actors[steed].tameness.saturating_sub(1);
        self.set_mtame(steed, tame);
        if tame == 0 && self.arena.actors[steed].mon.mleashed {
            self.m_unleash(steed, true, events);
        }
        if tame == 0 || self.hero_level() + tame < self.rnd(RIDER_ROLL) {
            return self.dismount_steed(Dismount::Thrown, events);
        }
        let who = monnam_cap(&self.monster_view(steed), self.locale);
        self.kick_steed_says(KickSteed::Gallops(&who), events);
        self.hero.ugallop += i64::from(self.rn1(20, 30));
    }

    /// `dokick` from the saddle.
    // C: part of dokick.c dokick
    pub(crate) fn kicks_the_steed(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let Some(steed) = self.usteed() else {
            return false;
        };
        let who = mon_nam(&self.monster_view(steed), self.locale);
        self.kick_steed_says(KickSteed::Kicked(&who), events);
        self.kick_steed(events);
        true
    }

    /// A kick at a steed that sleeps or cannot move.
    // C: part of steed.c kick_steed
    fn kick_helpless(&mut self, steed: ActorId, events: &mut Vec<GameEvent>) {
        let he = self.mhe(steed);
        let m = &self.arena.actors[steed].mon;
        let reached = (m.mcanmove || m.mfrozen != 0) && self.rn2(2) == 0;
        if !reached {
            return self.kick_steed_says(KickSteed::NoResponse(he), events);
        }
        let m = &mut self.arena.actors[steed].mon;
        if m.mcanmove {
            m.msleeping = false;
        } else if m.mfrozen > 2 {
            m.mfrozen -= 2;
        } else {
            (m.mfrozen, m.mcanmove) = (0, true);
        }
        if helpless(&self.arena.actors[steed]) {
            return self.kick_steed_says(KickSteed::Stirs(he), events);
        }
        let sex = self.pronoun_sex(steed);
        self.kick_steed_says(KickSteed::Rouses(he, sex), events);
    }

    pub(crate) fn kick_steed_says(&self, line: KickSteed, events: &mut Vec<GameEvent>) {
        say(events, &Messages::kick_steed_line(line, self.locale));
    }

    /// C `poly_steed(steed, oldshape)`: her steed has taken on a new shape.
    // C: steed.c poly_steed
    pub(crate) fn poly_steed(
        &mut self,
        steed: ActorId,
        oldshape: Option<MonsterSpeciesId>,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.can_saddle(steed) || !self.can_ride(steed) {
            // can't get here: the change of form took the saddle, and her, off
            return self.dismount_steed(Dismount::Fell, events);
        }
        let view = self.monster_view(steed);
        let suppress = SUPPRESS_SADDLE;
        let who = x_monnam(&view, Article::Your, None, suppress, false, self.locale);
        let new = self.mdat(steed).and_then(|d| d.id) != oldshape;
        self.dismount_says(DismountLine::Adjust { who: &who, new }, events);
        // riding blocks stealth unless hero+steed fly
        self.steed_vs_stealth();
    }

    /// Says what happens to a rider.
    pub(crate) fn rider_says(&self, line: RiderLine, events: &mut Vec<GameEvent>) {
        say(events, &Messages::rider_line(line, self.locale));
    }

    /// C `an(pmname(steed->data, Mgender(steed)))`, for the cause of a death.
    pub(crate) fn a_steed(&self, steed: ActorId) -> String {
        nethacked_i18n::an(self.pmname_of(steed))
    }

    /// C `steed_vs_stealth()`: riding blocks stealth unless both fly.
    // C: polyself.c steed_vs_stealth
    pub(crate) fn steed_vs_stealth(&mut self) {
        let loud = self.usteed().is_some() && !self.flying() && !self.levitation();
        let stealth = self.hero_props.get_mut(Prop::Stealth);
        match loud {
            true => stealth.blocked |= FROMOUTSIDE,
            false => stealth.blocked &= !FROMOUTSIDE,
        }
    }
}
