# Status

**M6b — C's dungeon and levels** (v0.12.0): [design](superpowers/specs/2026-12-23-m6b-levels-design.md) and [plan](superpowers/plans/2026-12-23-m6b-levels.md).
Latest release: [v0.12.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.12.0) (M6b, [PR #63](https://github.com/dmytro-yemelianov/NetHackED/pull/63)). All cards are merged; next: H1's plan and M6c's.
The board of M6a is in the git history (`00ea4416`); its reports are in `~/.cache/nethacked-m6a/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | | 415 C functions, 13,623 lines on 14 port cards, 0 without an owner; `--seams-check` 0 |
| P review | orchestrator | Opus | done | | find-then-refute Workflow: 45 findings, none refuted, all in the plan and the spec |
| Owner | owner |  | waits | | the spec's call 1: the levels of Gehennom, the Castle and the planes are made in M6b, what happens on them stays M6c; the work does not wait |
| LU1 | lua | Sonnet | merged | 38ba0dbf | the Lua interpreter, `crates/nethacked-lua` |
| A2 | agent | Sonnet | merged | | after v0.11.0: batch games of the bots with recordings that replay; added by the owner 2026-12-22 |
| S1 | sim | Sonnet | done | 435fe784 | replay of 320 games 24.3 s → 12.0 s of CPU, the same games; the bots no longer repeat a refused step |
| K0 | tools | Sonnet | done | 97a1ff71 | wave 0 |
| X0 | sim | Sonnet | done | 70b8ce04 | 11 wall types, bridges, altars and dungeon numbers as in C; no golden moved |
| X1 | sim | Sonnet | done | 3712c1d9 | wave 0, after X0 |
| O1 | oracle | Sonnet | done | 0e539fc2 | 229 traces of the dungeon and its levels, 4 of the overview; 298 of the 409 functions reached |
| X2 | oracle | Sonnet | done | 9a110306 | wave 0, after X1 |
| G1 | glue | Opus | done | 4a2c9d9a | wave 0, after X1's commit |
| D1 | dungeon | Opus | done | 4f553863 | wave 1 |
| R1 | dungeon | Opus | done | 110ce8b0 | wave 1 |
| S2 | sim | Opus | done | 6aae5ac9 | wave 1: the look of walls, found by X0 |
| E1 | select | Opus | done | 80949789 | wave 1 |
| L1 | level | Opus | done | cccb2b08 | wave 1 |
| L4 | level | Opus | done | 451808c3 | wave 1 |
| L2 | map | Opus | done | 67c7c831 | wave 1 |
| L3 | thing | Opus | done | 64b870ac | wave 1 |
| M1 | maze | Opus | done | d5d398a7 | wave 1 |
| M2 | maze | Opus | done | 294cdbbd | wave 1, after M1 |
| Y0-oracle | oracle | Sonnet | done | 395dd739 | the gate 0 review: the level replay excuses too much |
| Y0-sim | sim | Opus | done | 7fa6aa5f | the gate 0 review |
| Y0-lua | lua | Sonnet | done | fe1178e6 | the gate 0 review |
| I1 | fix | Sonnet | done | 06273717 | gate 1 |
| C1 | sim | Sonnet | done | df40f240 | wave 2 |
| C2 | sim | Opus | done | 89d2c353 | the cutover |
| C3 | sim | Opus | done | bff7d90c |
| V1 | dungeon | Opus | done | 62d4176c |
| I2 | fix | Sonnet | done | 64045143 | gate 2 |
| Q1 | fix | Opus | done | 95845301 | wave 3 |
| A1 | agent | Sonnet | done | 0174c137 | wave 3 |
| N1 · B1 | terminal, browser | Sonnet | done | bf683d06, f095f156 | wave 3 |
| Z1 | sim | Sonnet | done | bbaa1412 | wave 3 |
| R5 (GR25-1..5) | fix | Opus | done | 4c65f6be | wave 3 |
| R6 (GR25-6..9) | terminal | Sonnet | done | 60e90da2 | wave 3 |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

After v0.12.0: H1, the handbook with its price calculator ([roadmap](roadmap.md), owner 2026-12-23).

## Waiting on the owner

Nothing.

The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
