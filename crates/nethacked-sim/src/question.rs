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
//! The four variants are the questions of wave 2: `Lift` (K2, pickup.c
//! `lift_object`), `Identify` (D3, invent.c `identify_pack`), `Wish` (Q2,
//! zap.c `makewish`) and `Call` (D2, do_name.c `docall`). Each card builds its
//! own variant with the text of its own i18n line and answers it; until then
//! an answer gets the not-yet line.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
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

/// What C's loop still needs after an answer comes in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingQuestion {
    /// pickup.c `lift_object`: "You have ... lifting <it>.  Continue?" for
    /// `count` of the floor object `item`.
    Lift {
        item: ItemId,
        count: u32,
        prompt: String,
    },
    /// invent.c `identify_pack`: `remaining` objects still to identify, chosen
    /// from `rows`.
    Identify {
        remaining: u32,
        rows: Vec<QuestionRow>,
        prompt: String,
    },
    /// zap.c `makewish`: the tries so far (`tries` of MAXWISHTRY).
    Wish { tries: u8, prompt: String },
    /// do_name.c `docall`: name the type of `item`.
    Call { item: ItemId, prompt: String },
}

/// How a question is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestionKind {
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
        };
        Some(QuestionView {
            text: text.clone(),
            kind,
            rows,
        })
    }

    /// The answer to the pending question. Nothing pending: the hero is not
    /// being asked, and no time passes. The four arms say so until their
    /// cards (K2, D3, Q2, D2) fill them.
    pub(crate) fn handle_answer(&mut self, _reply: Reply) -> Vec<GameEvent> {
        let not_yet = || GameEvent::LogMessage {
            text: nethacked_i18n::Messages::not_yet(self.locale).into(),
        };
        match self.pending {
            None => vec![not_yet()],
            Some(PendingQuestion::Lift { .. })
            | Some(PendingQuestion::Identify { .. })
            | Some(PendingQuestion::Wish { .. })
            | Some(PendingQuestion::Call { .. }) => vec![not_yet()],
        }
    }
}
