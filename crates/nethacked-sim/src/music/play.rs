//! The hero plays: improvised or a tune, and what the castle's drawbridge
//! makes of the tune (music.c `do_play_instrument`).

use nethacked_arena::ItemId;
use nethacked_core::{energy::NORMAL_SPEED, Reply};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::monmove::wants::can_blow;
use crate::question::{MusicStage, PendingQuestion};
use crate::wish::text::mungspaces;
use crate::world::{say, SimulationWorld};
use crate::Attr;

/// The notes of the passtune.
const TUNE_LEN: usize = 5;

/// The instruments that need breath.
fn is_blown(kind: Option<K>) -> bool {
    matches!(
        kind,
        Some(
            K::WOODEN_FLUTE
                | K::MAGIC_FLUTE
                | K::TOOLED_HORN
                | K::FROST_HORN
                | K::FIRE_HORN
                | K::BUGLE
        )
    )
}

/// What the hero typed, as C's `buf` holds it: the notes, and all the bytes
/// up to the fifth, of which `mungspaces` leaves some behind the end.
struct Notes {
    buf: Vec<u8>,
    len: usize,
}

impl Notes {
    /// `mungspaces`, then upper case, and "H" for "B".
    // C: music.c do_play_instrument
    fn typed(line: &str) -> Self {
        let mut buf = line.as_bytes().to_vec();
        let mut notes = mungspaces(line.bytes());
        for c in &mut notes {
            *c = match c.to_ascii_uppercase() {
                b'H' => b'B',
                c => c,
            };
        }
        let len = notes.len();
        buf.resize(buf.len().max(TUNE_LEN).max(len + 1), 0);
        buf[..len].copy_from_slice(&notes);
        buf[len] = 0;
        Self { buf, len }
    }

    /// How many tumblers click and how many gears turn: a gear is a right
    /// note in its place; a tumbler a right note elsewhere, each note of the
    /// tune counted once.
    // C: music.c do_play_instrument
    fn tumblers_and_gears(&self, tune: &[u8]) -> (usize, usize) {
        let (mut tumblers, mut gears) = (0, 0);
        let mut matched = [false; TUNE_LEN];
        let right = |x: usize, y: usize| tune.get(y) == Some(&self.buf[x]);
        for x in 0..self.len.min(TUNE_LEN) {
            if right(x, x) {
                gears += 1;
                matched[x] = true;
            } else if let Some(y) =
                (0..TUNE_LEN).find(|&y| !matched[y] && right(x, y) && !right(y, y))
            {
                tumblers += 1;
                matched[y] = true;
            }
        }
        (tumblers, gears)
    }
}

impl SimulationWorld {
    /// C `do_play_instrument(instr)`: the hero plays `instr`. Whether it took
    /// her turn (C `ECMD_TIME`); not while she is asked.
    // C: music.c do_play_instrument
    pub(crate) fn do_play_instrument(
        &mut self,
        instr: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.plight.uinwater {
            say(events, Messages::cant_play_under_water(self.locale));
            return false;
        }
        let kind = self.otyp(instr);
        // C can_blow(&youmonst): not when she is being strangled
        let blows = !self.strangled() && self.youmonst_data().is_none_or(can_blow);
        if is_blown(kind) && !blows {
            let name = self.thesimpleoname(instr);
            say(events, &Messages::incapable_of_playing(&name, self.locale));
            return false;
        }
        let drum = matches!(kind, Some(K::LEATHER_DRUM | K::DRUM_OF_EARTHQUAKE));
        let transient = &self.hero.afflictions.transient;
        let impaired = transient.stunned > 0 || transient.confused > 0 || self.hallucination();
        if drum || impaired {
            return self.do_improvisation(instr, events);
        }
        self.ask_music(instr, MusicStage::Improvise);
        false
    }

    /// The answer to a question of `do_play_instrument`
    /// ([`crate::question::MusicQuestion`]); "never mind" takes no time.
    // C: music.c do_play_instrument
    pub(crate) fn answer_music(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Music(q)) = self.pending.take() else {
            return events;
        };
        let instr = q.instrument;
        let took = match (q.stage, reply) {
            (MusicStage::Improvise, Reply::Yes) => self.do_improvisation(instr, &mut events),
            (MusicStage::Improvise, Reply::No) => {
                let known = self.plight.uevent.uheard_tune == 2;
                let next = match known {
                    true => MusicStage::Passtune,
                    false => MusicStage::Tune,
                };
                self.ask_music(instr, next);
                false
            }
            (MusicStage::Passtune, Reply::Yes) => {
                let tune = self.dungeon.tune.clone();
                self.play_tune(instr, &Notes::typed(&tune), &mut events);
                true
            }
            (MusicStage::Passtune, Reply::No) => {
                self.ask_music(instr, MusicStage::Tune);
                false
            }
            (MusicStage::Tune, Reply::Text(line)) => {
                self.play_tune(instr, &Notes::typed(&line), &mut events);
                true
            }
            _ => {
                say(&mut events, Messages::never_mind(self.locale));
                false
            }
        };
        if took {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// `do_play_instrument` once it has the notes.
    // not modelled: Hero_playnotes, obj_to_instr and Soundeffect, the sound
    // library's (interface, M8)
    // C: music.c do_play_instrument
    fn play_tune(&mut self, instr: ItemId, notes: &Notes, events: &mut Vec<GameEvent>) {
        let name = self.the_xname_observe(instr);
        let line = Messages::strange_sound(&name, self.deaf(), self.locale);
        say(events, &line);
        // Check if there was the Stronghold drawbridge near and if the tune
        // conforms to what we're waiting for.
        if !self.Is_stronghold() {
            return;
        }
        self.exercise(Attr::Wis, true, events); // just for trying
        if notes.buf[..notes.len] == *self.dungeon.tune.as_bytes() {
            self.tune_moves_the_bridge(events);
        } else if !self.deaf() {
            let heard = &mut self.plight.uevent.uheard_tune;
            *heard = (*heard).max(1);
            // Okay, it wasn't the right tune, but perhaps we can give the
            // player some hints like in the Mastermind game
            if self
                .around_hero()
                .any(|c| self.find_drawbridge(c).is_some())
            {
                self.bridge_hints(notes, events);
            }
        }
    }

    /// The squares around the hero and hers, row by row.
    fn around_hero(&self) -> impl Iterator<Item = Coord> {
        let (x, y) = (self.hero_coord().x as i32, self.hero_coord().y as i32);
        (y - 1..=y + 1).flat_map(move |y| (x - 1..=x + 1).filter_map(move |x| isok(x, y)))
    }

    /// The right tune by the drawbridge opens or closes it.
    // not modelled: record_achievement(ACH_TUNE) (M8)
    // C: music.c do_play_instrument
    fn tune_moves_the_bridge(&mut self, events: &mut Vec<GameEvent>) {
        let Some(at) = self.around_hero().find_map(|c| self.find_drawbridge(c)) else {
            return;
        };
        self.plight.uevent.uheard_tune = 2; // tune now fully known
        if matches!(self.level.get_tile(at), Tile::Drawbridge { open: true, .. }) {
            self.close_drawbridge(at, events);
        } else {
            self.open_drawbridge(at, events);
        }
    }

    /// The tumblers and gears that a wrong tune moves.
    // not modelled: record_achievement(ACH_TUNE) (M8)
    // C: music.c do_play_instrument
    fn bridge_hints(&mut self, notes: &Notes, events: &mut Vec<GameEvent>) {
        let (tumblers, gears) = notes.tumblers_and_gears(self.dungeon.tune.as_bytes());
        if tumblers + gears == 0 {
            return;
        }
        if let Some(you) = self.you_hear() {
            let line = Messages::tumblers_and_gears(you, tumblers, gears, self.locale);
            say(events, &line);
        }
        // five correct notes followed by excess
        if gears == TUNE_LEN {
            self.plight.uevent.uheard_tune = 2;
        }
    }
}
