//! The question before the hero hits a peaceful monster (uhitm.c
//! `attack_checks`, "Really attack %s?"): its state, its prompt and its
//! answer.

use nethacked_arena::{ActorId, ItemId};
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
    /// What asked.
    #[serde(default, skip_serializing_if = "Asker::is_blow")]
    pub asker: Asker,
}

/// Who attacks the monster that the question is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Asker {
    /// A blow (uhitm.c `do_attack`).
    #[default]
    Blow,
    /// A kick at this square (dokick.c).
    Kick(Coord),
    /// A pick or an axe swung to `(dx, dy)` (dig.c `use_pick_axe2`): a refusal
    /// takes the move, and a target that dodges leaves her to dig.
    Dig { tool: ItemId, way: (i32, i32) },
    /// A polearm (apply.c `use_pole`).
    Pole { pole: ItemId },
}

impl Asker {
    fn is_blow(&self) -> bool {
        *self == Asker::Blow
    }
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
        let yes = reply == Reply::Yes;
        match q.asker {
            Asker::Kick(at) if yes => {
                // C asks inside dokick, which keeps the square
                (self.kickedloc, self.moveloop.kicked_now) = (Some(at), true);
                self.kick_agreed(q.target, at, &mut events);
            }
            Asker::Blow if yes => _ = self.attack_blow(q.target, false, &mut events),
            Asker::Dig { tool, way } => {
                if yes && !self.attack_blow(q.target, false, &mut events) {
                    self.dig_where_dodged(tool, way, &mut events);
                }
            }
            Asker::Pole { pole } => {
                // the rest of use_pole and of doapply say what it takes
                self.pole_attack_agreed(pole, yes.then_some(q.target), &mut events);
                return events;
            }
            Asker::Kick(_) | Asker::Blow => {}
        }
        // do_attack's TRUE, which use_pick_axe2 answers with ECMD_TIME
        if yes || matches!(q.asker, Asker::Dig { .. }) {
            self.scheduler.hero_act(q.spent);
        }
        events
    }
}
