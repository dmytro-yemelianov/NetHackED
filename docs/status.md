# Status

**M6a — Traps and terrain** (v0.11.0): the spec and the plan are written on `feat/m6a` (2026-12-22); reviewed the same day; wave 0 is merged and reviewed (gate 0, tag `m6a-gate-0` on `a7eb545b`), wave 1 runs.
Latest release: [v0.10.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.10.0) (M5c, [PR #40](https://github.com/dmytro-yemelianov/NetHackED/pull/40), merge `8387d6fe`).
The board of M5c is in the git history (`58394458`); its reports are in `~/.cache/nethacked-m5c/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | | [design](superpowers/specs/2026-12-22-m6a-terrain-design.md) and [plan](superpowers/plans/2026-12-22-m6a-terrain.md) from `call_tree.py`: 15,411 C lines on 14 port cards; `--owners` 144 reached, 0 without owner; `--seams-check` 0 |
| P review | orchestrator | Opus | done | | find-then-refute Workflow: 42 findings, 34 confirmed, 8 in part, all in the plan and the spec |
| Owner | owner |  | done | | the spec's calls 1 (M6 is three releases) and 6 (M6b reads C's Lua through our own interpreter): both agreed, 2026-12-22 |
| K0 | tools | Sonnet | done | a81e5029 | exit rows and clusters for M6a to M6c |
| X1 | sim | Sonnet | done | ed6e5c0a | tiles, `struct trap`, the position question, stubs |
| H0 | sim | Opus | done | c95fa142 | the helpers every lane calls, C's timer queue |
| O1 → X2 | oracle | Sonnet | done | 1f808ac5 | 265 terrain traces, 6,855 of 12,104 C lines reached, and their loader |
| Y1 | sim | Opus | done | c6a9693d | gate 0's review, the engine: GR18-1..10 |
| O2 | oracle | Sonnet | done | 73103dc0 | gate 0's review, the loader and the scenes: GR18-11..17 |
| T1 → M1 | trap | Opus | done | 179c84d4 | wave 1: the traps that hurt, then `mktrap` and the furniture |
| T2 → T3 | pit | Opus | done | a0a88ec3 | wave 1: the traps that hold and move, then boulders and statues |
| W1 | water | Opus | done | 9a9a033e | wave 1 |
| E1 → R1 | tele | Opus | done | 274b7c4d | wave 1: teleport, then gas regions |
| D1 | dig | Opus | done | b87f5535 | wave 1 |
| Y2 | sim | Opus | done | 14bf67f7 | gate 1's repairs: what the merges show |
| Y3 | sim | Opus | done | 8a69c62b | gate 1's review, the engine: GR19 |
| I1 | fix | Sonnet | done | 13b7de18 | gate 1's shared tests |
| L1 → T4 | lock | Opus | done | 20f8f2c8 | wave 2 |
| F1 → F2 | feature | Opus | done | 63a89ea1 | wave 2 |
| D2 | dig | Opus | done | b243d098 | wave 2 |
| Y4 | sim | Opus | done | | gate 2's review, the engine: GR20 |
| I2 | fix | Sonnet | done | | gate 2's shared tests |
| Q1 | fix | Opus | done | c6e88ce6 | wave 3: the markers left |
| A1 | agent | Sonnet | done | | wave 3 |
| N1 · B1 | terminal, browser | Sonnet | done | | wave 3, after A1 |
| Z1 | sim | Sonnet | done | 1423b49d | wave 3, after Q1 |
| A0 | agent | Sonnet | done | 4a7478e6 | MCP over a port; the owner said to start, 2026-12-22 |
| Y5 | sim | Opus | running | | the final review, the engine: GR21 |
| I3 | agent | Sonnet | running | | the final review, clients and records: GR21 |
| LU1 | lua | Sonnet | done | 38ba0dbf | M6b ahead of its plan: the Lua interpreter, on `lane/lua`; merged after v0.11.0. The scripts that take the latest plan read its plan then: M6b's own plan has to be there first |
| A2 | agent | Sonnet | waits | | after v0.11.0: batch games of the bots with recordings that replay; added by the owner 2026-12-22 |
| S1 | sim | Sonnet | waits | | after A2: a faster turn (the view cache halves the CPU time in a trial); added by the owner 2026-12-22 |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

- M6 as three releases (M6a, M6b, M6c), and M6b's own small Lua interpreter: calls 1 and 6 of the [design](superpowers/specs/2026-12-22-m6a-terrain-design.md). Wave 0 depends on neither.

The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
