//! What the magic of a wand or a spell does to a door (lock.c `doorlock`).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{DoorMagic, Messages};
use nethacked_types::{Coord, DoorState, ItemClass, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `doorlock(otmp, x, y)`: the wand or the spell `otmp` hits the door
    /// or the secret door at `at`. True when it did something.
    // C: lock.c doorlock
    pub fn doorlock(&mut self, otmp: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let otyp = self.otyp(otmp);
        let opens = matches!(otyp, Some(K::WAN_OPENING | K::SPE_KNOCK));
        let strikes = matches!(otyp, Some(K::WAN_STRIKING | K::SPE_FORCE_BOLT));
        if let Tile::SecretDoor { trapped, .. } = *self.level.get_tile(at) {
            if !opens && !strikes {
                return false;
            }
            let state = DoorState::Closed; // whatever its lock was
            self.level.set_tile(at, Tile::Door { state, trapped });
            if self.cansee(at) {
                say(events, Messages::door_appears_in_wall(self.locale));
            }
            if opens {
                return true;
            }
        }
        let Tile::Door { state, trapped } = *self.level.get_tile(at) else {
            return false;
        };
        let res = if strikes {
            self.door_struck(at, state, trapped, events)
        } else if opens {
            self.door_unlocked(at, state, trapped, events)
        } else {
            self.door_locked(otmp, at, state, trapped, events)
        };
        if res && self.picking_at(at) {
            // maybe unseen monster zaps door you're unlocking
            self.stop_occupation(events);
            self.reset_pick();
        }
        res
    }

    /// `doorlock` of opening.
    // C: part of lock.c doorlock
    fn door_unlocked(
        &mut self,
        at: Coord,
        state: DoorState,
        trapped: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if state != DoorState::Locked {
            return false;
        }
        let state = DoorState::Closed;
        self.level.set_tile(at, Tile::Door { state, trapped });
        self.tell_door_magic(at, DoorMagic::Unlocks, events);
        true
    }

    /// `doorlock` of locking.
    // C: part of lock.c doorlock
    fn door_locked(
        &mut self,
        otmp: ItemId,
        at: Coord,
        state: DoorState,
        trapped: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mysterywand = self.arena.items[otmp].class == ItemClass::Wand && !self.dknown(otmp);
        if self.is_rogue_level() {
            return self.doorway_hidden(at, mysterywand, events);
        }
        if self.obstructed(at, mysterywand, events) {
            return false;
        }
        // don't allow doors to close over traps
        if self.trap_at(at).is_some() {
            say(
                events,
                Messages::door_magic(DoorMagic::Dissipates, self.locale),
            );
            return false;
        }
        let what = match state {
            DoorState::Closed => Some(DoorMagic::Locks),
            DoorState::Open => Some(DoorMagic::SwingsShut),
            DoorState::Broken => Some(DoorMagic::Reassembles),
            DoorState::NoDoor => Some(DoorMagic::Assembles),
            DoorState::Locked => None,
        };
        self.block_point(at);
        let state = DoorState::Locked;
        self.level.set_tile(at, Tile::Door { state, trapped });
        if let Some(what) = what {
            self.tell_door_magic(at, what, events);
        }
        what.is_some()
    }

    /// `doorlock` of locking on the Rogue level, which has no real doors: the
    /// doorway is hidden.
    // C: part of lock.c doorlock
    fn doorway_hidden(
        &mut self,
        at: Coord,
        mysterywand: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let vis = self.cansee(at);
        if vis {
            self.tell_door_magic(at, DoorMagic::PrimitiveDoorway, events);
        } else if let Some(you_hear) = self.you_hear() {
            say(events, &Messages::hears_swoosh(you_hear, self.locale));
        }
        if self.obstructed(at, mysterywand, events) {
            if vis {
                self.tell_door_magic(at, DoorMagic::CloudDissipates, events);
            }
            return false;
        }
        self.block_point(at);
        let hidden = Tile::SecretDoor {
            locked: false,
            trapped: false,
        };
        self.level.set_tile(at, hidden);
        if vis {
            self.tell_door_magic(at, DoorMagic::DoorwayVanishes, events);
        }
        true
    }

    /// `if (msg && cansee(x, y)) pline1(msg)`.
    // C: part of lock.c doorlock
    fn tell_door_magic(&self, at: Coord, what: DoorMagic, events: &mut Vec<GameEvent>) {
        if self.cansee(at) {
            say(events, Messages::door_magic(what, self.locale));
        }
    }
}
