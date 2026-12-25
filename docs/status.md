# Status

**M7b — characters** (v0.15.0): [design of M7](superpowers/specs/2026-12-24-m7-content-design.md) and [plan](superpowers/plans/2026-12-25-m7b-characters.md).
Latest release: [v0.14.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.14.0) (M7a, [PR #80](https://github.com/dmytro-yemelianov/NetHackED/pull/80)).
The board of M7a is in the git history (`6957be96`); its reports are in `~/.cache/nethacked-m7/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | | 9 port cards, 0 functions without an owner; `--seams-check` 0 |
| P review | orchestrator | Opus | done | | 42 findings, 1 refuted, 41 in the plan |
| K0 | tools | Sonnet | done | `59b15446` | the metric tools; M7a measured again |
| X1 | sim | Sonnet | done | `f9678208` | the thirteen roles; no golden moved |
| X2 | sim | Sonnet | done | `4d984044` | fields, stubs, questions, the choice's object; no golden moved |
| O1 | oracle | Sonnet | done | `a31a3c57` | 828 scenes; 8 draw lines no scene reaches |
| O2 | oracle | Sonnet | done | `22c87ed8` | 106 of 828 scenes whole, 60 at a stub, 25 unplayed; the 637 that differ are sorted by card |
| R1 | roles | Opus | done | `f31bb062` | 66 of 66 scenes |
| E1 | food | Opus | done | `d9cf0dcf` | 176 of 186 scenes |
| E2 | food | Opus | done | `62242d92` | 67 of 74 scenes; five wait for the stub of artifacts |
| L1 | light | Opus | done | `693c5b04` | 79 of 80 scenes whole; one golden moved (oil's exercise) |
| K1 | light | Opus | done | `57da93d3` | 35 of 38 scenes whole |
| A1 | arti | Opus | done | `4d0c9718` | 76 of 94 scenes |
| A2 | arti | Opus | done | `4d0c9718` | 44 of 51 scenes |
| D2 | scrolls | Opus | done | `a910e775` | 154 of 160 scenes whole; the four golden runs moved with the potions |
| D1 | scrolls | Opus | done | `6875e115` | 76 of 79 scenes whole; two golden runs moved with detection |
| Review 1 | orchestrator | Opus | done | | 17 findings, none refuted (GR30-1 to GR30-17) |
| Y1 | food | Opus | done | `d897ceed` | GR30-1 to GR30-7, `glibr` |
| Y2 | arti | Opus | done | `edf32cb6` | GR30-8 to GR30-17, the damage of any object, the kick of a tree |
| F0 | surface | Sonnet | done | `ebc460a5` | the page's flows look for their game; 288 node tests pass |
| F1 | surface | Sonnet | done | `12f478cd` | both frontends ask who the hero is; 295 node tests pass |
| Z1 | sim | Sonnet | done | `7aab9ed8` | wasm +6.1%, save -2.0%, a bot's game as long as before |
| Y3 | arti | Opus | done | `a9e79a61` | GR31-1 to GR31-5; the time of every question, two more openers repaired; F210 open |
| Y4 | surface | Sonnet | done | `58f43880` | GR31-6 to GR31-8; the developer page offers thirteen roles |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

The plan of M7c is written while M7b's wave 1 runs.

## Waiting on the owner

Nothing.

The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
