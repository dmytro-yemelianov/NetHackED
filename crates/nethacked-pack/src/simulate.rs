//! Simulation benchmark comparing rule packs against vanilla NetHack gameplay.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use nethacked_agent::batch::{default_threads, pool};
use nethacked_agent::{run_seed_games_with_ruleset, RunResult};
use nethacked_data::roles::RoleId;
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use serde::{Deserialize, Serialize};

/// Performance and survival telemetry for a character role.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoleStats {
    pub role: String,
    pub games: usize,
    pub deaths: usize,
    pub total_depth: usize,
    pub total_turns: u64,
    pub panics: usize,
}

impl RoleStats {
    pub fn mean_depth(&self) -> f64 {
        if self.games == 0 {
            0.0
        } else {
            self.total_depth as f64 / self.games as f64
        }
    }

    pub fn mean_turns(&self) -> f64 {
        if self.games == 0 {
            0.0
        } else {
            self.total_turns as f64 / self.games as f64
        }
    }
}

/// Comprehensive comparative report across seeds and roles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationReport {
    pub seeds: u64,
    pub turns_per_game: u64,
    pub pack_stats: Vec<RoleStats>,
    pub vanilla_stats: Vec<RoleStats>,
    pub total_panics: usize,
}

/// The games of one seed and role under one ruleset; `None` if one panicked.
fn games_of(
    seed: u64,
    role: RoleId,
    turns: u64,
    rs: &Arc<Ruleset>,
    rref: &RulesetRef,
) -> Option<Vec<RunResult>> {
    catch_unwind(AssertUnwindSafe(|| {
        run_seed_games_with_ruleset(seed, &[role], turns, Arc::clone(rs), rref.clone())
    }))
    .ok()
}

impl RoleStats {
    fn add(&mut self, runs: Option<Vec<RunResult>>) {
        let Some(runs) = runs else {
            self.panics += 1;
            return;
        };
        for run in runs {
            self.games += 1;
            if run.end_reason == "Killed in dungeon" {
                self.deaths += 1;
            }
            self.total_depth += run.max_depth;
            self.total_turns += run.turns;
        }
    }
}

fn empty_stats(roles: &[RoleId]) -> Vec<RoleStats> {
    roles
        .iter()
        .map(|r| RoleStats {
            role: format!("{r:?}"),
            ..Default::default()
        })
        .collect()
}

/// Executes parallel simulation sweeps across seeds and roles for both pack and vanilla.
pub fn run_simulation(
    pack_rs: Arc<Ruleset>,
    pack_ref: RulesetRef,
    seeds: u64,
    turns: u64,
) -> SimulationReport {
    let vanilla_rs = Ruleset::vanilla();
    let vanilla_ref = RulesetRef::vanilla();
    let roles: Vec<RoleId> = pack_rs.roles.iter().map(|r| r.id).collect();
    let games: Vec<(u64, usize)> = (1..=seeds)
        .flat_map(|seed| (0..roles.len()).map(move |i| (seed, i)))
        .collect();
    let played = pool(games.len(), default_threads(), |n| {
        let (seed, i) = games[n];
        let pack = games_of(seed, roles[i], turns, &pack_rs, &pack_ref);
        let vanilla = games_of(seed, roles[i], turns, &vanilla_rs, &vanilla_ref);
        (pack, vanilla)
    });

    let mut pack_stats = empty_stats(&roles);
    let mut vanilla_stats = empty_stats(&roles);
    for ((_, i), (pack, vanilla)) in games.into_iter().zip(played) {
        pack_stats[i].add(pack);
        vanilla_stats[i].add(vanilla);
    }
    let total_panics = pack_stats.iter().chain(&vanilla_stats).map(|s| s.panics);
    let total_panics = total_panics.sum();

    SimulationReport {
        seeds,
        turns_per_game: turns,
        pack_stats,
        vanilla_stats,
        total_panics,
    }
}
