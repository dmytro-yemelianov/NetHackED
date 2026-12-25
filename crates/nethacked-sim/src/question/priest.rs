//! A temple priest's question to the hero who chats with gold (priest.c `priest_talk`,
//! minion.c `bribe`'s `getlin`): its state, its prompt and its answer.

use nethacked_arena::ActorId;
use nethacked_core::Reply;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::priest::PriestAsk;
use crate::world::{say, SimulationWorld};

/// What `priest_talk` keeps across the question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriestQuestion {
    pub priest: ActorId,
    pub ask: PriestAsk,
    /// The energy of the chat, spent at the answer.
    pub spent: u32,
}

impl PriestQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.ask.prompt.clone(),
            kind: QuestionKind::Text,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// `bribe`'s question of `priest`; [`Self::answer_priest`] goes on.
    // C: minion.c bribe
    pub(crate) fn ask_offer(&mut self, priest: ActorId, ask: PriestAsk) {
        let spent = 0;
        self.pending = Some(PendingQuestion::Priest(PriestQuestion {
            priest,
            ask,
            spent,
        }));
    }

    /// The offer, then the rest of `priest_talk` and of the chat's move.
    // C: priest.c priest_talk
    pub(crate) fn answer_priest(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Priest(q)) = self.pending.take() else {
            return events;
        };
        let buf = match reply {
            Reply::Text(buf) => buf,
            Reply::Quit => "\u{1b}".into(), // getlin's Escape
            _ => {
                say(&mut events, &q.ask.prompt);
                self.pending = Some(PendingQuestion::Priest(q));
                return events;
            }
        };
        self.priest_offer(q.priest, &q.ask, &buf, &mut events);
        self.scheduler.hero_act(q.spent);
        events
    }
}
