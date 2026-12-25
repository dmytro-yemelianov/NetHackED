//! The questions of `#untrap` (trap.c `untrap`, `untrap_box`,
//! `disarm_squeaky_board`): their state, their prompts and their answers.

use nethacked_arena::ItemId;
use nethacked_core::{energy::NORMAL_SPEED, Reply};
use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use super::getobj::{Chosen, Getobj};
use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::untrap::GetobjOk;
use crate::world::{say, SimulationWorld};

/// trap.c: what the hero takes apart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UntrapQuestion {
    pub prompt: String,
    pub stage: UntrapStage,
    /// C `untrap`'s `force`, which it keeps across its questions.
    pub force: bool,
    /// The artifact whose power asks: she who changes her mind is not charged
    /// for it.
    pub invoked: Option<ItemId>,
    /// The energy of the move that asks.
    pub spent: u32,
}

/// What the answer goes on with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UntrapStage {
    /// `untrap`: the trap at `at`, where boxes lie too?
    Floor { at: Coord },
    /// `untrap`: this box?
    Box { b: ItemId, at: Coord },
    /// `untrap_box`: disarm the trap she found?
    DisarmBox { b: ItemId },
    /// `untrap`: disarm the trap on the door at `at`?
    Door { at: Coord },
    /// `disarm_squeaky_board`'s getobj, an inventory letter as text.
    Tool { at: Coord },
}

/// C `getobj("untrap with", unsqueak_ok, GETOBJ_PROMPT)`.
pub(crate) const UNSQUEAK: Getobj = Getobj {
    word: "untrap with",
    ok: SimulationWorld::unsqueak_ok,
    gold: GetobjOk::Exclude,
    hands: GetobjOk::Exclude,
    allowcnt: false,
};

impl UntrapQuestion {
    /// Yes, no or quit, or the letter of an object.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: match self.stage {
                UntrapStage::Tool { .. } => QuestionKind::Text,
                _ => QuestionKind::YesNoQuit,
            },
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// Asks about a trap; [`Self::answer_untrap`] goes on.
    pub(crate) fn ask_untrap(&mut self, prompt: String, stage: UntrapStage, force: bool) {
        self.pending = Some(PendingQuestion::Untrap(UntrapQuestion {
            prompt,
            stage,
            force,
            invoked: None,
            spent: 0,
        }));
    }

    /// Whether `#untrap` waits for an answer.
    pub(crate) fn asks_to_untrap(&self) -> bool {
        matches!(self.pending, Some(PendingQuestion::Untrap(_)))
    }

    /// The question that waits, if one does, is of the invoked artifact `obj`.
    // C: artifact.c invoke_untrap
    pub(crate) fn untrap_is_invoked(&mut self, obj: ItemId) {
        if let Some(PendingQuestion::Untrap(q)) = &mut self.pending {
            q.invoked = Some(obj);
        }
    }

    /// The answer about a trap. In a pile of boxes, no goes on to the next.
    // C: trap.c untrap, untrap_box, disarm_squeaky_board; artifact.c invoke_untrap
    pub(crate) fn answer_untrap(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Untrap(q)) = self.pending.take() else {
            return events;
        };
        let invoked = q.invoked;
        let took = match (q.stage.clone(), reply) {
            (UntrapStage::Tool { at }, reply) => self.answer_board_tool(at, q, reply, &mut events),
            (stage, reply @ (Reply::Yes | Reply::No | Reply::Quit)) => {
                self.answer_untrap_ynq(stage, q.force, reply, &mut events)
            }
            _ => {
                // C yn_function waits for one of its answers
                say(&mut events, &q.prompt);
                self.pending = Some(PendingQuestion::Untrap(q));
                0
            }
        };
        match (invoked, self.asks_to_untrap()) {
            (Some(obj), true) => self.untrap_is_invoked(obj),
            (Some(obj), false) if took == 0 => self.set_invoke_age(obj, 0),
            _ => {}
        }
        if took != 0 && !self.asks_to_untrap() {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// Yes, no or quit; whether it takes time.
    // C: trap.c untrap, untrap_box
    fn answer_untrap_ynq(
        &mut self,
        stage: UntrapStage,
        force: bool,
        reply: Reply,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let (yes, quit) = (reply == Reply::Yes, reply == Reply::Quit);
        match stage {
            UntrapStage::Floor { .. } | UntrapStage::Box { .. } if quit => 0,
            UntrapStage::Floor { at } => match self.seen_trap(at).filter(|_| yes) {
                Some(ttyp) => self.untrap_floor(at, ttyp, force, events),
                None => self.untrap_next_box(at, None, force, events),
            },
            UntrapStage::Box { b, at } if !yes => self.untrap_next_box(at, Some(b), force, events),
            UntrapStage::Box { b, .. } => {
                match self.untrap_knows_trap(b) {
                    true => self.disarm_box(b, force, events),
                    false => self.untrap_box(b, force, events),
                }
                1 // even for 'no' at "Disarm it?" prompt
            }
            UntrapStage::DisarmBox { b } => {
                if yes {
                    self.disarm_box(b, force, events);
                }
                1
            }
            UntrapStage::Door { at } => {
                if yes {
                    self.disarm_door(at, force, events);
                }
                1
            }
            UntrapStage::Tool { .. } => 0,
        }
    }

    /// getobj's answer: the letter of what she quiets the board with. A
    /// letter she has not is asked again.
    // C: trap.c disarm_squeaky_board
    fn answer_board_tool(
        &mut self,
        at: Coord,
        q: UntrapQuestion,
        reply: Reply,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        match self.getobj_answer(&UNSQUEAK, &reply, events) {
            Chosen::Object(obj) => self.disarm_squeaky_board(at, obj, events),
            Chosen::Again => {
                self.pending = Some(PendingQuestion::Untrap(q));
                0
            }
            Chosen::Hands | Chosen::Gold | Chosen::Nothing => 0,
        }
    }
}
