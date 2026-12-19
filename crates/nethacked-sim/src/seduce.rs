//! A foocubus's seduction (C mhitu.c `doseduce`). X1 wrote the seams; C2 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;

impl SimulationWorld {
    /// C `doseduce(mon)` (mhitu.c). Stub (C2): today's `seduce_hero`.
    // C: mhitu.c doseduce
    pub fn doseduce(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.entered_stub("doseduce");
        self.todays_doseduce(mon, events);
    }
}

impl SimulationWorld {
    /// Today's seduction: `seduce_hero` of the monster's record.
    fn todays_doseduce(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if let Some(rec) = self.arena.actors.get(mon).cloned() {
            self.seduce_hero(&rec, mon, events);
        }
    }
}
