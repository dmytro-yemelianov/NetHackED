//! The question before the hero hits a peaceful monster (uhitm.c
//! `attack_checks`, "Really attack %s?"): its state, its prompt and its
//! answer.

use nethacked_arena::ActorId;
use nethacked_core::Reply;
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// uhitm.c `attack_checks` with `flags.confirm`: attack this peaceful
/// monster?
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttackQuestion {
    pub prompt: String,
    /// The monster she would hit.
    pub target: ActorId,
    /// The energy of the command: the blow takes it, and a refusal is free
    /// (C `context.move = 0`).
    pub spent: u32,
    /// She kicks at this square (dokick.c), and does not strike.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kick: Option<Coord>,
}

impl AttackQuestion {
    /// Yes or no (`paranoid_query` without `paranoid_confirm:hit`).
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: QuestionKind::YesNo,
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// The answer: `y` goes on with the attack, which takes the command's
    /// time; any other leaves the monster alone and takes none.
    // C: uhitm.c attack_checks, do_attack
    pub(crate) fn answer_attack(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Attack(q)) = self.pending.take() else {
            return events;
        };
        if matches!(reply, Reply::Text(_) | Reply::Picks(_)) {
            // C yn_function waits for one of its answers
            say(&mut events, &q.prompt);
            self.pending = Some(PendingQuestion::Attack(q));
            return events;
        }
        if reply == Reply::Yes {
            match q.kick {
                Some(at) => {
                    // C asks inside dokick, which keeps the square
                    (self.kickedloc, self.moveloop.kicked_now) = (Some(at), true);
                    self.kick_agreed(q.target, at, &mut events);
                }
                None => _ = self.attack_blow(q.target, false, &mut events),
            }
            self.scheduler.hero_act(q.spent);
        }
        events
    }
}
