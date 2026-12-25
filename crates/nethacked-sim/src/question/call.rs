//! The question that calls a type (do_name.c `docall`): its state, its prompt
//! and its answer.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::ObjIdx;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// do_name.c `docall`: call the type `otyp`. The object may be used up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallQuestion {
    pub otyp: ObjIdx,
    pub prompt: String,
    /// The energy of the command that asked.
    #[serde(default)]
    pub spent: u32,
    /// The picks of a pick up that the answer goes on with.
    #[serde(default)]
    pub rest: Option<Vec<(ItemId, u32)>>,
}

impl CallQuestion {
    /// A line of text.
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
    /// The answer to `trycall`'s question. An empty line and Escape leave the
    /// type as it is; the command that asked ends now and takes its time.
    pub(crate) fn answer_call(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if let Some(PendingQuestion::Call(CallQuestion {
            otyp, spent, rest, ..
        })) = self.pending.take()
        {
            match reply {
                Reply::Text(line) if !line.is_empty() && !line.starts_with('\x1b') => {
                    self.docall_type(otyp, &line);
                }
                _ => {}
            }
            match rest {
                Some(rest) => self.menu_pickup(rest, &mut events),
                None => self.scheduler.hero_act(spent),
            }
        }
        events
    }
}
