# Status

**M6c — the endgame** (v0.13.0): [design](superpowers/specs/2026-12-24-m6c-endgame-design.md) and [plan](superpowers/plans/2026-12-24-m6c-endgame.md).
Latest release: [v0.13.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.13.0) (M6c and the handbook, [PR #69](https://github.com/dmytro-yemelianov/NetHackED/pull/69)).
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
| E1 | end | Opus | done | 7342bad3 | wave 1, after R1 |
| Q1 | fix | Opus | done | 3a580014 | wave 2; the markers, GR26-1 to 7 and 9 |
| F1 | surface | Sonnet | done | df33a978 | wave 2; the APIs, the terminal, the page |
| H2 | book | Sonnet | done | 21249e66 | wave 2; GR26-8, 10 to 13 |
| Z1 | sim | Sonnet | done | 7684d78a | after Q1, F1, H2 |
| Y1 | fix | Opus | done | d62bae28 | GR27-1, 2 of the final review |
| Y2 | book | Sonnet | done | 64bb63b7 | GR27-3, 4 of the final review |
| H1 | book, bookpage | Sonnet | done | 10d2beb7 | the [handbook](superpowers/plans/2026-12-24-h1-handbook.md), beside M6c; the check of its Ukrainian by a person goes on after the release (owner, 2026-12-24) |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

Beside M6c: H1, the handbook with its price calculator ([roadmap](roadmap.md), owner 2026-12-23).

## Waiting on the owner

Nothing.

The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
