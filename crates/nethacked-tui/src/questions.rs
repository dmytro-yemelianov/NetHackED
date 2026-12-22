//! The engine's pending questions that C answers with one key: a direction
//! (`getdir`) and a tool's letter (`getobj`). No terminal access.

use crate::prompts::key_char;
use crossterm::event::{KeyCode, KeyEvent};
use nethacked_agent::{Answer, Prompt, PromptKind};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::SimulationWorld;

/// Whether `prompt` is the engine's question that C answers with one key and no
/// Enter: a direction, or the letter of the tool for a squeaky board.
// C: cmd.c getdir; invent.c getobj (trap.c disarm_squeaky_board)
pub(crate) fn takes_one_key(world: &SimulationWorld, prompt: &Prompt) -> bool {
    prompt.id == "question:answer"
        && prompt.kind == PromptKind::Text
        && matches!(
            world.pending,
            Some(PendingQuestion::Direction(_) | PendingQuestion::Untrap(_))
        )
}

/// The answer one key press gives to such a question; `None`: no key of C's.
pub(crate) fn key_answer(key: KeyEvent) -> Option<Answer> {
    if key.code == KeyCode::Esc {
        return Some(Answer::Cancel);
    }
    key_char(key).map(|c| Answer::Text(c.to_string()))
}
