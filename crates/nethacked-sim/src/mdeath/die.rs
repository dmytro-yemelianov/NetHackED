//! Death (D1; C mon.c `mondead`, `mondied`, `xkilled`, `mongone`, `healmon`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mondead(mon)` (mon.c): `mon` dies; it stays in `fmon` until it is
    /// freed. Stub (D1): today's death, `hp` 0 and `is_dead`.
    // C: mon.c mondead
    pub fn mondead(&mut self, mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mondead");
        if let Some(m) = self.arena.actors.get_mut(mon) {
            (m.hp, m.is_dead) = (0, true);
        }
    }

    /// C `mondied(mon)` (mon.c): `mondead`, and the corpse. Stub (D1): as
    /// `mondead`.
    // C: mon.c mondied
    pub fn mondied(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.entered_stub("mondied");
        self.mondead(mon, events);
    }

    /// C `xkilled(mon, xkill_flags)` (mon.c): the hero killed `mon`, with
    /// experience, luck and the corpse. Stub (D1): as `mondead`.
    // C: mon.c xkilled
    pub fn xkilled(&mut self, mon: ActorId, _flags: u32, events: &mut Vec<GameEvent>) {
        self.entered_stub("xkilled");
        self.mondead(mon, events);
    }

    /// C `mongone(mon)` (mon.c): `mon` vanishes without a corpse. Stub (D1):
    /// today's removal, its pack left on the floor.
    // C: mon.c mongone
    pub fn mongone(&mut self, mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mongone");
        self.remove_actor_dropping_items(mon);
    }

    /// C `healmon(mon, amt, overheal)` (mon.c): `mon` heals `amt`, and its
    /// maximum grows by up to `overheal`. Returns the points gained. Stub
    /// (D1): adds up to the maximum.
    // C: mon.c healmon
    pub fn healmon(&mut self, mon: ActorId, amt: i32, _overheal: i32) -> i32 {
        self.entered_stub("healmon");
        let Some(m) = self.arena.actors.get_mut(mon) else {
            return 0;
        };
        let before = m.hp;
        m.hp = m.hp.saturating_add_signed(amt).min(m.max_hp);
        (m.hp as i32) - (before as i32)
    }
}
