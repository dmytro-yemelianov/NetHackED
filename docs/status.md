# Status

**M6b — C's dungeon and levels** (v0.12.0): [design](superpowers/specs/2026-12-23-m6b-levels-design.md) and [plan](superpowers/plans/2026-12-23-m6b-levels.md).
Latest release: [v0.11.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.11.0) (M6a, [PR #49](https://github.com/dmytro-yemelianov/NetHackED/pull/49), merge `a30ce716`).
The board of M6a is in the git history (`00ea4416`); its reports are in `~/.cache/nethacked-m6a/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | | 389 C functions, 11,590 lines on 11 port cards; `--owners` 37 reached, 0 without an owner; `--seams-check` 0 |
| P review | orchestrator | Opus | running | | find-then-refute Workflow over the plan and the spec |
| Owner | owner |  | waits | | the spec's call 1: the levels of Gehennom, the Castle and the planes are made in M6b, what happens on them stays M6c; the work does not wait |
| LU1 | lua | Sonnet | done | 38ba0dbf | M6b ahead of its plan: the Lua interpreter, on `lane/lua`; merged after v0.11.0. The scripts that take the latest plan read its plan then: M6b's own plan has to be there first |
| A2 | agent | Sonnet | merged | | after v0.11.0: batch games of the bots with recordings that replay; added by the owner 2026-12-22 |
| S1 | sim | Sonnet | running | | after A2: a faster turn (the view cache halves the CPU time in a trial); added by the owner 2026-12-22 |
| K0 | tools | Sonnet | waits | | wave 0 |
| X1 | sim | Sonnet | waits | | wave 0, after S1 |
| O1 → X2 | oracle | Sonnet | waits | | wave 0 |
| G1 | glue | Opus | waits | | wave 0, after X1's commit |
| D1 → R1 | dungeon | Opus | waits | | wave 1 |
| E1 | select | Opus | waits | | wave 1 |
| L1 | level | Opus | waits | | wave 1 |
| L2 | map | Opus | waits | | wave 1 |
| L3 | thing | Opus | waits | | wave 1 |
| M1 → M2 | maze | Opus | waits | | wave 1 |
| I1 | fix | Sonnet | waits | | gate 1 |
| C1 | sim | Opus | waits | | wave 2 |
| V1 | dungeon | Opus | waits | | wave 2 |
| I2 | fix | Sonnet | waits | | gate 2 |
| Q1 | fix | Opus | waits | | wave 3 |
| A1 | agent | Sonnet | waits | | wave 3 |
| N1 · B1 | terminal, browser | Sonnet | waits | | wave 3 |
| Z1 | sim | Sonnet | waits | | wave 3 |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

Nothing.

The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
