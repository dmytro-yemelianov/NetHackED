# Status

**M5a — Living monsters, part 1** (v0.8.0) is in work. Updated: 2026-12-13.
Latest release: v0.7.0. Branch `feat/m5`.
Design: [m5a design](superpowers/specs/2026-12-13-m5a-monsters-design.md).
Plan: [m5a plan](superpowers/plans/2026-12-13-m5a-monsters.md).
Reports: `~/.cache/nethacked-m5a/reports/`. The board of M4 is in the git history (`4ac60813`).

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator |  | done |  | spec 8c48fd44, plan df60a085; review of the plan: 56 findings in four areas, 54 confirmed and worked in |
| T23–T25 | tools | Sonnet | done | 23994964 | `check-lane.sh`, the tools follow the milestone, `web-smoke.sh` |
| X0 → X1 → X2 | sim | Sonnet | done | 8545b214 | batch Seams |
| O5 | oracle | Sonnet | done | 0d3d2a9f | batch Oracle |
| X3 | oracle | Sonnet | done | 817bd4b7 | the loader and replay of monster traces |
| O6 | oracle | Sonnet | in lane | a4cf9cf1 | beside wave 1; done, `check-lane.sh` green; GR4-16 to GR4-25 closed |
| Gate 0 |  |  | done | 0d3d2a9f | tag `m5-gate-0`, `check-all.sh` 41 of 41; review: 34 findings (GR4) |
| S1 → N1 | sight | Opus | in lane | db2a08d9 | batch Sight, 1,876 C lines |
| W1 → W2 | walk | Opus | in lane | 936b1872 | batch Walk, 2,091; done, `check-lane.sh` green |
| C1 → C2 → C3 | create | Opus | in lane | a6c5ec80 | batch Create, 2,172 |
| G1 → G2 → G3 | gear | Opus | in lane | 9b97d2f3 | batch Gear, 1,715; done, `check-lane.sh` green, merge at gate 1 |
| Repair packs | packs | Sonnet | running |  | GR4-1 to GR4-6 |
| Repair loader | loader | Sonnet | done | 03816321 | GR4-26 to GR4-32, the audit of every applied field, the sex of a neuter species |
| F1 | main | Sonnet | running |  | with the merges of gate 1, the goldens and the rows, in `.worktrees/main` |
| Gate 1 |  |  | running |  | the cards of wave 2 have the handoffs of wave 1 |
| T1 → T2 | turn | Opus | todo |  | batch Turn, 1,877 |
| D1 → D2 | death | Opus | todo |  | batch Death, 2,007 |
| P1 → P2 | pets | Opus | todo |  | batch Pets, 1,972 |
| V1 → V2 | travel | Opus | todo |  | batch Travel, 1,753 |
| F2 | main | Sonnet | todo |  | at gate 2 |
| Gate 2 |  |  | todo |  |  |
| P3 → V3 → A1 | turn | Opus | todo |  | batch Fight, 776 |
| A2 | agent | Sonnet | todo |  |  |
| T3 · B1 | terminal, browser | Sonnet | todo |  |  |
| Z1 | sim | Sonnet | todo |  |  |
| Gate 3 |  |  | todo |  |  |
| R, release | orchestrator |  | todo |  | v0.8.0 |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

- A look at the doubtful Ukrainian words of M4 (17 in the report of Y1, more in the one of Task R). Nothing waits for it.
- The six calls of the [design](superpowers/specs/2026-12-13-m5a-monsters-design.md#calls-made-in-this-design) stand until the owner overrules one.
