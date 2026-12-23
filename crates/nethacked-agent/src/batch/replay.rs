//! Playing a recording again, without its bot.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_sim::{GameEvent, SimulationWorld};

use super::{footer_of, limits, message_of, pool, Footer, Header, ENGINE, FORMAT};
use crate::arena::ending;
use crate::bot_step::Input;

/// The three parts of a recording.
fn parse(text: &str) -> Result<(Header, Vec<Input>, Footer), String> {
    let mut lines: Vec<&str> = text.lines().collect();
    if lines.len() < 2 {
        return Err("not a recording: it lacks its header or its footer".into());
    }
    let last = lines.pop().unwrap_or_default();
    let header: Header = serde_json::from_str(lines[0]).map_err(|e| format!("bad header: {e}"))?;
    // Before the inputs and the footer: another engine's may not even parse.
    if header.format != FORMAT {
        return Err(format!("format {} is not {FORMAT}", header.format));
    }
    if header.engine != ENGINE {
        return Err(format!(
            "recorded by engine {}, this is {ENGINE}: a changed draw changes the game, \
             so it cannot be replayed",
            header.engine
        ));
    }
    if header.ruleset != RulesetRef::vanilla() {
        return Err(format!("unknown ruleset {}", header.ruleset.id));
    }
    let inputs = lines[1..].iter().map(|l| serde_json::from_str(l));
    let inputs: Result<Vec<Input>, _> = inputs.collect();
    let inputs = inputs.map_err(|e| format!("bad input: {e}"))?;
    let footer = serde_json::from_str(last).map_err(|e| format!("bad footer: {e}"))?;
    Ok((header, inputs, footer))
}

/// Plays `text` and compares its footer with the one reached. A recorded panic
/// of the engine must come again, at the last input and with the same message.
pub fn replay(text: &str) -> Result<Footer, String> {
    replay_by(text, play_back)
}

/// [`replay`] with the engine behind `play`, which is [`play_back`].
fn replay_by(
    text: &str,
    play: impl FnOnce(&Header, Vec<Input>, &mut u64) -> (SimulationWorld, bool),
) -> Result<Footer, String> {
    let (header, inputs, recorded) = parse(text)?;
    let count = inputs.len() as u64;
    if count != recorded.inputs {
        return Err(format!(
            "it has {count} inputs, its footer counts {}",
            recorded.inputs
        ));
    }
    let engine_panicked = recorded.panic.as_ref().is_some_and(|p| p.in_engine);
    let mut given = 0;
    let played = catch_unwind(AssertUnwindSafe(|| play(&header, inputs, &mut given)));
    match played {
        Err(e) if engine_panicked && given == count => {
            let reached = message_of(&*e);
            let want = recorded.panic.as_ref().map_or("", |p| p.message.as_str());
            if reached == want {
                Ok(recorded)
            } else {
                Err(format!(
                    "another panic at input {given}: reached {reached:?}, recorded {want:?}"
                ))
            }
        }
        Err(e) => Err(format!(
            "panic at input {given} of {count}, not as recorded: {}",
            message_of(&*e)
        )),
        Ok(_) if engine_panicked => Err("the recorded panic did not happen".into()),
        Ok((world, victory)) => compare(&header, &world, victory, recorded),
    }
}

/// The world after all the inputs, and whether one of them won the game.
/// `given` counts the inputs the engine got, the one that panics too.
fn play_back(header: &Header, inputs: Vec<Input>, given: &mut u64) -> (SimulationWorld, bool) {
    let mut world = SimulationWorld::new_with_character_and_ruleset(
        header.seed,
        header.character.clone(),
        Ruleset::vanilla(),
        header.ruleset.clone(),
    );
    let mut victory = false;
    for input in inputs {
        *given += 1;
        let events = input.apply(&mut world);
        victory |= events.iter().any(|e| matches!(e, GameEvent::Victory));
    }
    (world, victory)
}

fn compare(
    header: &Header,
    world: &SimulationWorld,
    victory: bool,
    recorded: Footer,
) -> Result<Footer, String> {
    let end = ending(world, victory, recorded.inputs, limits(header.max_turns));
    let mut reached = footer_of(world, end, recorded.inputs);
    // A panic of the bot is not the engine's to reach again.
    if let Some(panic) = recorded.panic.as_ref().filter(|p| !p.in_engine) {
        if !panic.message.starts_with("in the save: ") {
            reached.end.clone_from(&recorded.end);
            reached.panic.clone_from(&recorded.panic);
        }
    }
    if reached == recorded {
        Ok(reached)
    } else {
        Err(format!(
            "the footer differs: reached {reached:?}, recorded {recorded:?}"
        ))
    }
}

/// [`replay`] of each file on `threads` threads; an error names its file.
pub fn replay_files(paths: &[PathBuf], threads: usize) -> Vec<Result<Footer, String>> {
    pool(paths.len(), threads, |i| {
        let named = |e: String| format!("{}: {e}", paths[i].display());
        let text = std::fs::read_to_string(&paths[i]).map_err(|e| named(e.to_string()))?;
        replay(&text).map_err(named)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::{record, GameSpec, Panic};
    use nethacked_data::roles::RoleId;

    /// A recording whose footer says the engine panicked with `message`.
    fn panicked(message: &str) -> String {
        let spec = GameSpec {
            bot: "random".into(),
            role: RoleId::Valkyrie,
            seed: 3,
            max_turns: 5,
        };
        let (text, mut footer) = record(&spec).unwrap();
        footer.panic = Some(Panic {
            in_engine: true,
            message: message.into(),
        });
        let (kept, _) = text.trim_end().rsplit_once('\n').unwrap();
        format!("{kept}\n{}\n", serde_json::to_string(&footer).unwrap())
    }

    #[test]
    fn a_recorded_panic_of_the_engine_must_come_with_its_message() {
        // The engine here panics at the last input.
        let play = |_: &Header, inputs: Vec<Input>, given: &mut u64| {
            *given = inputs.len() as u64;
            panic!("the reached one")
        };
        assert!(replay_by(&panicked("the reached one"), play).is_ok());
        let error = replay_by(&panicked("the recorded one"), play).unwrap_err();
        assert!(error.contains("another panic"), "{error}");
        assert!(error.contains("the recorded one") && error.contains("the reached one"));
    }
}
