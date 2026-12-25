//! C `getpos` (getpos.c): the question for a square. The cursor loop is the
//! interface's; the engine asks with C's prompt and the caller checks the
//! square it gets.

use nethacked_core::{energy::NORMAL_SPEED, Reply};
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// Who asked for the square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PositionPurpose {
    /// teleport.c `tele` with teleport control.
    Teleport,
    /// teleport.c `dotele` without a trap: hunger follows the teleport.
    TeleportAtWill,
    /// `dotele` of a drowning hero (trap.c `drown`): if she is still in the
    /// water after it, the rest of `drown` follows.
    TeleportDrowning,
    /// `tele` of the throne at this place (sit.c `throne_sit_effect`): it may
    /// vanish after the teleport.
    TeleportFromThrone(Coord),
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
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// A square, or Escape, ends the question.
    // C: teleport.c scrolltele, dotele
    pub(super) fn answer_position(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Position(q)) = self.pending.take() else {
            return events;
        };
        match reply {
            Reply::Position(c) => self.scrolltele_to(c, &mut events),
            Reply::Quit => {} // abort
            _ => {
                say(&mut events, &q.prompt);
                self.pending = Some(PendingQuestion::Position(q));
                return events;
            }
        }
        let drowning = q.purpose == PositionPurpose::TeleportDrowning;
        let at_will = drowning || q.purpose == PositionPurpose::TeleportAtWill;
        if at_will && self.ending.game.is_none() {
            self.more_hungry(100, &mut events);
        }
        let mut spent = q.spent;
        if let PositionPurpose::TeleportFromThrone(at) = q.purpose {
            self.throne_may_vanish(at, &mut events);
            spent = NORMAL_SPEED; // dosit's ECMD_TIME, which it left to the answer
        }
        if drowning && self.ending.game.is_none() && self.is_pool(self.hero_coord()) {
            self.drown_after_teleport(&mut events);
        }
        self.scheduler.hero_act(spent);
        events
    }
}
