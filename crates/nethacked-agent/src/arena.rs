//! Automated AI Benchmark & Evaluation Arena for NetHackED.
//!
//! Provides deterministic policy evaluation across Random, Survival Heuristic,
//! and Speedrun policies. Compiles comprehensive statistical telemetry.

use nethacked_data::roles::{CharacterConfig, RoleId};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use nethacked_data::ruleset::{Ruleset, RulesetRef};

use crate::GameObservation;

mod policies;
mod summary;
mod tactical;

pub use policies::{RandomPolicy, SpeedrunPolicy, SurvivalPolicy};
pub use summary::{summarize, ArenaSummary, BenchmarkReport, PolicyStats};
pub use tactical::PetTesterTacticalPolicy;

/// Trait implemented by autonomous game-playing policies.
pub trait AgentPolicy {
    fn name(&self) -> &'static str;
    fn decide_action(&mut self, obs: &GameObservation, world: &SimulationWorld) -> ActionAst;
}

/// Results of a single evaluation run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunResult {
    pub seed: u64,
    pub policy_name: String,
    pub role: String,
    pub turns: u64,
    pub max_depth: usize,
    pub final_hp: u32,
    pub max_hp: u32,
    pub gold: u32,
    pub monsters_slain: u32,
    pub food_eaten: u32,
    pub spells_cast: u32,
    pub victory: bool,
    pub end_reason: String,
}

/// Executes a single simulation run under the given policy and configuration using vanilla ruleset.
pub fn run_single_game<P: AgentPolicy>(
    policy: P,
    seed: u64,
    config: CharacterConfig,
    max_turns: u64,
) -> RunResult {
    run_single_game_with_ruleset(
        policy,
        seed,
        config,
        max_turns,
        Ruleset::vanilla(),
        RulesetRef::vanilla(),
    )
}

/// Why a bot's game is over, if it is.
fn over(world: &SimulationWorld) -> Option<&'static str> {
    match world.arena.actors.get(world.player_id) {
        None => Some("Player removed from arena"),
        Some(hero) if hero.is_dead => Some("Killed in dungeon"),
        Some(_) => world.game_end().map(|_| "Left the dungeon"),
    }
}

/// Executes a single simulation run under the given policy, configuration, and custom ruleset.
pub fn run_single_game_with_ruleset<P: AgentPolicy>(
    mut policy: P,
    seed: u64,
    config: CharacterConfig,
    max_turns: u64,
    ruleset: Arc<Ruleset>,
    ruleset_ref: RulesetRef,
) -> RunResult {
    let role_str = format!("{:?}", config.role);
    let mut world =
        SimulationWorld::new_with_character_and_ruleset(seed, config, ruleset, ruleset_ref);
    let mut max_depth = 1usize;
    let mut monsters_slain = 0u32;
    let mut food_eaten = 0u32;
    let mut spells_cast = 0u32;
    let mut victory = false;
    let mut end_reason = "Turn limit reached".to_string();
    let mut stuck = crate::bot_step::Stuck::default();

    while world.scheduler.turn < max_turns {
        if world.depth > max_depth {
            max_depth = world.depth;
        }

        if let Some(why) = over(&world) {
            end_reason = why.into();
            break;
        }

        // Extract observation (legacy oracle path: no owner runtime installed)
        let obs = crate::session::observe_world(&world, &[]);

        let action = policy.decide_action(&obs, &world);

        match &action {
            ActionAst::Eat(_) => food_eaten += 1,
            ActionAst::Cast { .. } => spells_cast += 1,
            _ => {}
        }

        let events = stuck.step(&mut world, action);

        for e in &events {
            match e {
                GameEvent::Victory => {
                    victory = true;
                    end_reason = "Ascended with the Amulet of Yendor!".into();
                }
                GameEvent::AttackLanded {
                    lethal: true,
                    attacker,
                    ..
                } => {
                    if *attacker == world.player_id {
                        monsters_slain += 1;
                    }
                }
                _ => {}
            }
        }

        if victory {
            break;
        }
    }

    let (final_hp, max_hp) = world
        .arena
        .actors
        .get(world.player_id)
        .map(|p| (p.hp, p.max_hp))
        .unwrap_or((0, 0));

    RunResult {
        seed,
        policy_name: policy.name().to_string(),
        role: role_str,
        turns: world.scheduler.turn,
        max_depth,
        final_hp,
        max_hp,
        gold: world.player_gold,
        monsters_slain,
        food_eaten,
        spells_cast,
        victory,
        end_reason,
    }
}

/// Detailed trajectory step recorded during policy execution for replay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrajectoryStep {
    pub turn: u64,
    pub depth: usize,
    pub player_coord: (usize, usize),
    pub player_hp: u32,
    pub player_max_hp: u32,
    pub action: String,
    pub log_summary: String,
}

/// Full game trajectory replay recording.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrajectoryRecording {
    pub policy_name: String,
    pub seed: u64,
    pub steps: Vec<TrajectoryStep>,
    pub final_score: u64,
    pub victory: bool,
    pub end_reason: String,
}

/// Runs a single game and records the complete decision trajectory for replay.
pub fn run_game_with_trajectory<P: AgentPolicy>(
    mut policy: P,
    seed: u64,
    config: CharacterConfig,
    max_turns: u64,
) -> (RunResult, TrajectoryRecording) {
    let role_str = format!("{:?}", config.role);
    let mut world = SimulationWorld::new_with_character(seed, config);
    let mut max_depth = 1usize;
    let mut monsters_slain = 0u32;
    let mut food_eaten = 0u32;
    let mut spells_cast = 0u32;
    let mut victory = false;
    let mut end_reason = "Turn limit reached".to_string();
    let mut stuck = crate::bot_step::Stuck::default();
    let mut steps = Vec::new();

    while world.scheduler.turn < max_turns {
        if world.depth > max_depth {
            max_depth = world.depth;
        }

        if let Some(why) = over(&world) {
            end_reason = why.into();
            break;
        }
        let player = world.arena.actors[world.player_id].clone();

        // Legacy oracle path: observe without installing an owner runtime.
        let obs = crate::session::observe_world(&world, &[]);

        let action = policy.decide_action(&obs, &world);

        match &action {
            ActionAst::Eat(_) => food_eaten += 1,
            ActionAst::Cast { .. } => spells_cast += 1,
            _ => {}
        }

        let action_str = format!("{action:?}");
        let events = stuck.step(&mut world, action);

        let mut log_msgs = Vec::new();
        for e in &events {
            match e {
                GameEvent::Victory => {
                    victory = true;
                    end_reason = "Ascended with the Amulet of Yendor!".into();
                }
                GameEvent::AttackLanded {
                    lethal: true,
                    attacker,
                    ..
                } => {
                    if *attacker == world.player_id {
                        monsters_slain += 1;
                    }
                }
                GameEvent::LogMessage { text } => {
                    log_msgs.push(text.clone());
                }
                _ => {}
            }
        }

        steps.push(TrajectoryStep {
            turn: world.scheduler.turn,
            depth: world.depth,
            player_coord: (player.coord.x, player.coord.y),
            player_hp: player.hp,
            player_max_hp: player.max_hp,
            action: action_str,
            log_summary: log_msgs.join("; "),
        });

        if victory {
            break;
        }
    }

    let (final_hp, max_hp) = world
        .arena
        .actors
        .get(world.player_id)
        .map(|p| (p.hp, p.max_hp))
        .unwrap_or((0, 0));

    // Tournament score formula matching Lean 4 calculateTournamentScore
    let final_score = (world.scheduler.turn * 2)
        + (max_depth as u64 * 100)
        + (monsters_slain as u64 * 50)
        + (world.player_gold as u64);

    let run_res = RunResult {
        seed,
        policy_name: policy.name().to_string(),
        role: role_str,
        turns: world.scheduler.turn,
        max_depth,
        final_hp,
        max_hp,
        gold: world.player_gold,
        monsters_slain,
        food_eaten,
        spells_cast,
        victory,
        end_reason: end_reason.clone(),
    };

    let recording = TrajectoryRecording {
        policy_name: policy.name().to_string(),
        seed,
        steps,
        final_score,
        victory,
        end_reason,
    };

    (run_res, recording)
}

/// Runs every built-in policy for one seed across the given roles using vanilla ruleset.
pub fn run_seed_games(seed: u64, roles: &[RoleId], max_turns: u64) -> Vec<RunResult> {
    run_seed_games_with_ruleset(
        seed,
        roles,
        max_turns,
        Ruleset::vanilla(),
        RulesetRef::vanilla(),
    )
}

/// Runs every built-in policy for one seed across the given roles with a custom ruleset.
pub fn run_seed_games_with_ruleset(
    seed: u64,
    roles: &[RoleId],
    max_turns: u64,
    ruleset: Arc<Ruleset>,
    ruleset_ref: RulesetRef,
) -> Vec<RunResult> {
    let mut results = Vec::new();
    for &role in roles {
        let def_align = ruleset
            .role(role)
            .map(|r| r.default_alignment)
            .unwrap_or(nethacked_types::Alignment::Neutral);
        let config = CharacterConfig {
            name: format!("{role:?}"),
            role,
            gender: nethacked_data::roles::Gender::Female,
            alignment: def_align,
            ..Default::default() // the race is Human, no pet
        };

        // 1. Random policy
        results.push(run_single_game_with_ruleset(
            RandomPolicy::new(seed),
            seed,
            config.clone(),
            max_turns,
            Arc::clone(&ruleset),
            ruleset_ref.clone(),
        ));
        // 2. Survival policy
        results.push(run_single_game_with_ruleset(
            SurvivalPolicy::new(),
            seed,
            config.clone(),
            max_turns,
            Arc::clone(&ruleset),
            ruleset_ref.clone(),
        ));
        // 3. Speedrunner policy
        results.push(run_single_game_with_ruleset(
            SpeedrunPolicy::new(),
            seed,
            config.clone(),
            max_turns,
            Arc::clone(&ruleset),
            ruleset_ref.clone(),
        ));
        // 4. PetTester Tactical policy
        results.push(run_single_game_with_ruleset(
            PetTesterTacticalPolicy::new(),
            seed,
            config,
            max_turns,
            Arc::clone(&ruleset),
            ruleset_ref.clone(),
        ));
    }
    results
}

/// Evaluates a collection of policies over multiple seeds and roles.
pub fn run_evaluation_suite(
    seeds: &[u64],
    roles: &[RoleId],
    max_turns: u64,
) -> (Vec<RunResult>, ArenaSummary) {
    let mut results = Vec::new();
    for &seed in seeds {
        results.extend(run_seed_games(seed, roles, max_turns));
    }
    let summary = summarize(&results);
    (results, summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_random_policy_execution() {
        let config = CharacterConfig::default();
        let res = run_single_game(RandomPolicy::new(123), 123, config, 50);
        assert!(res.turns > 0);
        assert_eq!(res.policy_name, "RandomBaseline");
    }

    #[test]
    fn test_survival_policy_execution() {
        let config = CharacterConfig::default();
        let res = run_single_game(SurvivalPolicy::new(), 42, config, 100);
        assert!(res.turns > 0);
        assert_eq!(res.policy_name, "SurvivalHeuristic");
    }

    #[test]
    fn test_speedrun_policy_execution() {
        let config = CharacterConfig::default();
        let res = run_single_game(SpeedrunPolicy::new(), 777, config, 100);
        assert!(res.turns > 0);
        assert_eq!(res.policy_name, "AmuletSpeedrunner");
    }

    #[test]
    fn test_pet_tester_tactical_execution() {
        let config = CharacterConfig::default();
        let res = run_single_game(PetTesterTacticalPolicy::new(), 42, config, 100);
        assert!(res.turns > 0);
        assert_eq!(res.policy_name, "PetTesterTactical");
    }

    #[test]
    fn test_trajectory_recording() {
        let config = CharacterConfig::default();
        let (res, traj) = run_game_with_trajectory(PetTesterTacticalPolicy::new(), 101, config, 50);
        assert_eq!(res.policy_name, "PetTesterTactical");
        assert_eq!(traj.policy_name, "PetTesterTactical");
        assert_eq!(traj.seed, 101);
        assert!(!traj.steps.is_empty());
        assert!(traj.final_score > 0);
    }
}
