//! The questions of a teleport (C teleport.c `dotele`, `level_tele`): whether
//! to use the trap underfoot, and the level to go to.

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use serde::{Deserialize, Serialize};

use super::{PendingQuestion, QuestionKind, QuestionView};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// Which question is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TeleportStage {
    /// `y_n("There is a level teleporter here. Trigger it?")`.
    Trigger,
    /// `y_n("Jump in?")` of a vault teleporter.
    JumpIn,
    /// `getlin("To what level do you want to teleport?")`; `trycnt` counts
    /// from 1.
    Level { trycnt: u32 },
    /// `ynq("Go to Nowhere.  Are you sure?")`.
    Nowhere,
}

/// What C's caller of `level_tele` does once it returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TeleportAfter {
    Nothing,
    /// The end of `level_tele_trap`.
    Trap,
    /// read.c `seffect_teleportation`: the scroll's type becomes known.
    Scroll,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeleportQuestion {
    pub prompt: String,
    pub stage: TeleportStage,
    pub after: TeleportAfter,
    /// Energy the command spent before it asked.
    #[serde(default)]
    pub spent: u32,
}

impl TeleportQuestion {
    pub(super) fn view(&self) -> QuestionView {
        QuestionView {
            text: self.prompt.clone(),
            kind: match self.stage {
                TeleportStage::Trigger | TeleportStage::JumpIn => QuestionKind::YesNo,
                TeleportStage::Level { .. } => QuestionKind::Text,
                TeleportStage::Nowhere => QuestionKind::YesNoQuit,
            },
            rows: Vec::new(),
            heads: Vec::new(),
            browse: None,
        }
    }

    /// Whether C's prompt takes such an answer.
    fn takes(&self, reply: &Reply) -> bool {
        match self.stage {
            TeleportStage::Level { .. } => matches!(reply, Reply::Text(_) | Reply::Quit),
            _ => matches!(reply, Reply::Yes | Reply::No | Reply::Quit),
        }
    }
}

impl SimulationWorld {
    /// Asks the question of `stage`; false when another one is open, which
    /// leaves this one as if it had been escaped.
    // not modelled: a second question while the hero has not answered the
    // first (interface, M8)
    pub(crate) fn ask_teleport(&mut self, stage: TeleportStage, after: TeleportAfter) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let loc = self.locale;
        let prompt = match stage {
            TeleportStage::Trigger => Messages::trigger_level_teleporter(loc),
            TeleportStage::JumpIn => Messages::jump_in(loc),
            TeleportStage::Level { trycnt } => Messages::to_what_level(trycnt > 1, loc),
            TeleportStage::Nowhere => Messages::go_to_nowhere(loc),
        };
        self.pending = Some(PendingQuestion::Teleport(TeleportQuestion {
            prompt: prompt.into(),
            stage,
            after,
            spent: 0,
        }));
        true
    }

    /// The answer to a teleport's question: the rest of the command, then
    /// what its caller does after it, unless another question is open.
    // C: teleport.c dotele, level_tele
    pub(super) fn answer_teleport(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Teleport(q)) = self.pending.take() else {
            return events;
        };
        if !q.takes(&reply) {
            say(&mut events, &q.prompt);
            self.pending = Some(PendingQuestion::Teleport(q));
            return events;
        }
        let yes = reply == Reply::Yes;
        let mut took = 0;
        match q.stage {
            TeleportStage::Trigger => took = self.dotele_trigger(yes, &mut events),
            TeleportStage::JumpIn => took = self.dotele_jump_in(yes, &mut events),
            TeleportStage::Level { trycnt } => {
                let buf = match &reply {
                    Reply::Text(buf) => Some(buf.as_str()),
                    _ => None,
                };
                if let Some(next) = self.level_tele_answer(buf, trycnt, &mut events) {
                    self.ask_teleport(next, q.after);
                }
            }
            TeleportStage::Nowhere if yes => self.level_tele_nowhere(&mut events),
            TeleportStage::Nowhere => {}
        }
        if self.pending.is_none() && self.ending.game.is_none() {
            match q.after {
                TeleportAfter::Nothing => {}
                TeleportAfter::Trap => self.level_tele_trap_ends(&mut events),
                TeleportAfter::Scroll => {
                    self.learnscrolltyp(K::SCR_TELEPORTATION);
                }
            }
        }
        let command = if took != 0 { NORMAL_SPEED } else { 0 };
        self.scheduler.hero_act(q.spent + command);
        events
    }
}
