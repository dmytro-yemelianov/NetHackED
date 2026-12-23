//! What a magical opening does round the hero (C `detect.c` `openit`,
//! `openone`).

use nethacked_data::mondata::digests;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DoorState, Tile, TrapType, BOLT_LIM};

use super::is_box;
use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Opens what is closed or hidden round the hero, or makes her engulfer let
    /// go (-1). How many things it found.
    // C: detect.c openit
    pub(crate) fn openit(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        if let Some(ustuck) = self.plight.ustuck.filter(|_| self.plight.uswallow) {
            if self.mdat(ustuck).is_some_and(digests) {
                let mon = self.augmented_view(ustuck);
                let line = Messages::its_mouth_opens(&mon, self.blind(), self.locale);
                say(events, &line);
            }
            self.expels(ustuck, None, true, events);
            return -1;
        }
        let mut num = 0;
        for at in self.do_clear_area(self.hero_coord(), BOLT_LIM as usize) {
            num += self.openone(at, events);
        }
        num
    }

    /// Unlocks the boxes at `at`, then opens its door, corridor, trap or
    /// drawbridge. How many things that was.
    // C: detect.c openone
    fn openone(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> i32 {
        let mut num = 0;
        for otmp in self.arena.items_at_floor(at) {
            if self.otyp(otmp).is_some_and(is_box) && self.arena.items[otmp].locked {
                self.arena.items[otmp].locked = false;
                num += 1;
            }
        }
        // let it fall to the next cases. could be on trap.
        if matches!(self.level.get_tile(at), Tile::SecretDoor { .. }) {
            self.cvt_sdoor_to_door(at);
            self.opens_door(at, events);
            return num + 1;
        }
        match *self.level.get_tile(at) {
            Tile::Door {
                state: DoorState::Closed | DoorState::Locked,
                ..
            } => {
                self.opens_door(at, events);
                return num + 1;
            }
            Tile::SecretCorr => {
                self.level.set_tile(at, Tile::Corr);
                self.unblock_point(at);
                return num + 1;
            }
            _ => {}
        }
        if let Some(ttyp) = self.trap_at(at) {
            let ttmp = self.level.traps.get_mut(&at).expect("the trap at `at`");
            if !ttmp.tseen && ttyp != TrapType::Statue {
                ttmp.tseen = true;
                num += 1;
            }
            let mon = match at == self.hero_coord() {
                true => Some(self.player_id),
                false => self.m_at(at),
            };
            let mut dummy = false; // unneeded "you notice it"
            if mon.is_some_and(|mon| {
                self.openholdingtrap(mon, &mut dummy, events)
                    || self.openfallingtrap(mon, true, &mut dummy, events)
            }) {
                num += 1;
            }
        } else if let Some(bridge) = self.find_drawbridge(at) {
            self.open_drawbridge(bridge, events);
            num += 1;
        }
        num
    }

    /// `openone`'s door: it opens, or its trap goes off.
    // C: part of `openone` (detect.c)
    fn opens_door(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let trapped = matches!(self.level.get_tile(at), Tile::Door { trapped: true, .. });
        let state = if trapped {
            if dist2(self.hero_coord(), at) < 3 {
                self.b_trapped("door", false, events);
            } else {
                let (sees, deaf) = (self.cansee(at), self.deaf());
                let line = Messages::explosion_of_a_door(sees, deaf, self.locale);
                self.norep(events, line);
            }
            self.wake_nearto(at, 11 * 11, events);
            DoorState::NoDoor
        } else {
            DoorState::Open
        };
        let trapped = false;
        self.level.set_tile(at, Tile::Door { state, trapped });
        self.unblock_point(at);
    }
}
