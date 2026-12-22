//! The engine's pending questions that a line or a menu does not answer: a
//! square (C `getpos`) and one key (C `getdir`, `getobj`); and `^T`, which the
//! command API has no `Command` for. No terminal access.

use crate::prompts::key_char;
use crossterm::event::{KeyCode, KeyEvent};
use nethacked_agent::{step_messages, AgentSession, Answer, Prompt, PromptKind};
use nethacked_core::Reply;
use nethacked_data::commands::EXT_COMMANDS;
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{ActionAst, Coord, SimulationWorld};

/// The extended command `teleport`.
pub(crate) const TELEPORT_NAME: &str = "teleport";

/// Whether `c` is C's key of `#teleport` (cmd.c `extcmdlist`).
pub(crate) fn is_teleport_key(c: char) -> bool {
    EXT_COMMANDS
        .iter()
        .any(|x| x.name == TELEPORT_NAME && x.key.map(char::from) == Some(c))
}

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

/// The pending question for a square: C's line and where the cursor starts.
// C: teleport.c scrolltele, dotele
pub(crate) fn position_question(world: &SimulationWorld) -> Option<(String, Coord)> {
    match &world.pending {
        Some(PendingQuestion::Position(q)) => Some((q.prompt.clone(), q.from)),
        _ => None,
    }
}

/// Answer the question for a square (`None`: escaped); the lines it said.
pub(crate) fn answer_position(session: &mut AgentSession, picked: Option<Coord>) -> Vec<String> {
    let reply = picked.map_or(Reply::Quit, Reply::Position);
    step(session, ActionAst::Answer(reply))
}

/// `^T`, `#teleport`: the lines it said. A question it raises stays pending.
pub(crate) fn teleport(session: &mut AgentSession) -> Vec<String> {
    step(session, ActionAst::Teleport)
}

/// One step of the engine for what no `Command` does, and its lines.
fn step(session: &mut AgentSession, action: ActionAst) -> Vec<String> {
    // `step` fails for no action: the engine refuses with a line
    if let Err(e) = session.step(action) {
        return vec![e];
    }
    let w = session.world();
    step_messages(&session.last_events, w.player_id, w.locale)
}
