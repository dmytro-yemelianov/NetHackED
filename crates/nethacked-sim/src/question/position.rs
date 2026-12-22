//! C `getpos` (getpos.c): the question for a square. The cursor loop is the
//! interface's; the engine asks with C's prompt and the caller checks the
//! square it gets.

use nethacked_core::Reply;
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// Who asked for the square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PositionPurpose {
    /// teleport.c `tele` with teleport control.
    Teleport,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PositionQuestion {
    /// C's line before `getpos`.
    pub prompt: String,
    pub purpose: PositionPurpose,
    /// Where the cursor starts (`getpos`'s `cc` on entry).
    pub from: Coord,
    /// Energy the command spent before it asked.
    #[serde(default)]
    pub spent: u32,
}

impl PositionQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::Position,
            rows: Vec::new(),
            heads: Vec::new(),
        }
    }
}

impl SimulationWorld {
    /// A square, or Escape, ends the question.
    // not modelled: the check of the square and what follows it (E1)
    pub(super) fn answer_position(&mut self, reply: Reply) -> Vec<GameEvent> {
        if matches!(reply, Reply::Position(_) | Reply::Quit) {
            if let Some(PendingQuestion::Position(_)) = self.pending {
                self.pending = None;
            }
        }
        Vec::new()
    }
}
