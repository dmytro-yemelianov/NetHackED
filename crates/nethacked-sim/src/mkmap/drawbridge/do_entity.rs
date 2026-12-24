//! What a moving bridge does to one who stands there (dbridge.c `do_entity`):
//! missed, crushed, or off to the other of its two squares.

use nethacked_i18n::{BridgeFate, BridgeSound, Messages};
use nethacked_types::{Coord, Direction, Tile};

use super::entity::{Entity, Occupants};
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::mdeath::{XKILL_GIVEMSG, XKILL_NOCORPSE, XKILL_NOMSG};
use crate::world::{say, SimulationWorld};

/// What the first half of `do_entity` leaves to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    /// Nothing: it was missed, or it died.
    Done,
    /// It goes to the other square (C `relocates`), or takes what comes here.
    Goes(bool),
}

/// C's flags of a kill that leaves no corpse, with its line when it is seen.
pub(super) fn no_corpse(e_inview: bool) -> u32 {
    XKILL_NOCORPSE
        | match e_inview {
            true => XKILL_GIVEMSG,
            false => XKILL_NOMSG,
        }
}

impl SimulationWorld {
    /// C `do_entity(etmp)`: the bridge at the entity `i` of `occ` has moved.
    // C: dbridge.c do_entity
    pub(super) fn do_entity(&mut self, occ: &mut Occupants, i: usize, events: &mut Vec<GameEvent>) {
        // C does not come back from the hero's death
        let Some(e) = occ.get(i).cloned().filter(|_| self.ending.game.is_none()) else {
            return;
        };
        let mut e_inview = self.e_canseemon(&e);
        let old = e.at;
        let Next::Goes(mut relocates) = self.falls_on(occ, i, &e, e_inview, events) else {
            return;
        };
        let new = self.other_square(old);
        if relocates {
            if let Some(o) = occ.e_at(new) {
                let other = occ.get(o).cloned();
                if other.is_some_and(|o| self.e_survives_at(&o, new) && self.automiss(&o)) {
                    relocates = false; // "other" won't budge
                } else if !self.makes_way(occ, (i, old), (o, new), events) {
                    return;
                }
            }
        }
        // if e_at() entity = worm tail
        if relocates && occ.e_at(new).is_none() {
            self.goes_to(&e, new);
            occ.moved(i, new);
            e_inview = self.e_canseemon(&e);
        }
        self.arrives(occ, i, e_inview, events);
    }

    /// The bridge or the portcullis falls on `e`: whether it is missed, and
    /// whether it jumps when it is not.
    // C: part of dbridge.c do_entity (569-637)
    fn falls_on(
        &mut self,
        occ: &mut Occupants,
        i: usize,
        e: &Entity,
        e_inview: bool,
        events: &mut Vec<GameEvent>,
    ) -> Next {
        let at_portcullis = self.is_db_wall(e.at);
        let bridge = match self.level.get_tile(e.at) {
            Tile::Drawbridge { open, .. } => Some(*open),
            _ => None,
        };
        if self.automiss(e) && self.e_survives_at(e, e.at) {
            if e_inview && (at_portcullis || bridge.is_some()) {
                let view = self.e_view(e);
                let line =
                    Messages::bridge_passes_through(at_portcullis, view.as_ref(), self.locale);
                say(events, &line);
            }
            if self.is_u(e) {
                self.spoteffects_here(false, events);
            }
            return Next::Done;
        }
        if self.e_missed(e, false) {
            if at_portcullis {
                let view = self.e_view(e);
                say(
                    events,
                    &Messages::portcullis_misses(view.as_ref(), self.locale),
                );
            }
            if self.e_survives_at(e, e.at) {
                return Next::Done;
            }
            if !at_portcullis {
                return Next::Goes(true); // just ride drawbridge in
            }
        } else if bridge == Some(true) {
            self.say_fate(e, BridgeFate::CrushedUnderneath, events); // no jump
            let killer = Killer::bare("crushed to death underneath a drawbridge");
            let end = (EndHow::Crushing, killer);
            self.e_died(occ, i, no_corpse(e_inview), end, events);
            return Next::Done;
        }
        self.must_jump(occ, i, e, (at_portcullis, e_inview), events)
    }

    /// It has to jump: out of the way of the portcullis, or off the bridge
    /// that rises.
    // C: part of dbridge.c do_entity (607-637)
    fn must_jump(
        &mut self,
        occ: &mut Occupants,
        i: usize,
        e: &Entity,
        (at_portcullis, e_inview): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) -> Next {
        let jumps = self.e_jumps(e);
        if !at_portcullis {
            return Next::Goes(!jumps); // tries to jump off bridge to original square
        }
        if jumps {
            return Next::Goes(true);
        }
        if e_inview {
            self.say_fate(e, BridgeFate::CrushedByPortcullis, events);
        } else {
            self.hears_crushing(events);
        }
        let end = (EndHow::Crushing, Killer::an("falling drawbridge"));
        self.e_died(occ, i, no_corpse(e_inview), end, events);
        Next::Done
    }

    /// "You hear a crushing sound." (C `!Deaf`).
    pub(super) fn hears_crushing(&self, events: &mut Vec<GameEvent>) {
        if let Some(you) = self.you_hear().filter(|_| !self.deaf()) {
            let line = Messages::bridge_sound(you, BridgeSound::Crushing, self.locale);
            say(events, &line);
        }
    }

    /// The bridge of the portcullis at `at`, or the portcullis of the bridge.
    // C: part of dbridge.c do_entity (647-651)
    fn other_square(&self, at: Coord) -> Coord {
        match self.find_drawbridge(at) {
            Some(bridge) if bridge != at => bridge,
            Some(bridge) => self.wall_for_db(bridge),
            // the bridge is gone, and with it its direction: 0 in C, which is DB_NORTH
            None => at.step(Direction::North).unwrap_or(at),
        }
    }

    /// The other entity `o` stands where `i` has to go: one or both must die,
    /// or both switch places. False when `i` moved or died meanwhile.
    // C: part of dbridge.c do_entity (654-687)
    fn makes_way(
        &mut self,
        occ: &mut Occupants,
        (i, old): (usize, Coord),
        (o, new): (usize, Coord),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        while self.ending.game.is_none() && occ.e_at(new).is_some_and(|at| at != i) {
            self.do_entity(occ, o, events);
        }
        self.ending.game.is_none() && occ.e_at(old) == Some(i)
    }

    /// `e` is at `to`; the hero does not look round yet.
    // C: part of dbridge.c do_entity (690-699)
    fn goes_to(&mut self, e: &Entity, to: Coord) {
        if self.is_u(e) {
            let view = self.viz_array();
            self.arena.actors[e.emon].coord = to;
            self.viz_array_stands(view);
        } else {
            self.place_monster(e.emon, to);
            self.update_monster_region(e.emon);
        }
    }

    /// Where it is now it lives, or dies: behind the raised bridge, or on the
    /// square of the bridge.
    // C: part of dbridge.c do_entity (704-758)
    fn arrives(
        &mut self,
        occ: &mut Occupants,
        i: usize,
        e_inview: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(e) = occ.get(i).cloned() else {
            return;
        };
        if self.is_db_wall(e.at) {
            if e_inview {
                self.behind_the_bridge(&e, events);
            }
            if !self.e_survives_at(&e, e.at) {
                let end = (EndHow::Crushing, Killer::an("closing drawbridge"));
                self.e_died(occ, i, XKILL_NOMSG, end, events);
            }
            return;
        }
        let (pool, lava) = (self.is_pool(e.at), self.level.get_tile(e.at).is_lava());
        if pool && !e_inview {
            if let Some(you) = self.you_hear().filter(|_| !self.deaf()) {
                say(events, &Messages::hears_splash(you, false, self.locale));
            }
        }
        if self.e_survives_at(&e, e.at) {
            if e_inview && !e.is_aloft() {
                self.say_fate(&e, BridgeFate::FallsFromBridge, events);
            }
            return;
        }
        // drown() will supply msgs if nec.
        if (pool || lava) && e_inview && !self.is_u(&e) {
            let fate = match self.hallucination() {
                true => BridgeFate::DrinksUp { lava },
                false => BridgeFate::FallsInto { lava },
            };
            self.say_fate(&e, fate, events);
        }
        let how = match (pool, lava) {
            (true, _) => EndHow::Drowning,
            (false, true) => EndHow::Burning,
            _ => EndHow::Crushing, // arbitrary
        };
        let end = (how, Killer::bare("fell from a drawbridge"));
        self.e_died(occ, i, no_corpse(e_inview), end, events);
    }

    /// The lines of one who is where the portcullis comes down.
    // C: part of dbridge.c do_entity (705-714)
    fn behind_the_bridge(&self, e: &Entity, events: &mut Vec<GameEvent>) {
        if !self.is_u(e) {
            return self.say_fate(e, BridgeFate::Behind, events);
        }
        say(events, Messages::tumble_towards_portcullis(self.locale));
        let passes = self.automiss(e);
        say(events, Messages::at_the_portcullis(passes, self.locale));
    }
}
