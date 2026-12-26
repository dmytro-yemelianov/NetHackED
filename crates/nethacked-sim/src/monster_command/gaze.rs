//! C polyself.c `dogaze`: a gaze that confuses, or that burns.

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::{haseyes, perceives};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::{GazeLine, Messages, PowerLine};
use nethacked_types::{AttackType, DamageType};

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::mtravel::levels::helpless;
use crate::question::ItemsAsk;
use crate::world::{say, SimulationWorld};
use nethacked_data::Prop;

/// How the walk over the monsters goes on.
enum Gazed {
    /// C's `looked` of this monster.
    Next(bool),
    /// The hero is asked before she gazes at this one.
    Asks,
    /// The floating eye's gaze froze her.
    Frozen,
}

impl SimulationWorld {
    /// C `dogaze()`: she gazes at every monster she sees. A question stops
    /// the walk; [`Self::gaze_answered`] goes on from it.
    // C: polyself.c dogaze
    pub(super) fn dogaze(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.gaze_type().is_none() {
            return false; // impossible("gaze attack %d?")
        }
        if self.blind() {
            self.power_line(PowerLine::NothingToSee, events);
            return false;
        } else if self.hallucination() {
            self.power_line(PowerLine::CantGazeHallu, events);
            return false;
        }
        if !self.pays_power(15, PowerLine::NoEnergyToGaze, events) {
            return false;
        }
        let all = self.fmon();
        self.gaze_on(&all, false, events)
    }

    /// The answer about `target`. `rest` are the monsters after it; it begins
    /// with `target` itself when she had gazed at another one before (C's
    /// `looked`, which [`ItemsAsk::GazeAt`] has no field for).
    // C: part of polyself.c dogaze
    pub(crate) fn gaze_answered(
        &mut self,
        target: ActorId,
        rest: &[ActorId],
        yes: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let before = rest.first() == Some(&target);
        let rest = &rest[usize::from(before)..];
        let gazed = match self.arena.actors.get(target).is_some_and(|m| m.hp > 0) {
            true if yes => self.gaze_hits(target, events),
            _ => Gazed::Next(true),
        };
        let took = match gazed {
            Gazed::Next(looked) => self.gaze_on(rest, before || looked, events),
            Gazed::Asks | Gazed::Frozen => true,
        };
        self.command_time(took);
    }

    /// `AD_CONF` or `AD_FIRE`, what the first gaze of her form does.
    // C: part of polyself.c dogaze
    fn gaze_type(&self) -> Option<DamageType> {
        let mut attacks = self.youmonst_data()?.attacks.iter();
        let ad = attacks.find(|a| a.at == AttackType::Gaze)?.ad;
        matches!(ad, DamageType::Confuse | DamageType::Fire).then_some(ad)
    }

    /// The walk over `mons`; whether the command is done and takes time.
    // C: part of polyself.c dogaze
    fn gaze_on(&mut self, mons: &[ActorId], mut looked: bool, events: &mut Vec<GameEvent>) -> bool {
        for (i, &mtmp) in mons.iter().enumerate() {
            if self.ending.game.is_some() {
                return true;
            }
            let seen = self
                .arena
                .actors
                .get(mtmp)
                .is_some_and(|m| m.hp > 0 && self.canseemon(m) && self.couldsee(m.coord));
            if !seen {
                continue;
            }
            match self.gaze_at(mtmp, events) {
                Gazed::Next(this) => looked |= this,
                Gazed::Frozen => return true,
                Gazed::Asks => {
                    let after = &mons[i + usize::from(!looked)..];
                    self.ask_before_gaze(mtmp, after.to_vec());
                    return false;
                }
            }
        }
        if !looked {
            self.power_line(PowerLine::GazeAtNothing, events);
        }
        true
    }

    // C: part of polyself.c dogaze
    fn ask_before_gaze(&mut self, target: ActorId, rest: Vec<ActorId>) {
        let confuse = self.gaze_type() == Some(DamageType::Confuse);
        let prompt = Messages::really_gaze(confuse, &self.monster_view(target), self.locale);
        self.ask_items(ItemsAsk::GazeAt { target, rest }, prompt, Vec::new());
    }

    fn gaze_line(&self, line: GazeLine, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let view = self.monster_view(mtmp);
        say(events, &Messages::gaze_line(line, &view, self.locale));
    }

    /// Whether she can gaze at `mtmp`, which she sees, and wants to
    /// (`flags.safe_dog` and `flags.confirm` are on).
    // C: part of polyself.c dogaze
    fn gaze_at(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> Gazed {
        let m = &self.arena.actors[mtmp];
        let perceives = self.mdat(mtmp).is_some_and(perceives);
        let sure = self.confusion();
        if self.invis() && !perceives {
            self.gaze_line(GazeLine::SeemsNotToNotice, mtmp, events);
        } else if m.mon.minvis && !self.see_invisible() {
            self.gaze_line(GazeLine::CantSeeWhere, mtmp, events);
        } else if matches!(m.mon.m_ap_type, MApType::Furniture | MApType::Object) {
            return Gazed::Next(false);
        } else if m.tameness > 0 && !sure {
            self.gaze_line(GazeLine::AvoidGazing, mtmp, events);
        } else if m.is_peaceful && !sure {
            return Gazed::Asks;
        } else {
            return self.gaze_hits(mtmp, events);
        }
        Gazed::Next(true)
    }

    /// She gazes at `mtmp`, and it may gaze back.
    // C: part of polyself.c dogaze
    fn gaze_hits(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> Gazed {
        self.setmangry(mtmp, true, events);
        let m = &self.arena.actors[mtmp];
        if helpless(m) || m.mon.mstun || !m.mon.mcansee || !self.mdat(mtmp).is_some_and(haseyes) {
            return Gazed::Next(false);
        }
        // No reflection check for consistency with when a monster gazes at
        // *you*--only medusa gaze gets reflected then.
        if self.gaze_type() == Some(DamageType::Confuse) {
            let line = match self.arena.actors[mtmp].mon.mconf {
                false => GazeLine::Confuses,
                true => GazeLine::MoreConfused,
            };
            self.gaze_line(line, mtmp, events);
            self.arena.actors[mtmp].mon.mconf = true;
        } else {
            self.fiery_gaze(mtmp, events);
        }
        // For consistency with passive() in uhitm.c, this only affects you if
        // the monster is still alive.
        if self.arena.actors.get(mtmp).is_none_or(|m| m.hp == 0) {
            return Gazed::Next(true);
        }
        self.gazed_back(mtmp, events)
    }

    // C: part of polyself.c dogaze
    fn fiery_gaze(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let mut dmg = self.d(2, 6) as i32;
        let (orig_dmg, lev) = (dmg, self.hero_level());
        self.gaze_line(GazeLine::Fiery, mtmp, events);
        if self.resists_elem(mtmp, Prop::FireRes) {
            self.gaze_line(GazeLine::DoesntBurn, mtmp, events);
            dmg = 0;
        }
        if lev > self.rn2(20) {
            dmg += self.destroy_items(mtmp, DamageType::Fire, orig_dmg, events);
            let minvent = self.minvent(mtmp);
            self.ignite_items(&minvent, events);
        }
        self.power_hurts(mtmp, dmg.max(0) as u32, events);
    }

    /// A floating eye's gaze, or Medusa's.
    // C: part of polyself.c dogaze
    fn gazed_back(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> Gazed {
        if self.arena.actors[mtmp].is_cancelled {
            return Gazed::Next(true);
        }
        let id = self.mdat(mtmp).and_then(|d| d.id);
        if id == Some(M::FLOATING_EYE) {
            if !self.free_action() {
                let view = self.monster_view(mtmp);
                say(events, &Messages::frozen_by_gaze(&view, false, self.locale));
                let damd = self.mdat(mtmp).and_then(|d| Some(d.attacks.first()?.d));
                let m_lev = self.arena.actors[mtmp].level;
                let turns = if self.hero_level() > 6 || self.rn2(4) != 0 {
                    self.d(m_lev + 1, damd.map_or(0, u32::from))
                } else {
                    200
                };
                self.nomul_wake(turns, true);
                self.moveloop.multi_reason = Some(MultiReason::FrozenByAMonstersGaze);
                return Gazed::Frozen;
            }
            self.gaze_line(GazeLine::Stiffen, mtmp, events);
        }
        // Technically this one shouldn't affect you at all because the Medusa
        // gaze is an active monster attack that only works on the monster's
        // turn, but for it to *not* have an effect would be too weird.
        if id == Some(M::MEDUSA) {
            self.gaze_line(GazeLine::BadIdea, mtmp, events);
            // as if gazing at a sleeping anything is fruitful...
            say(events, Messages::petrification_death(self.locale));
            let killer = Killer::by("deliberately meeting Medusa's gaze");
            events.extend(self.end_game(EndHow::Stoning, killer));
        }
        Gazed::Next(true)
    }
}
