//! Making a monster (C makemon.c). Lane `create` (C1, C2, C3) fills this module;
//! X1 moved the monsters of the first level into `first_level` and wrote the seams.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

mod belongings;
mod choice;
pub(crate) mod first_level;
mod mimic;
mod weapons;

impl SimulationWorld {
    /// C `makemon(ptr, x, y, mmflags)` (makemon.c:1147): a new monster of
    /// `species` (at random when `None`) at `at` (next to the hero when
    /// `None`). `None` when no place is good or the species is genocided.
    /// Stub (C1): today's creation, which draws and counts as before.
    // C: makemon.c makemon
    pub fn makemon(
        &mut self,
        species: Option<Mndx>,
        at: Option<Coord>,
        _flags: MmFlags,
        _events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        self.entered_stub("makemon");
        let species = match species {
            Some(species) => species,
            None => self.rndmonst()?,
        };
        let rules = Arc::clone(&self.ruleset);
        let mdat = rules.monsters.get(species)?;
        if self.actor_is_genocided(&mdat.name) {
            return None;
        }
        let at = match at {
            Some(at) => at,
            None => {
                let here = self.hero_coord();
                (self.enexto_core(here, mdat, true))
                    .or_else(|| self.enexto_core(here, mdat, false))?
            }
        };
        Some(self.make_monster_at(mdat, at))
    }
}
