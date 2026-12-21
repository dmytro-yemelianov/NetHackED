//! The hero enters a temple (card T1, C priest.c `intemple`): the priest's
//! greeting and what she feels, or the eerie feeling of a temple without a
//! priest and its ghost.

#![allow(clippy::ptr_arg)] // the seams keep C's `events` vector for their callers

use nethacked_arena::{ActorId, Epri};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;
use nethacked_types::BranchId;

use crate::actions::stairs::SANCTUM_DEPTH;
use crate::events::GameEvent;
use crate::helpless::{DynamicReason, MultiReason, NoMoveMsg};
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

use super::query::ALGN_SINNED;

/// C `ALGN_DEVOUT` (priest.c:10): better than fervent.
const ALGN_DEVOUT: i32 = 14;

impl SimulationWorld {
    /// C `intemple(roomno)`: the hero has just entered the temple `roomno`.
    // C: priest.c intemple
    pub fn intemple(&mut self, roomno: i32, events: &mut Vec<GameEvent>) {
        // don't do anything if hero is already in the room
        if self.temple_occupied(&self.hero_rooms.urooms0) != 0 {
            return;
        }
        match self.findpriest(roomno as u8) {
            Some(priest) => self.intemple_tended(priest, events),
            None => self.intemple_untended(events),
        }
    }

    /// C `Is_sanctum(&u.uz)`.
    fn is_sanctum(&self) -> bool {
        self.current_branch == BranchId::Gehennom && self.depth == SANCTUM_DEPTH
    }

    /// `intemple` of a temple with its priest: he intones, greets her, and
    /// she feels the peace or the menace of the place.
    // C: priest.c intemple
    fn intemple_tended(&mut self, priest: ActorId, events: &mut Vec<GameEvent>) {
        // not modelled: record_achievement(ACH_TMPL) (M8)
        let shrined = self.has_shrine(Some(priest));
        let is_high = self.mdat(priest).and_then(|d| d.id) == Some(M::HIGH_CLERIC);
        let sanctum = is_high && (self.is_sanctum() || self.in_endgame());
        let m = &self.arena.actors[priest].mon;
        let can_speak = !m.msleeping && m.mcanmove; // !helpless(priest)
        let moves = self.scheduler.turn as i64;
        let Some(intone_time) = m.epri.as_ref().map(|e| e.intone_time) else {
            return;
        };
        if can_speak && !self.deaf() && moves >= intone_time {
            self.intemple_intones(priest, sanctum, events);
        }
        self.intemple_greets(priest, shrined, sanctum, can_speak, events);
        if !sanctum {
            self.intemple_feeling(priest, shrined, events);
        }
        // not modelled: mapseen_temple, the overview's Valley and Sanctum (M8)
    }

    /// `intemple`'s "%s intones:", and the time of the next.
    // C: priest.c intemple
    fn intemple_intones(&mut self, priest: ActorId, sanctum: bool, events: &mut Vec<GameEvent>) {
        let mut seen = self.arena.actors[priest].clone();
        let who = if self.canseemon(&seen) {
            // the Sanctum's priest is not "of Moloch" here, nor any priest of
            // the endgame of his god
            if sanctum && !self.hallucination() {
                seen.mon.ispriest = false;
            }
            Some(self.priest_monnam(&seen, true))
        } else {
            None
        };
        say(events, &Messages::intones(who.as_deref(), self.locale));
        let moves = self.scheduler.turn as i64;
        let next = moves + i64::from(self.d(10, 500)); // ~2505
        if let Some(epri) = self.arena.actors[priest].mon.epri.as_mut() {
            epri.intone_time = next;
            // don't suppress the entry message just after the introduction
            epri.enter_time = 0;
        }
    }

    /// `intemple`'s spoken greeting: the Sanctum's, or the pilgrim's.
    // C: priest.c intemple
    fn intemple_greets(
        &mut self,
        priest: ActorId,
        shrined: bool,
        sanctum: bool,
        can_speak: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let moves = self.scheduler.turn as i64;
        let enter_time = self.arena.actors[priest]
            .mon
            .epri
            .as_ref()
            .map_or(0, |e| e.enter_time);
        let (mut msg1, mut msg2) = (None, None);
        if sanctum && self.is_sanctum() {
            if self.arena.actors[priest].is_peaceful {
                // first time inside
                msg1 = Some(Messages::sanctum_infidel(loc));
                msg2 = Some(Messages::sanctum_be_gone(loc));
                self.arena.actors[priest].is_peaceful = false;
                // became angry voluntarily; no penalty for attacking him
                self.set_malign_priest(priest);
            } else {
                // repeat visit, or attacked priest before entering
                msg1 = Some(Messages::desecrate_by_presence(loc));
            }
        } else if moves >= enter_time {
            msg1 = Some(Messages::pilgrim_enter(shrined, loc));
        }
        let Some(msg1) = msg1.filter(|_| can_speak && !self.deaf()) else {
            return;
        };
        // not modelled: SetVoice (M8)
        say(events, msg1);
        if let Some(msg2) = msg2 {
            say(events, msg2);
        }
        let next = moves + i64::from(self.d(10, 100)); // ~505
        if let Some(epri) = self.arena.actors[priest].mon.epri.as_mut() {
            epri.enter_time = next;
        }
    }

    /// `intemple`'s forbidding feeling, or sense of peace, unless she had it
    /// lately and her standing has not changed since.
    // C: priest.c intemple
    fn intemple_feeling(&mut self, priest: ActorId, shrined: bool, events: &mut Vec<GameEvent>) {
        let coaligned = self.p_coaligned(&self.arena.actors[priest]);
        let record = self.alignment_record;
        let hostile = !shrined || !coaligned || record <= ALGN_SINNED;
        let line = if hostile {
            Messages::forbidding_feeling(shrined && coaligned, self.locale)
        } else {
            Messages::sense_of_peace(record >= ALGN_DEVOUT, self.locale)
        };
        let Some(epri) = self.arena.actors[priest].mon.epri.clone() else {
            return;
        };
        let (this, other) = times(&epri, hostile);
        let moves = self.scheduler.turn as i64;
        if moves >= this || other >= this {
            say(events, line);
            let this = moves + i64::from(self.d(10, 20)); // ~55
                                                          // the switch may just have happened, and the last threshold be
                                                          // larger
            let other = if this <= other { this - 1 } else { other };
            if let Some(epri) = self.arena.actors[priest].mon.epri.as_mut() {
                match hostile {
                    true => (epri.hostile_time, epri.peaceful_time) = (this, other),
                    false => (epri.peaceful_time, epri.hostile_time) = (this, other),
                }
            }
        }
    }

    /// `intemple` of a temple without its priest: an eerie line, and one time
    /// in five a ghost that frightens her.
    // C: priest.c intemple
    fn intemple_untended(&mut self, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        match self.rn2(4) {
            0 => say(events, Messages::eerie_feeling(loc)),
            1 => say(events, Messages::being_watched(loc)),
            // not modelled: body_part of a hero polymorphed into a monster
            // without a spine (M6)
            2 => say(events, Messages::shiver_runs_down(loc)),
            _ => {} // no message
        }
        if self.rn2(5) != 0 {
            return;
        }
        let Some(ghost) = self.species_index(M::GHOST) else {
            return;
        };
        let at = Some(self.hero_coord());
        let Some(mtmp) = self.makemon(Some(ghost), at, MmFlags::NOMSG, events) else {
            return;
        };
        let ngen = self.births.get(&M::GHOST).copied().unwrap_or(0);
        if self.canspotmon(&self.arena.actors[mtmp]) {
            say(events, &Messages::ghost_appears(ngen < 5, ngen < 10, loc));
        } else {
            say(events, Messages::sense_a_presence(loc));
        }
        self.arena.actors[mtmp].is_peaceful = false;
        self.set_malign(mtmp);
        // flags.verbose is on
        say(events, Messages::frightened_unable_to_move(loc));
        // not modelled: nomovemsg "You regain your composure.", which
        // NoMoveMsg does not hold (R1)
        let text = "being terrified of a ghost".to_string();
        let why = MultiReason::Dynamic(DynamicReason { m_id: 0, text });
        self.nomul_helpless(3, NoMoveMsg::Silent, why);
    }
}

/// The time of the feeling `intemple` gives (`hostile_time` or
/// `peaceful_time`) and of the other one.
fn times(epri: &Epri, hostile: bool) -> (i64, i64) {
    match hostile {
        true => (epri.hostile_time, epri.peaceful_time),
        false => (epri.peaceful_time, epri.hostile_time),
    }
}
