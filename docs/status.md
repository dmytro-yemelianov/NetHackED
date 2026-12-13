# Status

**M5a — Living monsters, part 1** (v0.8.0) is in work. Updated: 2026-12-13.
Latest release: v0.7.0. Branch `feat/m5`.
Design: [m5a design](superpowers/specs/2026-12-13-m5a-monsters-design.md).
Plan: [m5a plan](superpowers/plans/2026-12-13-m5a-monsters.md).
Reports: `~/.cache/nethacked-m5a/reports/`. The board of M4 is in the git history (`4ac60813`).

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator |  | running |  | spec 8c48fd44, plan df60a085; plan review running |
| T23–T25 | tools | Sonnet | running |  | `check-lane.sh`, the tools follow the milestone, `web-smoke.sh` |
| X0 → X1 → X2 | sim | Sonnet | todo |  | batch Seams; after Prep |
| O5 | oracle | Sonnet | todo |  | batch Oracle; after Prep |
| X3 | oracle | Sonnet | todo |  | batch Loader; after O5 and X1 |
| Gate 0 |  |  | todo |  |  |
| S1 → N1 | sight | Opus | todo |  | batch Sight, 1,834 C lines |
| W1 → W2 | walk | Opus | todo |  | batch Walk, 1,702 |
| C1 → C2 → C3 | create | Opus | todo |  | batch Create, 2,027 |
| G1 → G2 → G3 | gear | Opus | todo |  | batch Gear, 1,715 |
| F1 | main | Sonnet | todo |  | at gate 1 |
| Gate 1 |  |  | todo |  | then the cards of wave 2 in full |
| T1 → T2 | turn | Opus | todo |  | batch Turn, 1,665 |
| D1 → D2 | death | Opus | todo |  | batch Death, 1,867 |
| P1 → P2 | pets | Opus | todo |  | batch Pets, 1,913 |
| V1 → V2 | travel | Opus | todo |  | batch Travel, 1,716 |
| F2 | main | Sonnet | todo |  | at gate 2 |
| Gate 2 |  |  | todo |  |  |
| P3 → A1 | turn | Opus | todo |  | batch Fight, 465 |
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
