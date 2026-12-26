//! A displacer beast that swaps places with the hero who walks into it (C
//! hack.c `domove_attackmon_at`, and its part of `domove_core`).

use nethacked_arena::ActorId;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::flags::nodiag;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Whether `mon` at `to` decides to switch places with the hero at `from`
    /// instead of being attacked. A displacer beast draws for it first.
    // C: hack.c domove_attackmon_at
    pub(crate) fn displaces_hero(&mut self, mon: ActorId, from: Coord, to: Coord) -> bool {
        if self.mdat(mon).and_then(|d| d.id) != Some(M::DISPLACER_BEAST) || self.rn2(2) != 0 {
            return false;
        }
        let m = &self.arena.actors[mon].mon;
        let knows = (i32::from(m.mux), i32::from(m.muy)) == (from.x as i32, from.y as i32);
        let busy = m.meating != 0 || m.mtrapped || self.mon_helpless(mon);
        let held =
            self.plight.utrap != 0 || self.plight.ustuck.is_some() || self.usteed().is_some();
        knows
            && !busy
            && !held
            && !self.too_tight_to_swap(mon, from, to)
            && self.goodpos_mon(from, mon, MmFlags::GP_ALLOW_U)
    }

    /// The diagonal that she or `mon` cannot take.
    // C: part of hack.c domove_attackmon_at
    fn too_tight_to_swap(&self, mon: ActorId, from: Coord, to: Coord) -> bool {
        if from.x == to.x || from.y == to.y {
            return false;
        }
        let sides = [
            Coord::new_unchecked(to.x, from.y),
            Coord::new_unchecked(from.x, to.y),
        ];
        let tight = |d| sides.iter().all(|&c| self.bad_rock(d, c));
        self.youmonst_data().is_some_and(|d| nodiag(d) || tight(d))
            || self.mdat(mon).is_some_and(tight)
    }

    /// The hero goes from `from` to `to`, and `mon` that was there to `from`.
    /// It chose to: she gets neither credit nor blame for what the liquid or
    /// the trap there does to it.
    // C: hack.c domove_core (displaceu)
    pub(crate) fn swapped_by_monster(
        &mut self,
        mon: ActorId,
        (from, to): (Coord, Coord),
        move_cost: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let marked = matches!(self.glyph_at(to), Shown::Warning | Shown::Invisible);
        let Some(dragged) = self.drag_and_regions(to, move_cost, events) else {
            return;
        };
        let noticed = marked || self.canspotmon(&self.arena.actors[mon]);
        self.u_on_newpos(to);
        self.place_monster(mon, from);
        let m = &mut self.arena.actors[mon].mon; // it still knows where she is
        (m.mux, m.muy) = (to.x as i16, to.y as i16);
        let view = noticed.then(|| self.monster_view(mon));
        let line = Messages::swaps_places_with_you(view.as_ref(), self.locale);
        say(events, &line);
        if !self.canspotmon(&self.arena.actors[mon]) {
            self.map_invisible(from);
        }
        if !self.minliquid(mon, true, events) {
            self.mintrap(mon, NO_TRAP_FLAGS, events);
        }
        events.extend(self.step_hero_onto(from, to, move_cost, dragged));
    }
}
