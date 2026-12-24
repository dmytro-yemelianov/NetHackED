# Status

**M6c — the endgame** (v0.13.0): [design](superpowers/specs/2026-12-24-m6c-endgame-design.md) and [plan](superpowers/plans/2026-12-24-m6c-endgame.md).
Latest release: [v0.12.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.12.0) (M6b, [PR #63](https://github.com/dmytro-yemelianov/NetHackED/pull/63)).
The board of M6b is in the git history (`50c110a4`); its reports are in `~/.cache/nethacked-m6b/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | | 63 C functions, 2,700 lines on 5 port cards, 0 without an owner; `--seams-check` 0 |
| P review | orchestrator | Opus | done | | find-then-refute Workflow: 24 findings, none refuted, all in the plan and the spec |
| X1 | sim | Sonnet | done | 2481ea88 | wave 0 |
| O1 | oracle | Sonnet | done | a518d3ee | wave 0 |
| B1 | bridge | Opus | done | def5ffa0 | wave 1 |
| U1 | music | Opus | done | 9540e615 | wave 1 |
| W1 | planes | Opus | done | ca4f14d9 | wave 1 |
| R1 | end | Opus | done | a4e22770 | wave 1 |
| E1 | end | Opus | running | | wave 1, after R1 |
| Q1 · F1 · Z1 |  |  | waits | | wave 2, cards at gate 1 |
| H1 | book, bookpage | Sonnet | running | | the [handbook](superpowers/plans/2026-12-24-h1-handbook.md), beside M6c; reviewed, 9 findings in the plan; D1, D2 and P1 done on their lanes; D3 with A1 runs, then P2 |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

Beside M6c: H1, the handbook with its price calculator ([roadmap](roadmap.md), owner 2026-12-23).

## Waiting on the owner

Nothing.

The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
