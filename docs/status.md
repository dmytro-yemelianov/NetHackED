# Status

Milestone **M1 — Playable core loop** ([roadmap](roadmap.md)).
Plan: [m1-core-loop](superpowers/plans/2026-12-09-m1-core-loop.md).
Branch: `feat/m1-core`. Updated: 2026-12-10.

## Now

Wave 0. Prep done (branch cut from `7cb876c`, lane worktrees under `.worktrees/`).

## Slices

| Wave | Slice | Lane | State | Commit | Note |
|---|---|---|---|---|---|
| prep | P | orchestrator | done | 42ccff5 | branch, worktrees, AGENTS.md, roadmap exit line |
| prep | C0 | chore | done | 0cbd6df | 12 rows noted; no row: run_configuration, P11b |
| 0 | L1a | logic | todo | | |
| 0 | L1b | logic | todo | | |
| 0 | E0a | engine | todo | | |
| 0 | E0b | engine | todo | | |
| 0 | E0c | engine | todo | | |
| 0 | T0 | terminal | todo | | |
| 0 | W0 | browser | todo | | |
| 0 | S1 | spike | todo | | |
| 0 | S2 | spike | todo | | |
| 0 | S3 | spike | todo | | |
| 1 | E1a | engine | todo | | |
| 1 | E1b | engine | todo | | |
| 1 | T1 | terminal | todo | | |
| 1 | W1 | browser | todo | | |
| 2 | E2 | engine | todo | | |
| 2 | T2 | terminal | todo | | |
| 2 | W2 | browser | todo | | |
| review | R | review | todo | | |

States: `todo`, `running`, `done`, `blocked` (a `stopped` report is recorded
as `blocked`). Full reports: `~/.cache/nethacked-m1/reports/<slice>.md`,
outside the repo.

## Wave gates

| Wave | Merged | Cw | Pushed | CI |
|---|---|---|---|---|
| 0 | | | | |
| 1 | | | | |
| 2 | | | | |
| review | | | | |

## Waiting on the owner

Nothing.

## Differences and gaps to carry into the pull request

None yet. E0a's route differences and E2's golden fingerprints stay in their
reports; list here only one line each and the report's path.
