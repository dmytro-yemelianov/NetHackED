//! The sounds of the level's special rooms (card C1): sounds.c `mon_in_room` and the room
//! sounds `dosounds` walks the monsters with. Each C callback is its test, which
//! `get_iter_mons` takes, then its draws and line for the monster it stopped at: C's callbacks
//! draw and speak only when they hold.

use nethacked_arena::ActorId;
use nethacked_core::ac::ArmorSlot;
use nethacked_core::peace::A_NONE;
use nethacked_data::mondata;
use nethacked_data::shop_tables::TEMPLE_MSG;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_dungeon::room::rtype::{BEEHIVE, COURT, MORGUE, ZOO};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_i18n::{LevelSound, Messages};
use nethacked_types::{Alignment, Coord};

use crate::events::GameEvent;
use crate::shk::cstr;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mon_in_room(mon, rmtyp)`: `mon` stands in a room of type `rmtyp`.
    // C: sounds.c mon_in_room
    pub(crate) fn mon_in_room(&self, mon: ActorId, rmtyp: i8) -> bool {
        let rno = self.level.roomno(self.arena.actors[mon].coord);
        rno >= ROOMOFFSET
            && self
                .level
                .rooms
                .get(usize::from(rno - ROOMOFFSET))
                .is_some_and(|r| r.rtype == rmtyp)
    }

    /// C `You_hear` of a room's sound.
    fn hear_room(&self, sound: LevelSound, events: &mut Vec<GameEvent>) {
        if let Some(you) = self.you_hear() {
            say(events, &Messages::you_hear_sound(you, &sound, self.locale));
        }
    }

    /// `throne_mon_sound`'s test: a sleeper, a lord or a prince, no animal, in a court.
    fn throne_mon(&self, mon: ActorId) -> bool {
        let Some(d) = self.mdat(mon) else {
            return false;
        };
        (self.arena.actors[mon].mon.msleeping || mondata::is_lord(d) || mondata::is_prince(d))
            && !mondata::is_animal(d)
            && self.mon_in_room(mon, COURT)
    }

    /// C `get_iter_mons(throne_mon_sound)`: courtly sounds, or a shout of "Off with her
    /// head!", which is no `You_hear`.
    // C: sounds.c throne_mon_sound
    pub(super) fn throne_mon_sound(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.get_iter_mons(Self::throne_mon).is_none() {
            return false;
        }
        let which = self.rn2(3) as usize + usize::from(self.hallucination());
        if which != 2 {
            self.hear_room(LevelSound::Throne(which), events);
        } else {
            say(
                events,
                &Messages::off_with_head(self.hero_female(), self.locale),
            );
        }
        true
    }

    /// `beehive_mon_sound`'s test: a flying ant (C `S_ANT`) in a beehive.
    fn beehive_mon(&self, mon: ActorId) -> bool {
        self.mdat(mon)
            .is_some_and(|d| d.glyph == 'a' && mondata::is_flyer(d))
            && self.mon_in_room(mon, BEEHIVE)
    }

    /// C `get_iter_mons(beehive_mon_sound)`.
    // C: sounds.c beehive_mon_sound
    pub(super) fn beehive_mon_sound(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.get_iter_mons(Self::beehive_mon).is_none() {
            return false;
        }
        let which = self.rn2(2) as usize + usize::from(self.hallucination());
        let bonnet = self.worn_in(ArmorSlot::Helmet).is_some();
        self.hear_room(LevelSound::Beehive { which, bonnet }, events);
        true
    }

    /// `morgue_mon_sound`'s test: the undead or a vampire shifter in a morgue.
    fn morgue_mon(&self, mon: ActorId) -> bool {
        (self.mdat(mon).is_some_and(mondata::is_undead) || self.is_vampshifter(mon))
            && self.mon_in_room(mon, MORGUE)
    }

    /// C `get_iter_mons(morgue_mon_sound)`: a quiet, or the hero's hair standing up.
    // C: sounds.c morgue_mon_sound
    pub(super) fn morgue_mon_sound(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.get_iter_mons(Self::morgue_mon).is_none() {
            return false;
        }
        let which = self.rn2(2) as usize + usize::from(self.hallucination());
        let [hair, neck, head] =
            [Part::Hair, Part::Neck, Part::Head].map(|part| self.body_part(self.player_id, part));
        say(
            events,
            &Messages::morgue_feeling(which, (hair, neck, head), self.locale),
        );
        true
    }

    /// `zoo_mon_sound`'s test: a sleeper or an animal in a zoo.
    fn zoo_mon(&self, mon: ActorId) -> bool {
        (self.arena.actors[mon].mon.msleeping || self.mdat(mon).is_some_and(mondata::is_animal))
            && self.mon_in_room(mon, ZOO)
    }

    /// C `get_iter_mons(zoo_mon_sound)`.
    // C: sounds.c zoo_mon_sound
    pub(super) fn zoo_mon_sound(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.get_iter_mons(Self::zoo_mon).is_none() {
            return false;
        }
        let selection = self.rn2(2) as usize + usize::from(self.hallucination());
        self.hear_room(LevelSound::Zoo(selection), events);
        true
    }

    /// `temple_priest_sound`'s test: an active priest in his temple, the hero outside it.
    fn temple_priest(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        let Some(shroom) = m.mon.epri.as_ref().map(|e| e.shroom) else {
            return false;
        };
        m.mon.ispriest
            && self.inhistemple(Some(mon))
            && !self.mon_helpless(mon)
            && self.temple_occupied(cstr(&self.hero_rooms.urooms)) as i8 != shroom
    }

    /// C `get_iter_mons(temple_priest_sound)`: one of `temple_msg`, drawn until it fits: a
    /// speechless priest gives none of the spoken ones (`*`), and a sacrifice (`#`) is not
    /// heard while the priest or the altar is in sight; fifty tries.
    // not modelled: halu_gname's random god of a hallucination (display RNG, M8)
    // C: sounds.c temple_priest_sound
    pub(super) fn temple_priest_sound(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let Some(mon) = self.get_iter_mons(Self::temple_priest) else {
            return false;
        };
        let hallu = usize::from(self.hallucination());
        let Some(epri) = self.arena.actors[mon].mon.epri.clone() else {
            return false;
        };
        let altar = Coord::new_unchecked(epri.shrpos.x as usize, epri.shrpos.y as usize);
        // C `msound <= MS_ANIMAL`
        let speechless = self.mdat(mon).is_none_or(|d| d.msound.is_animal_noise());
        let in_sight = self.canseemon(&self.arena.actors[mon]) || self.cansee(altar);
        let mut idx = 0;
        for _ in 0..50 {
            idx = self.rn2((TEMPLE_MSG.len() - 1 + hallu) as u32) as usize;
            let msg = TEMPLE_MSG[idx];
            if (msg.contains('*') && speechless) || (msg.contains('#') && in_sight) {
                continue;
            }
            break; // msg is acceptable
        }
        let god = match epri.shralign {
            A_NONE => None,
            a if a > 0 => Some(Alignment::Lawful),
            0 => Some(Alignment::Neutral),
            _ => Some(Alignment::Chaotic),
        };
        let god = self.align_gname(god);
        self.hear_room(LevelSound::Temple(idx, god), events);
        true
    }

    /// `oracle_sound`'s test: the Oracle.
    fn oracle(&self, mon: ActorId) -> bool {
        self.mdat(mon).and_then(|d| d.id) == Some(M::ORACLE)
    }

    /// C `get_iter_mons(oracle_sound)`: her sounds, unless she is clearly visible.
    // C: sounds.c oracle_sound
    pub(super) fn oracle_sound(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let Some(mon) = self.get_iter_mons(Self::oracle) else {
            return false;
        };
        if self.hallucination() || !self.canseemon(&self.arena.actors[mon]) {
            let hallu = usize::from(self.hallucination());
            let i = self.rn2(3) as usize + hallu * 2;
            self.hear_room(LevelSound::Oracle(i), events);
        }
        true
    }
}
