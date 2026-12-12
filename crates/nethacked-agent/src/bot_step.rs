//! One command of a bot (arena.rs), with the answer to what the engine asks.

use nethacked_core::Reply;
use nethacked_sim::question::QuestionKind;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};

/// Runs `action`. A bot says yes to the question it may lead to (C pickup.c
/// `lift_object`, about a heavy load) and leaves any other one.
pub(crate) fn step(world: &mut SimulationWorld, action: ActionAst) -> Vec<GameEvent> {
    let mut events = world.step_player_action(action);
    if let Some(question) = world.pending_question() {
        let reply = match question.kind {
            QuestionKind::YesNoQuit => Reply::Yes,
            QuestionKind::Text | QuestionKind::Menu => Reply::Quit,
        };
        events.extend(world.step_player_action(ActionAst::Answer(reply)));
    }
    events
}
