//! The hero comes to a level where a monster may stand (C do.c `u_collide_m`).

use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The hero arrives at `at`, with the steed. A monster there and the hero
    /// do not share the square (C `goto_level`, do.c:1826-1828).
    pub(crate) fn arrive_at(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        self.arena.actors[self.player_id].coord = at;
        self.place_steed_with_hero();
        if self.mon_at(at).is_some() {
            self.u_collide_m(at, events);
        }
    }

    /// C `u_collide_m(mtmp)`: one time in two the hero goes next to the
    /// monster at `at`, else the monster goes near the hero.
    // not modelled: `m_into_limbo`, when the level has no room for it (M6)
    // C: do.c u_collide_m
    fn u_collide_m(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let aside = if self.rn2(2) == 0 {
            let hero = self.youmonst_data().cloned();
            hero.and_then(|data| self.enexto(at, &data))
                .filter(|c| c.chebyshev_distance(at) <= 1)
        } else {
            None
        };
        if let Some(c) = aside {
            self.arena.actors[self.player_id].coord = c;
            self.place_steed_with_hero();
        } else if let Some(mon) = self.mon_at(at) {
            self.mnexto(mon, 0, events);
        }
        let here = self.arena.actors[self.player_id].coord;
        if let Some(mon) = self.mon_at(here) {
            self.rloc(mon, 0, events);
        }
    }
}
