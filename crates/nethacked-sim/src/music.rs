//! The music that wakes monsters (C music.c): a bugle wakes the soldiers.
//! The hero's instruments are not ported yet.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_data::mondata::{is_mercenary, mindless, unique_corpstat};
use nethacked_data::{ItemClass, ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_i18n::{Hearing, Messages};
use nethacked_types::Coord;

use crate::afflict::NOTELL;
use crate::events::GameEvent;
use crate::mtravel::STRAT_WAITMASK;
use crate::props::effects::dist2;
use crate::ray::c_oclass;
use crate::world::{say, SimulationWorld};

/// The kinds `doapply` sends to `do_play_instrument`; a horn of plenty is none.
// C: apply.c doapply
pub(crate) fn is_instrument(kind: K) -> bool {
    matches!(
        kind,
        K::WOODEN_FLUTE
            | K::MAGIC_FLUTE
            | K::TOOLED_HORN
            | K::FROST_HORN
            | K::FIRE_HORN
            | K::WOODEN_HARP
            | K::MAGIC_HARP
            | K::BUGLE
            | K::LEATHER_DRUM
            | K::DRUM_OF_EARTHQUAKE
    )
}

impl SimulationWorld {
    /// C `awaken_scare(mtmp, scary)`: wake `mon`, and perhaps scare it;
    /// waiting monsters only stop waiting.
    // C: music.c awaken_scare
    fn awaken_scare(&mut self, mon: ActorId, scary: bool, events: &mut Vec<GameEvent>) {
        let m = &mut self.arena.actors[mon].mon;
        (m.msleeping, m.mcanmove, m.mfrozen) = (false, true, 0);
        let mdat = self.mdat(mon).cloned();
        let unique = mdat.as_ref().is_some_and(unique_corpstat);
        let waits = self.arena.actors[mon].mon.mstrategy & STRAT_WAITMASK != 0;
        // may scare some monsters -- waiting monsters excluded
        if !unique && waits {
            self.arena.actors[mon].mon.mstrategy &= !STRAT_WAITMASK;
        } else if scary
            && !mdat.as_ref().is_some_and(mindless)
            && !self.resist(mon, c_oclass(ItemClass::Tool), 0, NOTELL, events)
            // some monsters are immune
            && self.onscary(Coord::new_unchecked(0, 0), mon)
        {
            self.monflee(mon, 0, false, true, events);
        }
    }

    /// C `awaken_soldiers(bugler)`: the soldiers of the level get ready for
    /// battle, and the monsters near the bugler, `None` for the hero, wake.
    // C: music.c awaken_soldiers
    pub(crate) fn awaken_soldiers(&mut self, bugler: Option<ActorId>, events: &mut Vec<GameEvent>) {
        // distance of affected non-soldier monsters to bugler
        let level = match bugler {
            None => self.hero_level() as i64,
            Some(b) => self.mdat(b).map_or(0, |d| i64::from(d.level)),
        };
        let distance = level * 30;
        let from = bugler.map_or(self.hero_coord(), |b| self.arena.actors[b].coord);
        for mon in self.fmon() {
            if self.deadmonster(mon) {
                continue;
            }
            let Some(mdat) = self.mdat(mon).cloned() else {
                continue;
            };
            if is_mercenary(&mdat) && mdat.id != Some(Pm::GUARD) {
                self.ready_for_battle(mon, events);
            } else {
                let distm = dist2(from, self.arena.actors[mon].coord);
                if distm < distance {
                    self.awaken_scare(mon, distm < distance / 3, events);
                }
            }
        }
    }

    /// `awaken_soldiers`'s mercenary (music.c:177-186).
    // C: music.c awaken_soldiers
    fn ready_for_battle(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let rec = &mut self.arena.actors[mon];
        if !rec.is_tame {
            rec.is_peaceful = false;
        }
        let m = &mut rec.mon;
        (m.msleeping, m.mfrozen, m.mcanmove) = (false, 0, true);
        m.mstrategy &= !STRAT_WAITMASK;
        if self.canseemon(&self.arena.actors[mon]) {
            let view = self.monster_view(mon);
            say(events, &Messages::ready_for_battle(&view, self.locale));
        } else if !self.deaf() {
            // a Norep of a literal "You hear" (music.c:183): no dream form
            let line = Messages::you_hear_battle_gear(Hearing::Plainly, self.locale);
            self.norep(events, &line);
        }
    }
}

impl SimulationWorld {
    /// The hero plays `instr`. Whether it took her turn (C `ECMD_TIME`); not
    /// while she is asked.
    // not ported: do_play_instrument (U1)
    // C: music.c do_play_instrument
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn do_play_instrument(
        &mut self,
        instr: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("do_play_instrument");
        let _ = (instr, events);
        false
    }

    /// The hero's ray of `typ` with `nd` dice, from where she stands.
    // not ported: ubuzz (U1)
    // C: zap.c ubuzz
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn ubuzz(&mut self, typ: i32, nd: i32, events: &mut Vec<GameEvent>) {
        self.entered_stub("ubuzz");
        let _ = (typ, nd, events);
    }

    /// The answer to a question of `do_play_instrument`
    /// ([`crate::question::MusicQuestion`]); nothing asks one yet.
    // not ported: do_play_instrument's answers (U1)
    // C: music.c do_play_instrument
    pub(crate) fn answer_music(&mut self, reply: Reply) -> Vec<GameEvent> {
        let _ = reply;
        self.pending = None;
        Vec::new()
    }
}
