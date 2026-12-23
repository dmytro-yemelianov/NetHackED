//! The question whether to attach candles to the Candelabrum (apply.c
//! `use_candle`): its state and who asks. `identify/by_apply.rs` takes the
//! answer.

use nethacked_arena::ItemId;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::world::SimulationWorld;

/// apply.c `use_candle`: the candle, the Candelabrum and the question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandleQuestion {
    pub candle: ItemId,
    pub candelabrum: ItemId,
    pub prompt: String,
}

impl CandleQuestion {
    /// Yes or no (`y_n`).
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::YesNo,
            rows: Vec::new(),
            heads: Vec::new(),
        }
    }
}

impl SimulationWorld {
    /// Asks "Attach ... to ...?" about `candle` and `candelabrum`; the caller
    /// builds `prompt`.
    // C: apply.c use_candle
    #[allow(dead_code)] // no caller until use_candle is ported
    pub(crate) fn ask_candle(&mut self, candle: ItemId, candelabrum: ItemId, prompt: String) {
        self.pending = Some(PendingQuestion::Candle(CandleQuestion {
            candle,
            candelabrum,
            prompt,
        }));
    }
}
