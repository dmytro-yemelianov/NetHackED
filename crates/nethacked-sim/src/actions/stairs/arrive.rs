//! The hero comes to a level where a monster may stand (C do.c `u_collide_m`).

use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mtravel::RLOC_NOMSG;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The hero arrives at `at`, with her steed (C `u_on_newpos` of
    /// `goto_level`, do.c:1750). On a new level her old square is that one
    /// too (dungeon.c:1589).
    // C: dungeon.c u_on_newpos
    pub(crate) fn u_on_arrival(&mut self, at: Coord) {
        self.arena.actors[self.player_id].coord = at;
        self.plight.set_u0(at);
        self.place_steed_with_hero();
    }

    /// A monster on the hero's square and the hero do not share it
    /// (C `goto_level`, do.c:1826-1828).
    pub(crate) fn collide_on_arrival(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(mon) = self.mon_at(self.hero_coord()) {
            self.u_collide_m(mon, events);
        }
    }

    /// C `u_collide_m(mtmp)`: one time in two the hero goes next to `mon`,
    /// else `mon` goes near the hero; one still in her way goes elsewhere,
    /// or waits in limbo to come back.
    // C: do.c u_collide_m
    fn u_collide_m(&mut self, mon: nethacked_arena::ActorId, events: &mut Vec<GameEvent>) {
        let at = self.hero_coord();
        let aside = if self.rn2(2) == 0 {
            let hero = self.youmonst_data().cloned();
            hero.and_then(|data| self.enexto(at, &data))
                .filter(|c| c.chebyshev_distance(at) <= 1)
        } else {
            None
        };
        if let Some(c) = aside {
            self.u_on_arrival(c);
            self.earth_sense(events);
        } else {
            self.mnexto(mon, RLOC_NOMSG, events);
        }
        let here = self.hero_coord();
        if let Some(mon) = self.mon_at(here) {
            if !self.rloc(mon, RLOC_NOMSG, events) || self.mon_at(here).is_some() {
                let mon = self.mon_at(here).unwrap_or(mon);
                self.m_into_limbo(mon, events);
            }
        }
    }
}
