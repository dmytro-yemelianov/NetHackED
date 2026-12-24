//! The hero improvises (music.c `do_improvisation`): what is common to all
//! instruments. `instruments.rs` has each one's effect.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{Messages, PlayMode, Sense};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C's `notes` of `improvised_notes`.
const NOTES: [char; 7] = ['A', 'B', 'C', 'D', 'E', 'F', 'G'];
/// C `SIZE(svc.context.jingle) - 1`.
const JINGLE: u32 = 5;

/// One improvisation.
#[derive(Debug, Clone, Copy)]
pub(super) struct Improvised {
    pub instr: ItemId,
    /// C `itmp.otyp`: the ordinary counterpart when it has no magic to give.
    pub kind: K,
    /// It is the counterpart of a magic instrument.
    pub mundane: bool,
    /// She is neither stunned nor confused.
    pub do_spec: bool,
    /// C `same_old_song`.
    pub same: bool,
}

impl SimulationWorld {
    /// C `do_improvisation(instr)`: whether it took time; not while a horn
    /// waits for its direction ([`Self::horn_aimed`]).
    // not modelled: Hero_playnotes and obj_to_instr, the sound library's
    // (interface, M8)
    // C: music.c do_improvisation
    pub(super) fn do_improvisation(&mut self, instr: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let Some(mut kind) = self.otyp(instr) else {
            return false;
        };
        let transient = &self.hero.afflictions.transient;
        let do_spec = transient.stunned == 0 && transient.confused == 0;
        let mut mundane = false;
        // if won't yield special effect, make sound of mundane counterpart
        if !do_spec || self.arena.items[instr].enchantment <= 0 {
            while self.ruleset.items[usize::from(kind.0)].oc_magic {
                kind = K(kind.0 - 1);
                mundane = true;
            }
        }
        let mode = self.play_mode();
        let yname = match mode {
            PlayMode::Normal => self.yname_observe(instr),
            _ => String::new(),
        };
        let feels = self.deaf().then(|| self.you_feel());
        let line = Messages::starts_playing(mode, &yname, feels, self.locale);
        say(events, &line);
        let same = self.improvised_notes();
        let play = Improvised {
            instr,
            kind,
            mundane,
            do_spec,
            same,
        };
        self.plays(play, events)
    }

    /// The opening of C `You_feel`.
    pub(super) fn you_feel(&self) -> &'static str {
        Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale)
    }

    /// The state she plays in; of several, one or all show.
    // C: music.c do_improvisation
    fn play_mode(&mut self) -> PlayMode {
        let transient = &self.hero.afflictions.transient;
        let (stunned, confused) = (transient.stunned > 0, transient.confused > 0);
        let hallu = self.hallucination();
        // for multiple impairments, don't always give the generic message
        if self.rn2(2) == 0 {
            if hallu {
                return PlayMode::Hallu;
            }
            if stunned && confused {
                return match self.rn2(2) {
                    0 => PlayMode::Stunned,
                    _ => PlayMode::Confused,
                };
            }
        }
        match (stunned, confused, hallu) {
            (false, false, false) => PlayMode::Normal,
            (true, false, false) => PlayMode::Stunned,
            (false, true, false) => PlayMode::Confused,
            (false, false, true) => PlayMode::Hallu,
            _ => PlayMode::Several,
        }
    }

    /// C `improvised_notes(same_as_last_time)`: new notes, unless she is
    /// Unchanging and has some; whether they are the old ones.
    // C: music.c improvised_notes
    fn improvised_notes(&mut self) -> bool {
        // You can change your tune, usually
        if self.unchanging() && !self.carry.jingle.is_empty() {
            return true;
        }
        let notecount = self.rnd(JINGLE);
        self.carry.jingle = (0..notecount)
            .map(|_| NOTES[self.rn2(NOTES.len() as u32) as usize])
            .collect();
        false
    }
}
