//! Playing a game of a bot and writing its recording.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use nethacked_data::roles::RoleId;
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_sim::SimulationWorld;

use super::{footer_of, limits, message_of, pool, Footer, Header, Panic, ENGINE, FORMAT};
use crate::arena::{
    config_of, drive, ending, AgentPolicy, PetTesterTacticalPolicy, RandomPolicy, SpeedrunPolicy,
    SurvivalPolicy,
};
use crate::bot_step::Stuck;

/// The built-in bots.
pub const BOTS: [&str; 4] = ["random", "survival", "speedrun", "tactical"];

/// One game to play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameSpec {
    pub bot: String,
    pub role: RoleId,
    pub seed: u64,
    pub max_turns: u64,
}

impl GameSpec {
    fn file_name(&self) -> String {
        format!("{}-{:?}-{}.jsonl", self.bot, self.role, self.seed)
    }

    fn policy(&self) -> Result<Box<dyn AgentPolicy>, String> {
        Ok(match self.bot.as_str() {
            "random" => Box::new(RandomPolicy::new(self.seed)),
            "survival" => Box::new(SurvivalPolicy::new()),
            "speedrun" => Box::new(SpeedrunPolicy::new()),
            "tactical" => Box::new(PetTesterTacticalPolicy::new()),
            other => return Err(format!("unknown bot `{other}`: one of {BOTS:?}")),
        })
    }

    fn header(&self) -> Header {
        Header {
            format: FORMAT,
            engine: ENGINE.into(),
            ruleset: RulesetRef::vanilla(),
            bot: self.bot.clone(),
            seed: self.seed,
            character: config_of(&Ruleset::vanilla(), self.role),
            max_turns: self.max_turns,
        }
    }
}

/// Plays `spec` with its built-in bot: the recording and its footer.
pub fn record(spec: &GameSpec) -> Result<(String, Footer), String> {
    let mut policy = spec.policy()?;
    Ok(record_with(spec, policy.as_mut()))
}

/// [`record`] with a bot of the caller's; `spec.bot` is only its name. A panic
/// ends the game and is in the footer; the inputs up to it are kept.
pub fn record_with(spec: &GameSpec, policy: &mut dyn AgentPolicy) -> (String, Footer) {
    let header = spec.header();
    let limits = limits(spec.max_turns);
    let mut stuck = Stuck::recording();
    // Making the world is the engine's work too.
    stuck.tape.in_engine = true;
    let played = catch_unwind(AssertUnwindSafe(|| {
        let mut world = SimulationWorld::new_with_character_and_ruleset(
            header.seed,
            header.character.clone(),
            Ruleset::vanilla(),
            header.ruleset.clone(),
        );
        stuck.tape.in_engine = false;
        // The world outlives a panic of the bot, which only reads it.
        let played = catch_unwind(AssertUnwindSafe(|| {
            drive(&mut world, policy, limits, &mut stuck)
        }));
        (world, played)
    }));
    let sent = stuck.tape.sent;
    let footer = match played {
        Ok((world, Ok(tally))) => {
            let end = ending(&world, tally.victory, sent, limits);
            footer_of(&world, end, sent)
        }
        Ok((world, Err(e))) if !stuck.tape.in_engine => {
            let mut footer = footer_of(&world, "Panic in the bot", sent);
            footer.panic = Some(Panic {
                in_engine: false,
                message: message_of(&*e),
            });
            footer
        }
        Ok((_, Err(e))) | Err(e) => engine_panic(sent, message_of(&*e)),
    };
    (text(&header, &stuck, &footer), footer)
}

fn engine_panic(inputs: u64, message: String) -> Footer {
    Footer {
        end: "Panic in the engine".into(),
        inputs,
        panic: Some(Panic {
            in_engine: true,
            message,
        }),
        ..Footer::default()
    }
}

fn text(header: &Header, stuck: &Stuck, footer: &Footer) -> String {
    let line = |v: serde_json::Result<String>| v.expect("a recording is JSON") + "\n";
    let mut out = line(serde_json::to_string(header));
    for input in stuck.tape.record() {
        out += &line(serde_json::to_string(input));
    }
    out + &line(serde_json::to_string(footer))
}

/// A game of a batch and the file of its recording.
#[derive(Debug, Clone)]
pub struct Played {
    pub path: PathBuf,
    pub footer: Footer,
}

/// Plays `specs` on `threads` threads and writes one recording a game to `dir`.
pub fn play(specs: &[GameSpec], threads: usize, dir: &Path) -> Vec<Result<Played, String>> {
    if let Err(e) = std::fs::create_dir_all(dir) {
        return vec![Err(format!("{}: {e}", dir.display()))];
    }
    pool(specs.len(), threads, |i| {
        let (text, footer) = record(&specs[i])?;
        let path = dir.join(specs[i].file_name());
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Played { path, footer })
    })
}
