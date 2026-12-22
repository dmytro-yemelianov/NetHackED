//! Where a monster thinks the hero is (W2; C monmove.c `set_apparxy`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{passes_walls, perceives};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_types::Coord;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `set_apparxy(mon)`: `mux`, `muy` of `mon`, where it takes the hero
    /// to be. A pet, one that holds her and one that has her square already know
    /// draw; one that cannot see her, or sees her displaced image, finds it by
    /// chance, else picks a square near her that she could see.
    // C: monmove.c set_apparxy
    pub fn set_apparxy(&mut self, mon: ActorId) {
        let here = self.hero_coord();
        let m = &self.arena.actors[mon];
        let holds = self.plight.ustuck == Some(mon);
        let knows = m.tameness > 0 || holds || self.mux(mon) == here;
        let at = if knows {
            here
        } else {
            self.looks_for_hero(mon, here)
        };
        let m = &mut self.arena.actors[mon].mon;
        (m.mux, m.muy) = (at.x as i16, at.y as i16);
    }

    /// The part of `set_apparxy` for a monster that does not know where the
    /// hero is.
    // C: monmove.c set_apparxy
    fn looks_for_hero(&mut self, mon: ActorId, here: Coord) -> Coord {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return here;
        };
        let notseen = !self.arena.actors[mon].mon.mcansee || (self.invis() && !perceives(mdat));
        let notthere = self.displaced() && mdat.id != Some(M::DISPLACER_BEAST);
        let displ: i32 = if self.plight.uinwater {
            1
        } else if notseen {
            // xorns smell quantities of valuable metal
            i32::from(mdat.id != Some(M::XORN) || self.player_gold == 0)
        } else if notthere {
            if self.couldsee(self.mux(mon)) {
                2
            } else {
                1
            }
        } else {
            0
        };
        if displ == 0 {
            return here;
        }
        let gotu = match (notseen, notthere) {
            (true, _) => self.rn2(3) == 0,
            (false, true) => self.rn2(4) == 0,
            (false, false) => false,
        };
        if gotu {
            return here;
        }
        // at most 200 tries
        for _ in 0..200 {
            let mx = here.x as i32 - displ + self.rn2(2 * displ as u32 + 1) as i32;
            let my = here.y as i32 - displ + self.rn2(2 * displ as u32 + 1) as i32;
            let Some(c) = isok(mx, my) else {
                continue;
            };
            let own = displ != 2 && c == self.arena.actors[mon].coord;
            if !own
                && (c == here || passes_walls(mdat) || self.could_stand(mon, c))
                && self.couldsee(c)
            {
                return c;
            }
        }
        here
    }

    /// Whether `mon` takes `c` for a place where the hero may stand: it is
    /// accessible, or a door the monster itself flows under.
    // C: monmove.c set_apparxy
    fn could_stand(&self, mon: ActorId, c: Coord) -> bool {
        let tile = self.level.get_tile(c);
        crate::props::accessible_at(tile)
            || (crate::throw::closed_door(tile) && (self.can_ooze(mon) || self.can_fog(mon)))
    }
}

/// C `isok(x, y)`: a square of the map; column 0 is none.
// C: cmd.c isok
pub(crate) fn isok(x: i32, y: i32) -> Option<Coord> {
    (x >= 1 && y >= 0)
        .then(|| Coord::new(x as usize, y as usize))
        .flatten()
}
