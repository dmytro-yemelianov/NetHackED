//! The question the hero must answer before anything else (M4 seam, card X2).
//!
//! C asks in the middle of a command (`yn_function`, `getlin`, a menu) and
//! waits. The engine cannot wait inside a call, so a command that needs an
//! answer stores what its C loop still needs in [`PendingQuestion`] and
//! returns; [`SimulationWorld::pending`] stays set until an
//! [`nethacked_core::ActionAst::Answer`] settles it. While it is set no other
//! action takes time and the monsters do not move
//! ([`SimulationWorld::refuse_while_pending`]).
//!
//! The questions: `Lift` (K2, pickup.c `lift_object`), `Identify` (D3,
//! invent.c `identify_pack`), `Wish` (Q2, zap.c `makewish`), `Call` (D2,
//! do_name.c `docall`) and `Climb` (do.c `doup`). Each card builds its own
//! variant with the text of its own i18n line and answers it.
//!
//! A question may come after the command spent its energy. C asks before the
//! monsters move, so the energy waits in the question (`spent`) and the
//! answer spends it ([`SimulationWorld::hold_time_while_asked`]).

use nethacked_arena::ItemId;
use nethacked_core::{ActionAst, Reply};
use nethacked_data::ObjIdx;
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// One offered object of a menu question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionRow {
    /// The object offered.
    pub item: ItemId,
    /// Its inventory letter.
    pub letter: char,
    /// What the menu shows for it (`doname`).
    pub text: String,
}

/// What gave the hero a wish: where C's `makewish` returns to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WishGiver {
    /// Nothing is left to do.
    #[default]
    Other,
    /// A zapped wand (zap.c `zapnodir`, `dozap`): it is learned, and dust if
    /// this was its last charge.
    Wand(ItemId),
    /// The djinni of a rubbed lamp (apply.c `dorub`): the magic lamp is known.
    Lamp,
}

/// What C's loop still needs after an answer comes in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingQuestion {
    /// pickup.c `lift_object`: "You have ... lifting <it>.  Continue?" for
    /// `count` of the floor object `item`; `rest` is what `pickup`'s loop
    /// picks up after it, each with its count (0: all of it).
    Lift {
        item: ItemId,
        count: u32,
        prompt: String,
        #[serde(default)]
        rest: Vec<(ItemId, u32)>,
    },
    /// invent.c `identify_pack`: `remaining` objects still to identify, chosen
    /// from `rows`.
    Identify {
        remaining: u32,
        rows: Vec<QuestionRow>,
        prompt: String,
        /// C `!first`: some are identified already.
        #[serde(default)]
        next: bool,
        /// The empty choices so far; the fifth ends it.
        #[serde(default)]
        tries: u8,
        /// The energy of the command that asked.
        #[serde(default)]
        spent: u32,
    },
    /// zap.c `makewish`: the tries so far (`tries` of MAXWISHTRY), and what
    /// the command that gave the wish does after it.
    Wish {
        tries: u8,
        prompt: String,
        #[serde(default)]
        giver: WishGiver,
    },
    /// do_name.c `docall`: call the type `otyp`. The object may be used up.
    Call {
        otyp: ObjIdx,
        prompt: String,
        /// The energy of the command that asked.
        #[serde(default)]
        spent: u32,
        /// The picks of a pick up that the answer goes on with.
        #[serde(default)]
        rest: Option<Vec<(ItemId, u32)>>,
    },
    /// do.c `doup` on the first level, which a cursed potion of levitation
    /// calls (potion.c `peffect_levitation`): climb out of the dungeon?
    Climb {
        prompt: String,
        /// C `otmp->dknown`: she saw the potion, so the answer teaches its type.
        seen: bool,
        /// The energy of the command that asked.
        spent: u32,
    },
}

/// How a question is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestionKind {
    /// Yes or no (`y_n`: `yn_function` with "yn"); Escape is no.
    YesNo,
    /// Yes, no or quit (`yn_function` with "ynq").
    YesNoQuit,
    /// A line of text (`getlin`).
    Text,
    /// A menu of objects (`select_menu`).
    Menu,
}

/// What a frontend shows for the pending question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionView {
    pub text: String,
    pub kind: QuestionKind,
    /// The rows of a menu; empty for the other kinds.
    pub rows: Vec<QuestionRow>,
}

impl SimulationWorld {
    /// The question the hero must answer, if any.
    pub fn pending_question(&self) -> Option<QuestionView> {
        let (text, kind, rows) = match self.pending.as_ref()? {
            PendingQuestion::Lift { prompt, .. } => (prompt, QuestionKind::YesNoQuit, Vec::new()),
            PendingQuestion::Identify { prompt, rows, .. } => {
                (prompt, QuestionKind::Menu, rows.clone())
            }
            PendingQuestion::Wish { prompt, .. } => (prompt, QuestionKind::Text, Vec::new()),
            PendingQuestion::Call { prompt, .. } => (prompt, QuestionKind::Text, Vec::new()),
            PendingQuestion::Climb { prompt, .. } => (prompt, QuestionKind::YesNo, Vec::new()),
        };
        Some(QuestionView {
            text: text.clone(),
            kind,
            rows,
        })
    }

    /// The ordering rule of a pending question, ahead of any state change
    /// of a step. C is blocked inside the question: nothing else is read,
    /// no time passes and the monsters do not move.
    ///
    /// - A question is pending and the action is not its answer: refused, and
    ///   the question is shown again.
    /// - Nothing is pending and the action is an answer: nobody asked, and it
    ///   says nothing.
    ///
    /// `Some(events)` is the whole step; `None` lets the action run.
    pub(crate) fn refuse_while_pending(&mut self, action: &ActionAst) -> Option<Vec<GameEvent>> {
        let answer = matches!(action, ActionAst::Answer(_));
        match (self.pending_question(), answer) {
            (Some(_), true) | (None, false) => None,
            (None, true) => Some(Vec::new()),
            (Some(view), false) => {
                let events = vec![GameEvent::LogMessage { text: view.text }];
                self.record_events(&events);
                Some(events)
            }
        }
    }

    /// The time of a command that C would still be in: the energy it spent
    /// since `energy_before` goes into the question, and no turn passes.
    pub(crate) fn hold_time_while_asked(&mut self, energy_before: u32) {
        let (Some(PendingQuestion::Call { spent, .. })
        | Some(PendingQuestion::Identify { spent, .. })
        | Some(PendingQuestion::Climb { spent, .. })) = &mut self.pending
        else {
            return;
        };
        *spent += energy_before.saturating_sub(self.scheduler.hero_energy);
        self.scheduler.hero_energy = energy_before;
    }

    /// The answer to the pending question, taken by the card's own file.
    pub(crate) fn handle_answer(&mut self, reply: Reply) -> Vec<GameEvent> {
        match self.pending {
            None => Vec::new(),
            Some(PendingQuestion::Wish { .. }) => self.answer_wish(reply),
            Some(PendingQuestion::Lift { .. }) => {
                let mut events = Vec::new();
                self.answer_lift(reply, &mut events);
                events
            }
            Some(PendingQuestion::Call { .. }) => self.answer_call(reply),
            Some(PendingQuestion::Identify { .. }) => self.answer_identify(reply),
            Some(PendingQuestion::Climb { .. }) => self.answer_climb(reply),
        }
    }
}
