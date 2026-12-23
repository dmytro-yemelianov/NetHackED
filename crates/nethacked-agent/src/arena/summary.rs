//! The statistics of a set of runs.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::RunResult;

/// Aggregate performance statistics for a specific policy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyStats {
    pub runs: usize,
    pub victories: usize,
    pub win_rate_pct: f64,
    pub mean_turns: f64,
    pub mean_max_depth: f64,
    pub mean_kills: f64,
    pub mean_gold: f64,
}

/// Overall benchmark summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaSummary {
    pub total_runs: usize,
    pub total_victories: usize,
    pub overall_win_rate_pct: f64,
    pub per_policy: HashMap<String, PolicyStats>,
}

/// Complete benchmark report saved as JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkReport {
    pub timestamp_epoch_secs: u64,
    pub total_runs: usize,
    pub summary: ArenaSummary,
    pub runs: Vec<RunResult>,
}

/// Aggregates per-run results into summary statistics.
pub fn summarize(results: &[RunResult]) -> ArenaSummary {
    // Aggregate summary statistics
    let mut per_policy_map: HashMap<String, Vec<&RunResult>> = HashMap::new();
    for r in results {
        per_policy_map
            .entry(r.policy_name.clone())
            .or_default()
            .push(r);
    }

    let mut per_policy = HashMap::new();
    for (name, runs) in per_policy_map {
        let n = runs.len();
        let victories = runs.iter().filter(|r| r.victory).count();
        let win_rate_pct = if n > 0 {
            (victories as f64 / n as f64) * 100.0
        } else {
            0.0
        };
        let mean_turns = runs.iter().map(|r| r.turns as f64).sum::<f64>() / n as f64;
        let mean_max_depth = runs.iter().map(|r| r.max_depth as f64).sum::<f64>() / n as f64;
        let mean_kills = runs.iter().map(|r| r.monsters_slain as f64).sum::<f64>() / n as f64;
        let mean_gold = runs.iter().map(|r| r.gold as f64).sum::<f64>() / n as f64;

        per_policy.insert(
            name,
            PolicyStats {
                runs: n,
                victories,
                win_rate_pct,
                mean_turns,
                mean_max_depth,
                mean_kills,
                mean_gold,
            },
        );
    }

    let total_runs = results.len();
    let total_victories = results.iter().filter(|r| r.victory).count();
    let overall_win_rate_pct = if total_runs > 0 {
        (total_victories as f64 / total_runs as f64) * 100.0
    } else {
        0.0
    };

    ArenaSummary {
        total_runs,
        total_victories,
        overall_win_rate_pct,
        per_policy,
    }
}
