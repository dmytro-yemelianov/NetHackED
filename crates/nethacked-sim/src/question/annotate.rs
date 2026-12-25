//! The question for the name of a level (dungeon.c `query_annotation`): its
//! state, its prompt and its answer. It takes no time.

use nethacked_arena::DLevel;
use nethacked_core::Reply;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// dungeon.c `query_annotation`: what does she call this level?
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotateQuestion {
    pub prompt: String,
    pub lev: DLevel,
}

impl AnnotateQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::Text,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// The answer: the name the player typed, or none for Escape.
    // C: dungeon.c query_annotation
    pub(crate) fn answer_annotate(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Annotate(q)) = self.pending.take() else {
            return events;
        };
        match reply {
            Reply::Text(line) => self.annotate_level(q.lev, &line),
            Reply::Quit | Reply::No => {}
            _ => {
                // C getlin waits for a line
                say(&mut events, &q.prompt);
                self.pending = Some(PendingQuestion::Annotate(q));
            }
        }
        events
    }
}
