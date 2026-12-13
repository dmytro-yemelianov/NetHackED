//! Waking (V2; C mon.c `wakeup`, `wake_msg`, `wake_nearby`, `wake_nearto`,
//! `seemimic`, wizard.c `aggravate`).
#![allow(clippy::ptr_arg)] // the seams keep C's `events` vector for their callers

use nethacked_arena::{ActorId, MApType};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::makemon::{STRAT_APPEARMSG, STRAT_CLOSE, STRAT_WAITFORU};
use crate::props::effects::dist2;
use crate::sight::is_lightblocker_mappear;
use crate::world::{say, SimulationWorld};

/// C `STRAT_WAITMASK` (monst.h:179): it waits for the hero.
pub(crate) const STRAT_WAITMASK: u32 = STRAT_CLOSE | STRAT_WAITFORU;

impl SimulationWorld {
    /// C `wakeup(mtmp, via_attack)` (mon.c:4333): `mon` wakes with its line,
    /// a disguise that is not a monster's drops, its meal ends; after an
    /// attack one that slept growls, and it is angry.
    // not modelled: `context.forcefight` that finds a hider (V3); a priest
    // in his temple and a shopkeeper who pursue the hero (M5c)
    // C: mon.c wakeup
    pub fn wakeup(&mut self, mon: ActorId, via_attack: bool, events: &mut Vec<GameEvent>) {
        let was_sleeping = self.arena.actors[mon].mon.msleeping;
        self.wake_msg(mon, via_attack, events);
        self.arena.actors[mon].mon.msleeping = false;
        let look = self.arena.actors[mon].mon.m_ap_type;
        if !matches!(look, MApType::Nothing | MApType::Monster) {
            self.seemimic(mon, events);
        }
        self.finish_meating(mon);
        if via_attack {
            if was_sleeping {
                self.growl(mon, events);
            }
            self.setmangry(mon, true, events);
        }
    }

    /// C `wake_msg(mtmp, interesting)` (mon.c:4322): "It wakes up." for a
    /// sleeper the hero sees.
    // C: mon.c wake_msg
    pub fn wake_msg(&mut self, mon: ActorId, interesting: bool, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mon];
        if m.mon.msleeping && self.canseemon(m) {
            let golem = self.mdat(mon).is_some_and(|d| d.id == Some(M::FLESH_GOLEM));
            let who = self.mon_nam(m);
            say(
                events,
                &Messages::wakes_up(&who, interesting, golem, self.locale),
            );
        }
    }

    /// C `wake_nearby(petcall)` (mon.c:4367): those within twenty times the
    /// hero's level (squared) of her wake; with `petcall` her pets come.
    // C: mon.c wake_nearby
    pub fn wake_nearby(&mut self, petcall: bool, events: &mut Vec<GameEvent>) {
        let ulevel = self.arena.actors[self.player_id].level as i32;
        self.wake_nearto_core(self.hero_coord(), ulevel * 20, petcall, events);
    }

    /// C `wake_nearto(x, y, distance)` (mon.c:4402): the monsters within
    /// `distance` (squared) of `c` wake; 0 is the whole level.
    // C: mon.c wake_nearto
    pub fn wake_nearto(&mut self, c: Coord, distance: i32, events: &mut Vec<GameEvent>) {
        self.wake_nearto_core(c, distance, false, events);
    }

    /// C `wake_nearto_core(x, y, distance, petcall)` (mon.c:4374): a sleeper
    /// wakes, and one that waits stops; the paralysed (`mfrozen`) stay. A pet
    /// called hears its master's whistle and forgets its track.
    // not modelled: `context.mon_moving`: only the hero calls her pets; buried
    // zombies that the noise disturbs (M6)
    // C: mon.c wake_nearto_core
    fn wake_nearto_core(
        &mut self,
        c: Coord,
        distance: i32,
        petcall: bool,
        events: &mut Vec<GameEvent>,
    ) {
        for mon in self.fmon() {
            let m = &self.arena.actors[mon];
            if m.hp == 0 || (distance != 0 && dist2(m.coord, c) >= i64::from(distance)) {
                continue;
            }
            self.wake_msg(mon, false, events);
            let unique = self.mdat(mon).is_some_and(|d| d.is_unique);
            let m = &mut self.arena.actors[mon];
            m.mon.msleeping = false;
            if !unique {
                m.mon.mstrategy &= !STRAT_WAITMASK;
            }
            if !petcall || m.tameness == 0 {
                continue;
            }
            if !m.mon.isminion {
                if let Some(edog) = m.mon.edog.as_mut() {
                    edog.whistletime = self.scheduler.turn as i64;
                }
            }
            self.mon_track_clear(mon);
        }
    }

    /// C `seemimic(mtmp)` (mon.c:4409): a mimic stops looking like what it
    /// mimicked; a door or a boulder it was no longer blocks the view.
    // C: mon.c seemimic
    pub fn seemimic(&mut self, mon: ActorId, _events: &mut Vec<GameEvent>) {
        let blocker = is_lightblocker_mappear(&self.arena.actors[mon]);
        let m = &mut self.arena.actors[mon];
        m.mon.mcorpsenm = None;
        (m.mon.m_ap_type, m.mon.mappearance) = (MApType::Nothing, 0);
        let at = m.coord;
        if blocker && !self.does_block(at) {
            self.unblock_point(at);
        }
    }

    /// C `aggravate()` (wizard.c:494): every monster of the level wakes and
    /// stops waiting, and a paralysed one moves again by `rn2(5)`.
    // not modelled: the Wizard's Tower, whose inside and outside do not hear
    // each other (M6)
    // C: wizard.c aggravate
    pub fn aggravate(&mut self, _events: &mut Vec<GameEvent>) {
        for mon in self.fmon() {
            if self.arena.actors[mon].hp == 0 {
                continue;
            }
            let m = &mut self.arena.actors[mon].mon;
            m.mstrategy &= !(STRAT_WAITFORU | STRAT_APPEARMSG);
            m.msleeping = false;
            if !m.mcanmove && self.rn2(5) == 0 {
                let m = &mut self.arena.actors[mon].mon;
                (m.mfrozen, m.mcanmove) = (0, true);
            }
        }
    }
}
