//! A monster moves to another place (V1; C teleport.c `rloc`, `mnexto`, `tele_restrict`).
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `rloc(mon, rlocflags)` (teleport.c): `mon` goes to a random place.
    /// True when it moved. Stub (V1): today's `teleport_theft_attacker`.
    // C: teleport.c rloc
    pub fn rloc(&mut self, mon: ActorId, _flags: u32, events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("rloc");
        self.teleport_theft_attacker(mon, events);
        true
    }

    /// C `mnexto(mon, rlocflags)` (teleport.c): `mon` goes next to the hero.
    /// Stub (V1): today's `teleport_theft_attacker`.
    // C: teleport.c mnexto
    pub fn mnexto(&mut self, mon: ActorId, _flags: u32, events: &mut Vec<GameEvent>) {
        self.entered_stub("mnexto");
        self.teleport_theft_attacker(mon, events);
    }

    /// C `tele_restrict(mon)` (teleport.c): whether the level keeps `mon` from
    /// teleporting, and the line for it. Stub (V1): today's, moved from
    /// `throw/unicorn.rs`.
    // C: teleport.c tele_restrict
    pub fn tele_restrict(&self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("tele_restrict");
        // not modelled: noteleport_level's demon court and stronghold (M6)
        if self.level.no_teleport && self.canseemon(&self.arena.actors[mon]) {
            let who = self.mon_nam(&self.arena.actors[mon]);
            crate::world::say(
                events,
                &nethacked_i18n::Messages::cannot_teleport_here(&who, self.locale),
            );
        }
        self.level.no_teleport
    }

    /// C `deal_with_overcrowding(mon)` (mon.c): `mon` has no room, so it goes
    /// to wait to come back. Stub (V1): nothing.
    // C: mon.c deal_with_overcrowding
    pub fn deal_with_overcrowding(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("deal_with_overcrowding");
    }

    /// C `rloc_to(mon, x, y)` (teleport.c): `mon` goes to `c`. Stub (V1):
    /// nothing.
    // C: teleport.c rloc_to
    pub fn rloc_to(&mut self, _mon: ActorId, _c: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("rloc_to");
    }
}
