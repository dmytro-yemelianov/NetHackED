//! The town's watch (card H0): C mon.c `angry_guards`, `pacify_guard` and
//! `pacify_guards`.

use nethacked_arena::ActorId;
use nethacked_data::mondata::is_watch;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `angry_guards(silent)`: every peaceful watchman wakes and turns
    /// hostile; unless `silent`, the hero learns of it by sight or by the
    /// whistle. True when there was one.
    // C: mon.c angry_guards
    pub fn angry_guards(&mut self, silent: bool, events: &mut Vec<GameEvent>) -> bool {
        let (mut ct, mut nct, mut sct, mut slct) = (0, 0, 0, 0);
        for mtmp in self.fmon() {
            if self.deadmonster(mtmp) {
                continue;
            }
            let watch = self.mdat(mtmp).is_some_and(is_watch);
            if !(watch && self.arena.actors[mtmp].is_peaceful) {
                continue;
            }
            ct += 1;
            let m = &self.arena.actors[mtmp];
            if self.canspotmon(m) && m.mon.mcanmove {
                if self.m_next2u(mtmp) {
                    nct += 1;
                } else {
                    sct += 1;
                }
            }
            let m = &mut self.arena.actors[mtmp];
            if m.mon.msleeping || m.mon.mfrozen != 0 {
                slct += 1;
                (m.mon.msleeping, m.mon.mfrozen) = (false, 0);
            }
            m.is_peaceful = false;
        }
        if ct == 0 {
            return false;
        }
        if !silent {
            self.angry_guards_say(ct, nct, sct, slct, events);
        }
        true
    }

    /// The lines of `angry_guards`: the sleepers wake, those near get angry,
    /// those afar approach; none seen, the whistle is heard.
    // C: mon.c angry_guards
    fn angry_guards_say(
        &mut self,
        ct: u32,
        nct: u32,
        sct: u32,
        slct: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        if slct > 0 {
            // sleeping guard(s)
            say(events, &Messages::guards_wake_up(slct, loc));
        }
        if nct > 0 {
            // seen/sensed adjacent guard(s)
            say(events, &Messages::guards_get_angry(nct, loc));
        } else if sct > 0 {
            // seen/sensed non-adjacent guard(s)
            say(events, &Messages::angry_guards_approach(sct, loc));
        } else {
            // not modelled: Soundeffect(se_shrill_whistle, 100), the sound (interface)
            if let Some(opening) = self.you_hear() {
                say(events, &Messages::guards_whistle(opening, ct, loc));
            }
        }
    }

    /// C `pacify_guard(mtmp)`: a watchman is peaceful.
    // C: mon.c pacify_guard
    pub fn pacify_guard(&mut self, mtmp: ActorId) {
        if self.mdat(mtmp).is_some_and(is_watch) {
            self.arena.actors[mtmp].is_peaceful = true;
        }
    }

    /// C `pacify_guards()`: every watchman of the level is peaceful.
    // C: mon.c pacify_guards
    pub fn pacify_guards(&mut self) {
        for mtmp in self.fmon() {
            if !self.deadmonster(mtmp) {
                self.pacify_guard(mtmp);
            }
        }
    }
}
