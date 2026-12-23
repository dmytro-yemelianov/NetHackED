//! `^O` and `#annotate`, which are not among the discrete actions: they take no
//! time, and a level's name is free text.

use nethacked_agent::{AgentSession, GameObservation};
use nethacked_core::Reply;
use nethacked_sim::{ActionAst, GameEvent};

fn lines(observation: &GameObservation) -> impl Iterator<Item = String> + '_ {
    observation.last_events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    })
}

/// The overview's lines, as the engine words them.
pub(crate) fn overview(session: &mut AgentSession) -> Result<Vec<String>, String> {
    let observation = session.step(ActionAst::Overview)?;
    Ok(lines(&observation).collect())
}

/// Asks for this level's name and answers `name`: an empty one changes
/// nothing, spaces alone take the name away. Returns the engine's question.
pub(crate) fn annotate(session: &mut AgentSession, name: &str) -> Result<String, String> {
    let observation = session.step(ActionAst::Annotate)?;
    let Some(question) = observation.question else {
        return Ok(lines(&observation).collect::<Vec<_>>().join(" "));
    };
    session.step(ActionAst::Answer(Reply::Text(name.into())))?;
    Ok(question.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_named_is_in_the_overview() {
        let mut s = AgentSession::new(1).expect("session");
        let asked = annotate(&mut s, "home").expect("annotate");
        assert_eq!(asked, "What do you want to call this dungeon level?");
        let rows = overview(&mut s).expect("overview");
        assert!(rows.iter().any(|l| l.contains("\"home\"")), "{rows:#?}");
    }
}
