//! A monster cures its stoning (C muse.c `munstone`,
//! `mon_consume_unstone`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{acidic, is_bat};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{objnam, Messages};
use nethacked_types::ItemClass;

use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mdeath::{XKILL_NOCONDUCT, XKILL_NOMSG};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `munstone(mon, by_you)`: `mon`, turning to stone, eats or drinks
    /// the first thing in its pack that cures it. True when it did.
    // C: muse.c munstone
    pub fn munstone(&mut self, mon: ActorId, by_you: bool, events: &mut Vec<GameEvent>) -> bool {
        if self.resists_elem(mon, Prop::StoneRes) || self.busy_or_helpless(mon) {
            return false;
        }
        self.arena.actors[mon].mon.mstrategy &= !STRAT_WAITFORU;
        let tinok = self.mcould_eat_tin(mon);
        let cure = self
            .minvent(mon)
            .into_iter()
            .find(|o| self.cures_stoning(mon, *o, tinok));
        let Some(obj) = cure else {
            return false;
        };
        self.mon_consume_unstone(mon, obj, by_you, true, events);
        true
    }

    /// C `mon->meating || helpless(mon)`.
    pub(super) fn busy_or_helpless(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon].mon;
        m.meating != 0 || m.msleeping || !m.mcanmove
    }

    /// C `mon_consume_unstone(mon, obj, by_you, stoning)`: `mon` eats or
    /// drinks `obj` to stop turning to stone (`stoning`), or to steady
    /// itself, and uses its next move. Acid that is not tinned burns it.
    // C: muse.c mon_consume_unstone
    pub fn mon_consume_unstone(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        by_you: bool,
        stoning: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let vis = self.canseemon(&self.arena.actors[mon]);
        let otyp = self.otyp(obj);
        let tinned = otyp == Some(K::TIN);
        let food = otyp == Some(K::CORPSE) || tinned;
        let of = self.species_of(obj).filter(|_| food);
        let acid = otyp == Some(K::POT_ACID) || of.is_some_and(acidic);
        let lizard = of.is_some_and(|d| d.id == Some(M::LIZARD));
        let potion = self.arena.items[obj].class == ItemClass::Potion;
        // also sets meating
        let nutrit = if food {
            self.dog_nutrition(mon, obj)
        } else {
            0
        };
        // "is slowing down", and the loss of intrinsic speed
        if stoning {
            self.mon_adjust_speed(mon, -3, None, events);
        }
        if vis {
            let quan = std::mem::replace(&mut self.arena.items[obj].quantity, 1);
            let name = self.distant_name(obj, objnam::doname);
            self.arena.items[obj].quantity = quan;
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::mon_consumes(&view, potion, tinned, &name, self.locale),
            );
        } else if let Some(hear) = self.you_hear().filter(|_| !self.deaf()) {
            say(events, &Messages::hear_drinking(hear, potion, self.locale));
        }
        self.m_useup(mon, obj, events);
        if acid
            && !tinned
            && !self.resists_elem(mon, Prop::AcidRes)
            && self.stomach_acid(mon, vis, by_you, events)
        {
            return;
        }
        self.unstone_after(mon, (vis, stoning, lizard), nutrit, events);
    }

    /// `mon_consume_unstone`'s acid, `rnd(15)` points; true when it died.
    // C: muse.c mon_consume_unstone
    fn stomach_acid(
        &mut self,
        mon: ActorId,
        vis: bool,
        by_you: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let dmg = self.rnd(15);
        let m = &mut self.arena.actors[mon];
        m.hp = m.hp.saturating_sub(dmg);
        let view = self.monster_view(mon);
        if vis {
            say(events, &Messages::stomach_acid(&view, self.locale));
        }
        if !self.deadmonster(mon) {
            return false;
        }
        say(events, &Messages::mon_dies_of_it(&view, self.locale));
        if by_you {
            // credit and blame for the hero, but not her pacifism
            self.xkilled(mon, XKILL_NOMSG | XKILL_NOCONDUCT, events);
        } else {
            self.mondead(mon, events);
        }
        true
    }

    /// The end of `mon_consume_unstone`: limber, steadier, a pet fed by
    /// `nutrit`, and its next move used up. `how` is C's `vis`, `stoning`
    /// and `lizard`.
    // C: muse.c mon_consume_unstone
    fn unstone_after(
        &mut self,
        mon: ActorId,
        how: (bool, bool, bool),
        nutrit: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let (vis, stoning, lizard) = how;
        let view = self.monster_view(mon);
        if stoning && vis {
            say(
                events,
                &Messages::mon_limber(&view, self.hallucination(), self.locale),
            );
        }
        let quiet = self
            .mdat(mon)
            .is_some_and(|d| is_bat(d) || d.id == Some(M::STALKER));
        let m = &mut self.arena.actors[mon].mon;
        if lizard && (m.mconf || m.mstun) {
            (m.mconf, m.mstun) = (false, false);
            if vis && !quiet {
                say(events, &Messages::mon_steadier(&view, self.locale));
            }
        }
        let moves = self.scheduler.turn as i64;
        let a = &mut self.arena.actors[mon];
        if a.is_tame && !a.mon.isminion && nutrit > 0 {
            if let Some(edog) = a.mon.edog.as_mut() {
                edog.hungrytime = edog.hungrytime.max(moves) + i64::from(nutrit);
            }
            a.mon.mconf = false;
        }
        // its next move is used up
        a.movement = a.movement.saturating_sub(NORMAL_SPEED);
        a.mon.mlstmv = moves;
    }
}
