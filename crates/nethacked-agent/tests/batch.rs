//! Batch games of the bots and their recordings.

use std::path::{Path, PathBuf};

use nethacked_agent::arena::{AgentPolicy, RandomPolicy};
use nethacked_agent::batch::{self, GameSpec, BOTS, ENGINE};
use nethacked_agent::GameObservation;
use nethacked_data::roles::RoleId;
use nethacked_sim::{ActionAst, SimulationWorld};

fn spec(bot: &str, role: RoleId, seed: u64) -> GameSpec {
    GameSpec {
        bot: bot.into(),
        role,
        seed,
        max_turns: 150,
    }
}

fn every_bot() -> Vec<GameSpec> {
    let roles = [RoleId::Valkyrie, RoleId::Wizard];
    roles
        .iter()
        .flat_map(|&role| BOTS.map(|bot| spec(bot, role, 7)))
        .collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("batch-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_game_played_twice_gives_one_file_and_replays_to_its_footer() {
    for spec in every_bot() {
        let (text, footer) = batch::record(&spec).unwrap();
        assert_eq!(batch::record(&spec).unwrap().0, text, "{spec:?}");
        assert!(footer.panic.is_none() && footer.inputs > 0, "{footer:?}");
        assert_eq!(batch::replay(&text).unwrap(), footer, "{spec:?}");
    }
}

#[test]
fn a_recording_with_one_input_cut_out_is_refused() {
    let (text, _) = batch::record(&spec("tactical", RoleId::Valkyrie, 3)).unwrap();
    let mut lines: Vec<&str> = text.lines().collect();
    lines.remove(lines.len() / 2);
    let cut = lines.join("\n");
    let dir = scratch("cut");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cut.jsonl");
    std::fs::write(&path, cut).unwrap();
    let error = batch::replay_files(std::slice::from_ref(&path), 1)[0]
        .clone()
        .unwrap_err();
    assert!(error.starts_with(&path.display().to_string()), "{error}");
}

/// The count of the inputs is not all that guards a recording.
#[test]
fn a_recording_of_another_game_differs_in_its_footer() {
    let (text, footer) = batch::record(&spec("random", RoleId::Valkyrie, 3)).unwrap();
    let other = text.replacen("\"seed\":3", "\"seed\":4", 1);
    let error = batch::replay(&other).unwrap_err();
    assert!(error.contains("differs"), "{error} {footer:?}");
}

#[test]
fn another_engine_is_refused() {
    let (text, _) = batch::record(&spec("survival", RoleId::Wizard, 2)).unwrap();
    let old = text.replacen(ENGINE, "0.1.0 abc", 1);
    let error = batch::replay(&old).unwrap_err();
    assert!(error.contains("recorded by engine 0.1.0 abc"), "{error}");
}

#[test]
fn one_thread_and_four_write_the_same_files() {
    let specs = every_bot();
    let (one, four) = (scratch("one"), scratch("four"));
    for (threads, dir) in [(1, &one), (4, &four)] {
        for game in batch::play(&specs, threads, dir) {
            let game = game.unwrap();
            let other = one.join(game.path.file_name().unwrap());
            assert_eq!(
                std::fs::read(&game.path).unwrap(),
                std::fs::read(other).unwrap(),
                "{}",
                game.path.display()
            );
        }
    }
    let files: Vec<PathBuf> = std::fs::read_dir(&four)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(files.len(), specs.len());
    for result in batch::replay_files(&files, 4) {
        result.unwrap();
    }
}

/// Walks like the random bot and panics at its sixth command.
struct Breaks(RandomPolicy, u32);

impl AgentPolicy for Breaks {
    fn name(&self) -> &'static str {
        "Breaks"
    }

    fn decide_action(&mut self, obs: &GameObservation, world: &SimulationWorld) -> ActionAst {
        self.1 += 1;
        assert!(self.1 < 6, "the bot breaks");
        self.0.decide_action(obs, world)
    }
}

#[test]
fn a_game_that_panics_keeps_its_recording() {
    let mut bot = Breaks(RandomPolicy::new(5), 0);
    let (text, footer) = batch::record_with(&spec("breaks", RoleId::Valkyrie, 5), &mut bot);
    let panic = footer.panic.clone().unwrap();
    assert!(!panic.in_engine && panic.message == "the bot breaks");
    assert!(footer.inputs >= 5);
    assert_eq!(text.lines().count() as u64, footer.inputs + 2);
    assert_eq!(batch::replay(&text).unwrap(), footer);
}
