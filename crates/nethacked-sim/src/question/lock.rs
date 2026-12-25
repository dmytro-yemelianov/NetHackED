//! The questions about a lock (lock.c `pick_lock`, `picklock`, `doforce`):
//! their state, their prompts and their answers.

use nethacked_arena::ItemId;
use nethacked_core::{energy::NORMAL_SPEED, Reply};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Locale};
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// lock.c: whether the hero works on this lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockQuestion {
    pub prompt: String,
    pub stage: LockStage,
    /// The energy of the move that asks (`picklock`'s).
    pub spent: u32,
    /// She walked into the locked door: C's `context.move` is off, and what
    /// she answers takes no time.
    pub moving: bool,
}

/// What the answer goes on with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LockStage {
    /// `pick_lock` over the box `b`, with the tool `pick`; `auto` for
    /// autounlock, which asks of one box only.
    Box { pick: ItemId, b: ItemId, auto: bool },
    /// `pick_lock` at the door `at`.
    Door { pick: ItemId, at: Coord },
    /// `picklock`: disarm the trap that the magic key found?
    Disarm,
    /// `doforce` over the box `b`.
    Force { b: ItemId },
}

impl LockQuestion {
    /// The tool, where `doapply` asks and not autounlock, whose words over a
    /// door are others.
    fn applied(&self, locale: Locale) -> Option<ItemId> {
        match self.stage {
            LockStage::Box { pick, auto, .. } => (!auto).then_some(pick),
            LockStage::Door { pick, .. } => [true, false]
                .iter()
                .any(|locked| self.prompt == Messages::lock_or_unlock_it(*locked, locale))
                .then_some(pick),
            LockStage::Disarm | LockStage::Force { .. } => None,
        }
    }

    /// Yes, no or quit; disarming is yes or no.
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: match self.stage {
                LockStage::Disarm => QuestionKind::YesNo,
                _ => QuestionKind::YesNoQuit,
            },
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }
}

impl SimulationWorld {
    /// Asks about a lock; [`Self::answer_lock`] goes on.
    pub(crate) fn ask_lock(&mut self, prompt: String, stage: LockStage) {
        self.pending = Some(PendingQuestion::Lock(LockQuestion {
            prompt,
            stage,
            spent: 0,
            moving: false,
        }));
    }

    /// The answer about a lock. In a pile of boxes, no goes on to the next.
    // C: lock.c pick_lock, picklock, doforce
    pub(crate) fn answer_lock(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Lock(q)) = self.pending.take() else {
            return events;
        };
        let yes = match reply {
            Reply::Yes => true,
            Reply::No | Reply::Quit => false,
            _ => {
                // C yn_function waits for one of its answers
                say(&mut events, &q.prompt);
                self.pending = Some(PendingQuestion::Lock(q));
                return events;
            }
        };
        let by_apply = q.applied(self.locale);
        let quit = reply == Reply::Quit;
        let took = match q.stage {
            LockStage::Disarm => {
                self.disarm_by_magic_key(yes, &mut events);
                self.scheduler.hero_act(q.spent);
                return events;
            }
            LockStage::Box { pick, b, auto } if yes => {
                self.pick_this_box(pick, b, auto, &mut events) != 0
            }
            LockStage::Box { pick, b, auto } if !quit && !auto => {
                self.pick_box_lock(pick, Some(b), None, &mut events) != 0
            }
            LockStage::Door { pick, at } if yes => {
                self.pick_this_door(pick, at, by_apply.is_none(), &mut events) != 0
            }
            LockStage::Force { b } if yes => {
                self.force_this_box(b, &mut events);
                true
            }
            LockStage::Force { b } if !quit => self.force_next_box(Some(b), &mut events),
            _ => false,
        };
        let spoke = match by_apply.filter(|_| self.pending.is_none()) {
            Some(pick) => self.arti_speak(pick, &mut events),
            None => false,
        };
        if (took || spoke) && !q.moving {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }
}
