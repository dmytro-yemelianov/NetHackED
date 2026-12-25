//! The text actions, which are not among the discrete ones: casting, prayer,
//! engraving with an item and whatever else asks a question, and its answer.

use nethacked_agent::commands::ActionArgs;
use nethacked_agent::AgentSession;
use nethacked_sim::GameEvent;

/// The lines the engine said, and the question it now waits on as JSON.
pub(crate) type Said = (Vec<String>, Option<String>);

/// Does the text action `name`, as MCP and JSON-RPC do.
pub(crate) fn act(
    session: &mut AgentSession,
    name: &str,
    args: &ActionArgs,
) -> Result<Said, String> {
    let observation = session.step_named(name, args)?;
    let lines = observation.last_events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    });
    let question = observation.question.as_deref();
    let question = question.map(serde_json::to_string).transpose();
    Ok((lines.collect(), question.map_err(|e| e.to_string())?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_asked_and_answered() {
        let mut s = AgentSession::new(1).expect("session");
        let (_, asked) = act(&mut s, "annotate", &ActionArgs::default()).expect("annotate");
        let asked = asked.expect("a question");
        assert!(asked.contains("call this dungeon level?"), "{asked}");
        let name = ActionArgs {
            text: Some("home".into()),
            ..ActionArgs::default()
        };
        let (_, open) = act(&mut s, "answer", &name).expect("answer");
        assert!(open.is_none(), "{open:?}");
    }
}
