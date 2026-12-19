//! Summoning minions and demon talk (C minion.c, mhitu.c). X1 wrote the seams; C2 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;

impl SimulationWorld {
    /// C `msummon(mon)` (minion.c). Stub (C2): 0.
    // C: minion.c msummon
    pub fn msummon(&mut self, _mon: Option<ActorId>, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("msummon");
        0
    }

    /// C `summonmu(mon, youseeit)` (mhitu.c). Stub (C2): nothing.
    // C: mhitu.c summonmu
    pub fn summonmu(&mut self, _mon: ActorId, _youseeit: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("summonmu");
    }

    /// C `demon_talk(mon)` (minion.c). Stub (C2): 0.
    // C: minion.c demon_talk
    pub fn demon_talk(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> i64 {
        self.entered_stub("demon_talk");
        0
    }

    /// C `monster_census(spotted)` (minion.c:40): the monsters on the
    /// level, or those the hero sees or senses.
    // C: minion.c monster_census
    pub fn monster_census(&mut self, spotted: bool) -> i32 {
        let mut count = 0;
        for mtmp in self.fmon() {
            if self.deadmonster(mtmp) {
                continue;
            }
            let m = &self.arena.actors[mtmp];
            if m.mon.isgd && m.coord.x == 0 {
                continue;
            }
            if spotted && !self.canspotmon(m) {
                continue;
            }
            count += 1;
        }
        count
    }
}
