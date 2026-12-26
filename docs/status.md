# Status

**M7c — forms, riding and tools** (v0.16.0): [design of M7](superpowers/specs/2026-12-24-m7-content-design.md) and [plan](superpowers/plans/2026-12-25-m7c-forms.md).
Latest release: [v0.15.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.15.0) (M7b, [PR #84](https://github.com/dmytro-yemelianov/NetHackED/pull/84)).
The board of M7b is in the git history (`8f6b8832`); its reports are in `~/.cache/nethacked-m7b/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | | 7 port cards; `--owners`, `--seams-check` and `--calls` 0 |
| P review | orchestrator | Fable | done | | 33 findings, 7 refuted, 26 in the plan |
| X1 | sim | Sonnet | done | `272b32fa` | fields of steed, leash, quest and time; one golden moved, proven; F53, F212 fixed |
| X2 | sim | Sonnet | done | `9f3dbbb8` | actions, questions, stubs; F210 fixed |
| O1 | oracle | Sonnet | done | `61a6a660` | 770 scenes; a `@want` that other traces meet is refused; ten older scenes do not show their names |
| O2 | oracle | Sonnet | done | `f4afc0f6` | the replay plays and compares; all 770 traces recorded again, `@forms` had never been on; 51 replay whole |
| H1 | form | Opus | done | `8063c8fb` | 119 of 119 whole; the Valkyrie's and the Rogue's combat goldens moved, proven |
| H2 | form | Opus | done | `8063c8fb` | 84 of 84 whole |
| L1 | ride | Opus | done | `6ee5a26d` | 139 of 141 whole; the two are the replay's limits |
| S1 | ride | Opus | done | `25e89c6b` | 109 of 115 whole; the Wizard's combat golden moved, proven |
| T1 | tools1 | Opus | done | `18819f61` | 105 of 105 whole after S1 |
| T3 | tools1 | Opus | done | `7a02356b` | 113 of 114 whole |
| T2 | tools2 | Opus | done | `780911c5` | 92 of 92 whole after S1; F211 fixed; log 9 moved, proven |
| Y1 | form | Opus | done | `e1debede` | the 11 findings GR32 fixed, a test each; no golden moved |
| Y2 | tools2 | Opus | done | `e5b257bc` | 74 markers: 66 ported, 8 were no gap; no golden moved |
| Y3 | ride | Opus | done | `eb1a0ef5` | 195 markers: 78 ported, 76 given to M8, 41 stale; the three combat goldens moved, proven |
| F1 | surface | Sonnet | done | `39643dc9` | three gaps closed; `#terrain` in first person still draws what C hides |
| Y4 | form | Opus | done | `3889f6c1` | GR33-1..9 fixed; the three combat goldens moved by the displacer beast's swap on `F`, proven |
| F2 | surface | Sonnet | done | `a475e052` | GR33-10..13 fixed; 16 replays that end at a death are `dies`, not `whole` |
| Z1 | sim | Sonnet | done | `65039fdf` | version 0.16.0; two doubled functions made one; wasm +4.7%, a save after 28 levels +0.2% |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

Nothing.

The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
