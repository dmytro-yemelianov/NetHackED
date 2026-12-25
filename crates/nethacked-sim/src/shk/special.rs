//! The hero's step into or out of a special room (card S1, C hack.c
//! `check_special_room`): the shops she leaves and enters, and the messages of the
//! other special rooms.

use nethacked_data::MonsterSpeciesId as M;
use nethacked_dungeon::room::rtype::{
    ANTHOLE, BARRACKS, BEEHIVE, COCKNEST, COURT, DELPHI, LEPREHALL, MORGUE, OROOM, SHOPBASE, SWAMP,
    TEMPLE, ZOO,
};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `check_special_room(newlev)`: the hero's rooms after a move: the shop she
    /// left, the shop and the special rooms she entered. C reads where she was from `u`;
    /// so does this, and `from` and `to` of the engine's callers go unread.
    // not modelled: the achievement of Mine Town, record_achievement(ACH_TOWN), by `In_mines` and `in_town` (M8)
    // C: hack.c check_special_room
    pub fn check_special_room(&mut self, newlev: bool, _from: Coord, _to: Coord) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.move_update(newlev);
        if self.hero_rooms.ushops0[0] != 0 {
            self.u_left_shop(self.hero_rooms.ushops_left, newlev, &mut events);
        }
        let (uentered, ushops_entered) = (self.hero_rooms.uentered, self.hero_rooms.ushops_entered);
        if uentered[0] == 0 && ushops_entered[0] == 0 {
            return events; // no entrance messages necessary
        }
        // Did we just enter a shop?
        if ushops_entered[0] != 0 {
            self.u_entered_shop(ushops_entered, &mut events);
        }
        for &ptr in uentered.iter().take_while(|&&r| r != 0) {
            self.entered_special_room(i32::from(ptr) - i32::from(ROOMOFFSET), &mut events);
        }
        events
    }

    /// C `check_special_room`'s loop: the room `roomno` the hero entered gives its
    /// message once, then is an ordinary room (a vault, a temple and a shop stay).
    // C: hack.c check_special_room
    fn entered_special_room(&mut self, roomno: i32, events: &mut Vec<GameEvent>) {
        let idx = roomno.max(0) as usize;
        let rt = self.svr_room(idx).map_or(0, |r| i32::from(r.rtype));
        // Did we just enter some other special room? vault.c insists that a vault remain
        // a VAULT, and temples should remain TEMPLEs, but everything else gives a message
        // only the first time
        if rt == i32::from(TEMPLE) {
            self.intemple(roomno + i32::from(ROOMOFFSET), events);
        }
        let silent = rt == i32::from(DELPHI) && self.monstinroom(M::ORACLE, idx).is_none();
        let message = self.special_room_message(idx, rt, events);
        // msg_given
        if (message && !silent) || rt == i32::from(TEMPLE) || rt >= i32::from(SHOPBASE) {
            self.room_discovered(idx);
        }
        if !message {
            return; // C's default: rt = 0
        }
        if let Some(room) = self.svr_room_mut(idx) {
            room.rtype = OROOM;
        }
        if self.search_special(rt as i8).is_none() {
            // No more room of that type
            let flags = &mut self.level.flags;
            match rt as i8 {
                COURT => flags.has_court = false,
                SWAMP => flags.has_swamp = false,
                MORGUE => flags.has_morgue = false,
                ZOO => flags.has_zoo = false,
                BARRACKS => flags.has_barracks = false,
                TEMPLE => flags.has_temple = false,
                BEEHIVE => flags.has_beehive = false,
                _ => {}
            }
        }
        if matches!(rt as i8, COURT | SWAMP | MORGUE | ZOO) {
            self.special_room_wakes(roomno, events);
        }
    }

    /// C `check_special_room`'s switch: the message of the special room `roomno` of type
    /// `rt`; false for the types of C's default (a temple, a shop, a vault), whose `rt`
    /// C sets to 0.
    // not modelled: SetVoice of the Oracle (M8)
    // C: hack.c check_special_room
    fn special_room_message(
        &mut self,
        roomno: usize,
        rt: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        let line: String = match rt as i8 {
            ZOO => Messages::room_zoo(loc).into(),
            SWAMP => Messages::room_swamp(self.blind(), loc).into(),
            COURT => Messages::room_court(
                self.furniture_present(&Tile::Throne { looted: false }, roomno),
                loc,
            )
            .into(),
            LEPREHALL => Messages::room_leprehall(loc).into(),
            MORGUE if self.midnight() => {
                Messages::room_morgue_midnight(&self.u_locomotion("Run"), loc)
            }
            MORGUE => Messages::room_morgue(loc).into(),
            BEEHIVE | COCKNEST | ANTHOLE => {
                let (nest, anthole) = (rt == i32::from(COCKNEST), rt == i32::from(ANTHOLE));
                Messages::room_hive(nest, anthole, loc).into()
            }
            BARRACKS => {
                let military = [M::SOLDIER, M::SERGEANT, M::LIEUTENANT, M::CAPTAIN]
                    .into_iter()
                    .any(|pm| self.monstinroom(pm, roomno).is_some());
                Messages::room_barracks(military, loc).into()
            }
            DELPHI => {
                let Some(oracle) = self.monstinroom(M::ORACLE, roomno) else {
                    return true; // msg_given = FALSE
                };
                if !self.arena.actors[oracle].is_peaceful {
                    Messages::delphi_hostile(&self.plname(), loc)
                } else {
                    Messages::delphi_welcome(self.shk_hello(None), &self.plname(), loc)
                }
            }
            _ => return false,
        };
        say(events, &line);
        true
    }

    /// C `check_special_room`: entering a court, a swamp, a morgue or a zoo may wake
    /// those in it. C compares the room's index to the squares' numbers, which carry
    /// ROOMOFFSET: it asks the monsters of the room `roomno - ROOMOFFSET`.
    // C: hack.c check_special_room
    fn special_room_wakes(&mut self, roomno: i32, events: &mut Vec<GameEvent>) {
        for mtmp in self.fmon() {
            if self.deadmonster(mtmp) {
                continue;
            }
            let at = self.arena.actors[mtmp].coord;
            if roomno != i32::from(self.level.sq(at).roomno) {
                continue;
            }
            if !self.stealth() && self.rn2(3) == 0 {
                self.wake_msg(mtmp, false, events);
                self.arena.actors[mtmp].mon.msleeping = false;
            }
        }
    }
}
