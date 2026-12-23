//! The questions of an instrument (music.c `do_play_instrument`): their state,
//! their prompts and who asks. `music.rs` takes the answers.

use nethacked_arena::ItemId;
use nethacked_i18n::Messages;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::world::SimulationWorld;

/// Which of the three questions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicStage {
    /// "Improvise?" (yes, no or quit).
    Improvise,
    /// "Play the passtune?" (yes, no or quit).
    Passtune,
    /// The five notes, typed.
    Tune,
}

/// music.c `do_play_instrument`: the instrument and what it waits for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicQuestion {
    pub instrument: ItemId,
    pub stage: MusicStage,
    pub prompt: String,
}

impl MusicQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: match self.stage {
                MusicStage::Improvise | MusicStage::Passtune => QuestionKind::YesNoQuit,
                MusicStage::Tune => QuestionKind::Text,
            },
            rows: Vec::new(),
            heads: Vec::new(),
        }
    }
}

impl SimulationWorld {
    /// Asks `stage`'s question about `instrument`.
    // C: music.c do_play_instrument
    #[allow(dead_code)] // no caller until do_play_instrument is ported
    pub(crate) fn ask_music(&mut self, instrument: ItemId, stage: MusicStage) {
        let prompt = match stage {
            MusicStage::Improvise => Messages::improvise(self.locale),
            MusicStage::Passtune => Messages::play_the_passtune(self.locale),
            MusicStage::Tune => Messages::what_tune(self.locale),
        };
        self.pending = Some(PendingQuestion::Music(MusicQuestion {
            instrument,
            stage,
            prompt: prompt.into(),
        }));
    }
}
