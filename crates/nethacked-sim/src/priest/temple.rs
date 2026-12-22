//! The temple's priest (card T1): how he moves (`pri_move`), turns angry
//! (`angry_priest`) or roams (`mk_roamer`, `reset_hostility`), and his record
//! across levels and saves (`clearpriests`, `restpriest`,
//! `forget_temple_entry`). His lines are in their own files: `intemple`
//! (enter.rs), `priest_talk` (talk.rs) and `ghod_hitsu` (wrath.rs).

#![allow(clippy::ptr_arg)] // the seams keep C's `events` vector for their callers

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::monmove::traps::ALL_TRAPS;
use crate::monmove::RLOC_NOMSG;
use crate::peace::alignment_type;
use crate::shk::{cstr, on_level};
use crate::world::{say, SimulationWorld};

use super::query::amask2align;

impl SimulationWorld {
    /// C `clearpriests()`: before the bones are saved, the priests who are
    /// not on their shrine's level are gone.
    // C: priest.c clearpriests
    pub fn clearpriests(&mut self) {
        for mtmp in self.fmon() {
            if self.deadmonster(mtmp) {
                continue;
            }
            let m = &self.arena.actors[mtmp].mon;
            let away = m
                .epri
                .as_ref()
                .is_some_and(|e| !on_level(&e.shrlevel, &self.u_uz()));
            if m.ispriest && away {
                // mongone tells nothing of a monster that is not seen to go
                self.mongone(mtmp, &mut Vec::new());
            }
        }
    }

    /// C `forget_temple_entry(priest)`: the times of the temple's greetings
    /// start afresh, for a hero who left the level and comes back.
    // C: priest.c forget_temple_entry
    pub fn forget_temple_entry(&mut self, priest: ActorId) {
        forget_temple_times(&mut self.arena.actors[priest]);
    }

    /// The world as a save holds it: savemonchn forgets when the hero was
    /// last greeted in a temple, and the lock she worked on is not in it.
    // C: save.c savemonchn
    pub(crate) fn clone_to_save(&self) -> Self {
        let mut saved = self.clone();
        for (_, m) in saved.arena.actors.iter_mut() {
            forget_temple_times(m);
        }
        saved.forget_lock_in_save();
        saved
    }

    /// C `mk_roamer(ptr, alignment, x, y, peaceful)`: a minion of the god of
    /// `alignment` made at `at` for a temple of a level's script, who roams
    /// and is no priest.
    // C: priest.c mk_roamer
    pub fn mk_roamer(
        &mut self,
        ptr: usize,
        alignment: i8,
        at: Coord,
        peaceful: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let coaligned = alignment_type(self.hero_alignment()) == i32::from(alignment);
        if let Some(there) = self.m_at(at) {
            let _ = self.rloc(there, RLOC_NOMSG, events); // insurance
        }
        let flags = crate::mon_types::MmFlags::ADJACENTOK
            | crate::mon_types::MmFlags::EMIN
            | crate::mon_types::MmFlags::NOMSG;
        let roamer = self.makemon(Some(ptr), Some(at), flags, events)?;
        let m = &mut self.arena.actors[roamer];
        if let Some(emin) = m.mon.emin.as_mut() {
            emin.min_align = alignment;
            emin.renegade = coaligned && !peaceful;
        }
        m.mon.ispriest = false;
        m.mon.isminion = true;
        self.mon_learns_ttyp(roamer, ALL_TRAPS); // traps are known
        let m = &mut self.arena.actors[roamer];
        m.is_peaceful = peaceful;
        m.mon.msleeping = false;
        self.set_malign(roamer); // peaceful may have changed
        Some(roamer)
    }

    /// C `reset_hostility(roamer)`: a roaming cleric or Angel of another god
    /// than the hero's is no longer at peace with her.
    // C: priest.c reset_hostility
    pub fn reset_hostility(&mut self, roamer: ActorId) {
        let m = &self.arena.actors[roamer];
        if !m.mon.isminion {
            return;
        }
        let id = self.mdat(roamer).and_then(|d| d.id);
        if id != Some(M::ALIGNED_CLERIC) && id != Some(M::ANGEL) {
            return;
        }
        let min_align = m.mon.emin.as_ref().map_or(0, |e| e.min_align);
        if i32::from(min_align) != alignment_type(self.hero_alignment()) {
            let m = &mut self.arena.actors[roamer];
            (m.is_peaceful, m.tameness, m.is_tame) = (false, 0, false);
            self.set_malign(roamer);
        }
        self.shows_up(roamer); // newsym
    }

    /// C `angry_priest()`: the priest of the temple the hero is in wakes
    /// angry; with his altar gone or converted he roams as a minion.
    // C: priest.c angry_priest
    pub fn angry_priest(&mut self, events: &mut Vec<GameEvent>) {
        let room = self.temple_occupied(&self.hero_rooms.urooms);
        let Some(priest) = self.findpriest(room) else {
            return;
        };
        self.wakeup(priest, false, events);
        self.setmangry(priest, false, events);
        let Some(epri) = self.arena.actors[priest].mon.epri.clone() else {
            return;
        };
        let at = Coord::new_unchecked(epri.shrpos.x as usize, epri.shrpos.y as usize);
        let kept = match self.level.get_tile(at) {
            Tile::Altar { align } | Tile::HighAltar { align } => {
                amask2align(*align) == i32::from(epri.shralign)
            }
            _ => false,
        };
        if !kept {
            self.newemin(priest);
            let m = &mut self.arena.actors[priest].mon;
            m.ispriest = false; // now a roaming minion
            m.isminion = true;
            if let Some(emin) = m.emin.as_mut() {
                emin.min_align = epri.shralign;
                emin.renegade = false;
            }
            // discard priest's memory of his former shrine
            m.free_epri();
        }
    }

    /// C `restpriest(mtmp, ghostly)`: a priest of a bones level keeps his
    /// shrine on the level he is restored to.
    // C: priest.c restpriest
    pub fn restpriest(&mut self, mtmp: ActorId, ghostly: bool) {
        let uz = self.u_uz();
        if uz.dlevel != 0 && ghostly {
            if let Some(epri) = self.arena.actors[mtmp].mon.epri.as_mut() {
                epri.shrlevel = uz;
            }
        }
    }

    /// C `pri_move(priest)`: a priest mills around his altar, or goes for a
    /// hero he is angry with. -1 when he is not in his temple, 0 when he
    /// attacked, else `move_special`'s.
    // C: priest.c pri_move
    pub fn pri_move(&mut self, priest: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let om = self.arena.actors[priest].coord;
        if !self.histemple_at(Some(priest), om) {
            return -1;
        }
        let Some(epri) = self.arena.actors[priest].mon.epri.clone() else {
            return -1;
        };
        let temple = epri.shroom as u8;
        // mill around the altar
        let mut gx = i32::from(epri.shrpos.x) + self.rn1(3, -1);
        let mut gy = i32::from(epri.shrpos.y) + self.rn1(3, -1);
        let mut avoid = true;
        let peaceful = self.arena.actors[priest].is_peaceful;
        if !peaceful || (self.conflict() && !self.resist_conflict(priest)) {
            let u = self.hero_coord();
            if self.monnear(priest, u) {
                if self.displaced() {
                    let who = self.priest_monnam(&self.arena.actors[priest], false);
                    say(
                        events,
                        &Messages::displaced_image_no_fool(&who, self.locale),
                    );
                }
                let _ = self.mattacku(priest, events);
                return 0;
            } else if cstr(&self.hero_rooms.urooms).contains(&temple) {
                // chase player if inside temple & can see him
                if self.arena.actors[priest].mon.mcansee && self.m_canseeu(priest) {
                    (gx, gy) = (u.x as i32, u.y as i32);
                }
                avoid = false;
            }
        } else if self.invis() {
            avoid = false;
        }
        let gg = Coord::new_unchecked(gx as usize, gy as usize);
        self.move_special(priest, false, 1, false, avoid, om, gg, events)
    }
}

/// What `forget_temple_entry` forgets, on a priest's own record.
// C: priest.c forget_temple_entry
pub(crate) fn forget_temple_times(m: &mut ActorRecord) {
    let Some(epri) = m.mon.epri.as_mut().filter(|_| m.mon.ispriest) else {
        // C: impossible("attempting to manipulate shrine data for non-priest?")
        return;
    };
    epri.intone_time = 0;
    epri.enter_time = 0;
    epri.peaceful_time = 0;
    epri.hostile_time = 0;
}
