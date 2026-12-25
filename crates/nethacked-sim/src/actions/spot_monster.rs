//! A monster on the square the hero stepped to: one hiding on the ceiling
//! that she walked under (C `domove_attackmon_at` does not attack it) drops
//! on her or surprises her (C `spoteffects`, hack.c:3417).

use nethacked_arena::ActorId;
use nethacked_data::mondata;
use nethacked_i18n::monnam::{a_monnam, a_monnam_cap, x_monnam, Article};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::mtravel::RLOC_NOMSG;
use crate::mturn::swap::tame;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Whether the hero steps under the monster at her goal rather than
    /// attack it or swap with it: it hides and she does not sense it, it is
    /// not one hiding under something or in water (she attacks that, for the
    /// "Wait!"), and not a pet she would swap with.
    // C: hack.c domove_attackmon_at, domove_core
    pub(crate) fn walks_under(&self, mon: ActorId, safe: bool) -> bool {
        let (m, Some(mdat)) = (&self.arena.actors[mon], self.mdat(mon)) else {
            return false;
        };
        let under = mondata::hides_under(mdat) || mdat.glyph == ';';
        let known = !m.mon.mundetected || self.sensemon(m) || (under && !safe);
        !known && (!safe || mondata::is_hider(mdat))
    }

    /// Whether her weapon will not spare the peaceful `mon` that she knows is
    /// there: intelligent chaotic weapons (Stormbringer) want blood.
    // C: uhitm.c do_attack
    pub(crate) fn blade_wants(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        self.is_art(self.uwep(), "ART_STORMBRINGER") && (!m.mon.mundetected || self.sensemon(m))
    }

    /// The end of C `spoteffects`: a monster on the hero's square stops
    /// hiding and sleeping; a piercer drops on her, another surprises her (a
    /// peaceful one she surprises turns hostile); then it is moved aside.
    // C: hack.c spoteffects
    pub(crate) fn monster_at_hero_spot(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let Some(mon) = self.m_at(here).filter(|_| !self.plight.uswallow) else {
            return;
        };
        let m = &mut self.arena.actors[mon].mon;
        (m.mundetected, m.msleeping) = (false, false);
        let (view, ceiling, loc) = (self.monster_view(mon), self.ceiling(here), self.locale);
        let who = a_monnam_cap(&view, loc);
        let m = &self.arena.actors[mon];
        if self.mdat(mon).is_some_and(|d| d.glyph == 'p') {
            say(events, &Messages::drops_from_ceiling(&who, ceiling, loc));
            if !tame(m) {
                self.piercer_falls_on_hero(mon, events);
            }
        } else if tame(m) {
            say(events, &Messages::jumps_near_you(&who, ceiling, loc));
        } else if m.is_peaceful {
            let something = self.blind() && !self.sensemon(m);
            let whom = match something {
                true => Messages::something(loc).to_string(),
                false => a_monnam(&view, loc),
            };
            say(events, &Messages::you_surprise(&whom, loc));
            self.arena.actors[mon].is_peaceful = false;
        } else {
            say(events, &Messages::attacks_by_surprise(&who, loc));
        }
        self.mnexto(mon, RLOC_NOMSG, events);
    }

    /// A piercer falls on the hero: a hard helmet turns it, else it misses
    /// when `u.uac + 3 <= rnd(20)`, else `d(4,6)`, halved by half physical
    /// damage.
    // C: hack.c spoteffects
    fn piercer_falls_on_hero(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if let Some(helm) = self.worn.uarmh.filter(|&h| self.hard_helmet(h)) {
            say(
                events,
                &Messages::blow_glances_off(self.helm_simple_name(helm), loc),
            );
            return;
        }
        let view = self.monster_view(mon);
        let falling = x_monnam(
            &view,
            Article::A,
            Some(Messages::falling(loc)),
            0,
            true,
            loc,
        );
        let uac = self.arena.actors[self.player_id].ac;
        if uac + 3 <= self.rnd(20) as i32 {
            say(events, &Messages::almost_hit_by_falling(&falling, loc));
            return;
        }
        say(events, &Messages::hit_by_falling(&falling, loc));
        let mut dmg = self.d(4, 6) as i32;
        if self.half_physical_damage() {
            dmg = (dmg + 1) / 2;
        }
        self.mdamageu(mon, dmg, events);
    }
}
