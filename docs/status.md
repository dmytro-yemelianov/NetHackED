# Status

**M7a — magic** (v0.14.0): [design of M7](superpowers/specs/2026-12-24-m7-content-design.md) and [plan](superpowers/plans/2026-12-24-m7a-magic.md).
Latest release: [v0.13.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.13.0) (M6c and the handbook, [PR #69](https://github.com/dmytro-yemelianov/NetHackED/pull/69)).
The board of M6c is in the git history (`9fa47842`); its reports are in `~/.cache/nethacked-m6c/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | | 7 port cards, 0 functions without an owner; `--seams-check` 0 |
| P review | orchestrator | Opus | done | | find-then-refute Workflow: 30 findings, none refuted, all in the plan; a file given to M7 as a whole no longer counts as an owner, which placed 102 more helpers |
| X0 | tools | Sonnet | done | | wave 0, by the orchestrator; the tools know M7's parts |
| X1 | sim | Sonnet | done | 2cd7cab5 | wave 0; the hero's form |
| X2 | sim | Sonnet | done | aa29f532 | wave 0, after X1; the rest of the state, the stubs |
| O1 | oracle | Sonnet | done | a7df44f0 | wave 0; the kit and the scenes |
| O2 | oracle | Sonnet | done | ba318bad | wave 0, after X2; the replay |
| S1 | spells | Opus | done | c957b4ce | wave 1 |
| P1 | gods | Opus | done | 80981add | wave 1 |
| P2 | gods | Opus | done | 99dc2f58 | wave 1, after P1 |
| W1 | wands | Opus | done | 47b689f4 | wave 1 |
| Q1 | potions | Opus | done | 35e15f1f | wave 1 |
| G1 | potions | Opus | done | 77103c86 | wave 1, after Q1 |
| C1 | form | Opus | done | 48a6454b | wave 1 |
| B1 | form | Opus | done | 4be3105a | wave 1, after C1 and W1; the ball follows her, the clock, the last fields |
| F1 | surface | Sonnet | done | da5bcbd1 | wave 2 |
| H1 | book | Sonnet | done | 05b32f8d | wave 2 |
| Y1 | form | Opus | done | af426dc1 | wave 2, GR28-1 to 7 |
| Y2 | potions | Opus | done | 6db90b99 | wave 2, GR28-8 to 17 |
| Z1 | sim | Sonnet | done | 7ba435dc | wave 2, after F1, H1, Y1, Y2 |
| Y3 | form | Opus | done | b5afc62c | wave 2, GR29-1 to 8 |
| Y4 | surface | Sonnet | done | 6f1ee975 | wave 2, GR29-9 to 12 |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

The plans of M7b and M7c are written while M7a's wave 1 runs.

Between v0.14.0 and M7b's wave 0: card K0, the metric tools (Sonnet, lane `tools`, owner, 2026-12-25): cards told apart by milestone, the Mac's sleep as a cause of idle time, dollars per finding and the review that caught it, the share of scenes that replay whole; the column of graph calls goes.

## Waiting on the owner

Nothing.

The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
