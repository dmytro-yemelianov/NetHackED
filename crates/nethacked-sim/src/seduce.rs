//! A foocubus's seduction (C mhitu.c `doseduce`, `mayberem`): her rings
//! (`ring`), the hero's armor (`armor`) and the night and its fee (`act`).
//! Her questions stop the monsters' turn (`question::monster`); the answer
//! goes on from the stage it asked at ([`SimulationWorld::seduce_answered`]).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::monnam::{mon_nam, monnam_cap, Sex};
use nethacked_i18n::{Messages, MonGender};

use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::question::{MonsterStage, Seduction, Undress};
use crate::world::{say, SimulationWorld};

mod act;
mod armor;
mod ring;

/// What one ring of the loop leaves the loop to do.
pub(crate) enum Step {
    /// `continue`: the next ring.
    Next,
    /// `break`: no more rings.
    Break,
    /// Her question waits for the hero.
    Asked,
    /// `doseduce` returns this.
    Return(i32),
}

impl SimulationWorld {
    /// C `doseduce(mon)`: a foocubus seduces the hero. 0 when she is too
    /// tired or the hero does not respond, else 1 (also while her question
    /// waits: C's answer cannot make it 0).
    // C: mhitu.c doseduce
    pub fn doseduce(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        // not modelled: currency()'s hallucinated names, ROLL_FROM(currencies) (invent.c:1546) (M5c, F193)
        let m = &self.arena.actors[mon];
        let female = m.sex == Some(nethacked_arena::ActorSex::Female);
        let fem = self
            .mdat(mon)
            .is_some_and(|d| d.id == Some(M::AMOROUS_DEMON))
            && female;
        let (mcan, tired) = (m.is_cancelled, m.mspec_used != 0);
        if mcan || tired {
            let he = sex_of(self.mon_gender(mon)).he(self.locale);
            let who = monnam_cap(&self.monster_view(mon), self.locale);
            say(
                events,
                &Messages::acts_headache(&who, he, mcan, self.locale),
            );
            return 0;
        }
        if self.unresponsive() {
            let who = monnam_cap(&self.monster_view(mon), self.locale);
            say(events, &Messages::dismayed_at_you(&who, self.locale));
            return 0;
        }
        let seewho = self.canseemon(&self.arena.actors[mon]);
        let seen = seewho.then(|| mon_nam(&self.monster_view(mon), self.locale));
        say(
            events,
            &Messages::caresses_you(seen.as_deref(), self.locale),
        );
        // cache the seducer's name
        let who = match seewho {
            true => monnam_cap(&self.monster_view(mon), self.locale),
            false => Messages::seducer_pronoun(fem, self.locale).to_string(),
        };
        // if in the process of putting armor on or taking armor off,
        // interrupt that activity now
        self.stop_donning(None, events);
        // don't try to take off gloves if cursed weapon blocks them
        let tried_gloves = self.welded(self.uwep());
        let mut s = Seduction {
            fem,
            tried_gloves,
            who,
            seewho,
        };
        let rings = self.invent();
        self.seduce_from_rings(mon, &mut s, rings, events)
    }

    /// The loop over the rings from `rings` on, then the armor.
    fn seduce_from_rings(
        &mut self,
        mon: ActorId,
        s: &mut Seduction,
        rings: Vec<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        for ring in rings {
            match self.ring_step(mon, s, ring, events) {
                Step::Next => {}
                Step::Break => break,
                Step::Asked => return 1,
                Step::Return(r) => return r,
            }
        }
        self.seduce_undress(mon, s, 0, events)
    }

    /// The hero's answer (`yes`) to her question at `stage`, and the rest of
    /// `doseduce`: its result.
    // C: mhitu.c doseduce
    pub(crate) fn seduce_answered(
        &mut self,
        mon: ActorId,
        stage: MonsterStage,
        yes: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        match stage {
            MonsterStage::SeduceRing {
                ring,
                gloves,
                mut seduction,
            } => {
                // C's nring, taken before the ring is handled
                let inv = self.invent();
                let at = inv
                    .iter()
                    .position(|i| *i == ring)
                    .map_or(inv.len(), |i| i + 1);
                let rest = inv[at..].to_vec();
                let s = &mut seduction;
                let step = match gloves {
                    true => self.ring_gloves_answered(mon, s, ring, yes, events),
                    false => self.ring_answered(mon, s, ring, yes, events),
                };
                match step {
                    Step::Next => self.seduce_from_rings(mon, s, rest, events),
                    Step::Break => self.seduce_undress(mon, s, 0, events),
                    Step::Asked => 1,
                    Step::Return(r) => r,
                }
            }
            MonsterStage::SeduceArmor {
                slot,
                mut seduction,
            } => {
                if yes {
                    if let Some(obj) = self.undress_piece(slot) {
                        self.remove_worn_item(obj, events);
                    }
                }
                let next = Undress::ALL
                    .iter()
                    .position(|u| *u == slot)
                    .map_or(0, |i| i + 1);
                self.seduce_undress(mon, &mut seduction, next, events)
            }
            MonsterStage::Bribe { .. } => 0,
        }
    }

    /// C `m_next2u(mon)`: she is next to the hero.
    // C: you.h m_next2u
    pub(crate) fn m_next2u(&self, mon: ActorId) -> bool {
        dist2(self.arena.actors[mon].coord, self.hero_coord()) <= 2
    }
}

/// The pronouns of `mhe`'s gender.
pub(crate) fn sex_of(g: MonGender) -> Sex {
    match g {
        MonGender::Male => Sex::Male,
        MonGender::Female => Sex::Female,
        MonGender::Neuter => Sex::Neuter,
        MonGender::Group => Sex::Group,
    }
}
