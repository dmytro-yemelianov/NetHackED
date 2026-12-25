//! The question before the hero walks into a cloud she sees or onto a trap
//! she knows (hack.c `avoid_trap_andor_region`, "Really step into that
//! pit?"): its state, its prompt and its answer.

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::run::UDir;
use crate::world::{say, SimulationWorld};

/// What the question is about: C asks of the cloud first, then of a trap in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrapStage {
    Region,
    Trap,
}

/// hack.c `avoid_trap_andor_region`: walk on?
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrapQuestion {
    pub prompt: String,
    /// The square she steps onto, next to hers.
    pub at: Coord,
    pub stage: TrapStage,
    /// C `gl.last_str_turn` of the run that asks, which goes on after a yes.
    pub last_str_turn: i32,
}

impl TrapQuestion {
    /// Yes or no (`paranoid_query` without `paranoid_confirm:Confirm`).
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
    /// The hero's step waits for the answer to the question of this file.
    pub(crate) fn step_asks(&self) -> bool {
        matches!(self.pending, Some(PendingQuestion::Trap(_)))
    }

    /// The way of the step that waits for its answer (C `u.dx`, `u.dy`), so
    /// that the run it belongs to goes on after it.
    pub(crate) fn asked_way(&self) -> Option<UDir> {
        let Some(PendingQuestion::Trap(q)) = &self.pending else {
            return None;
        };
        Some(UDir {
            last_str_turn: q.last_str_turn,
            ..UDir::between(self.hero_coord(), q.at)
        })
    }

    /// The step asks: the run's `last_str_turn` waits with the question.
    pub(crate) fn keep_for_answer(&mut self, u: &UDir) {
        if let Some(PendingQuestion::Trap(q)) = &mut self.pending {
            q.last_str_turn = u.last_str_turn;
        }
    }

    /// The answer: `y` goes on with the step (a trap in the cloud asks
    /// again), any other ends the run and takes no time. Then the end of
    /// `domove`.
    // C: hack.c avoid_trap_andor_region, domove_core, domove
    pub(crate) fn answer_trap(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let way = self.asked_way();
        let (Some(u), Some(PendingQuestion::Trap(q))) = (way, self.pending.take()) else {
            return events;
        };
        if matches!(reply, Reply::Text(_) | Reply::Picks(_)) {
            // C yn_function waits for one of its answers
            say(&mut events, &q.prompt);
            self.pending = Some(PendingQuestion::Trap(q));
            return events;
        }
        let from = self.hero_coord();
        if reply != Reply::Yes {
            self.nomul();
        } else if q.stage == TrapStage::Trap
            || !self.avoid_trap_andor_region(q.at, true, &mut events)
        {
            let step = self.domove_goes_on(from, q.at, NORMAL_SPEED);
            events.extend(step);
        }
        self.domove_ends(from, &u, &mut events);
        events
    }
}
