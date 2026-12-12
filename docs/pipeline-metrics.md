# Pipeline metrics

Where worker agents spend their time and tokens, measured from their
transcripts with `scripts/plan/pipeline_metrics.py` (run it on the session's
`subagents/` directory). The orchestrator reruns it at every gate and adds a
dated section here.

## 2026-12-11, M3 wave 0 and wave 1 (X0, A0, X1, B1, S1, S2, K1)

Seven engine and command slices, 264 minutes of agent wall time, 2.19 million
output tokens. Time and tokens are split by what the agent was doing: the model
time before a tool call is counted with that call.

| Activity | Minutes | Share of time | Share of output tokens |
|---|---|---|---|
| Finding its way in the Rust engine (grep, sed, cat over `crates/`) | 115 | 43% | 41% |
| Checks (crate tests, workspace tests, clippy, fmt, wasm, doc scripts) | 57 | 21% | 15% |
| Writing code | 31 | 12% | 20% |
| Reading C and the logic map | 25 | 9% | 14% |
| Reading the plan and docs | 5 | 2% | 3% |
| Other (git, waits, resumes) | 31 | 12% | 7% |

- A slice takes 38–58 minutes (B1, a two-function fix: 9) and 340k–490k output
  tokens. Its first `.rs` edit comes 7–16 minutes in.
- Whole-workspace test runs: 8 over the seven slices; they are 7 of the 57
  check minutes. The full check is not the bottleneck.
- The bottleneck is finding things in the engine: 43% of the time. Each slice
  re-discovers where the state, accessors and call sites live.

What follows from it:
1. Cards name the engine side, not only the C side: for each C function, the
   Rust file, function and accessors it maps to (from `// C:` citations, the
   codebase-memory graph and the C→Rust expression map of task T-M).
2. Skeletons come out with C expressions already mapped (T-M), so the agent
   edits engine Rust instead of searching for each name.
3. Batches: one agent runs several cards in a row, so it finds its way once.

## Raw table

| agent | model | start | wall | model | full checks | crate tests | C logic map | read C | read docs | read code | edit | oracle | other | ws test runs | to 1st .rs edit | tool calls | out tokens |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| M3 X0 extraction and seams | opus | 12-11T11:25 | 51.1 | 36 | 1 | 2 | 0 | 0 | 0 | 7 | 0 | 0 | 5 | 1 | None | 169 | 341948 |
| M3 O2 oracle traces | opus | 12-11T11:25 | 36.6 | 18 | 0 | 5 | 0 | 0 | 0 | 0 | 0 | 0 | 14 | 0 | None | 112 | 204797 |
| M3 O2b oracle menu pick | opus | 12-11T12:02 | 14.4 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 9 | 0 | None | 49 | 67700 |
| Rust skeletons from C sheets | opus | 12-11T12:12 | 28.1 | 25 | 1 | 0 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | None | 116 | 386360 |
| Call-graph slice clusters for M4-M8 | opus | 12-11T12:12 | 19.1 | 18 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | None | 67 | 250960 |
| M3 A0 commands and keymap | opus | 12-11T12:17 | 18.5 | 13 | 1 | 0 | 0 | 0 | 0 | 5 | 0 | 0 | 0 | 1 | 8.2 | 108 | 162662 |
| M3 X1 starting kits as C | opus | 12-11T12:17 | 40.7 | 30 | 4 | 5 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 3 | 12.0 | 272 | 381904 |
| B1 fix peace_minded divergences | opus | 12-11T12:42 | 9.3 | 4 | 0 | 2 | 0 | 0 | 0 | 3 | 0 | 0 | 0 | 0 | None | 40 | 50056 |
| M3 S1 property model | opus | 12-11T12:59 | 38.4 | 32 | 2 | 0 | 0 | 0 | 0 | 3 | 0 | 0 | 0 | 1 | 15.5 | 357 | 399408 |
| Cw parity rows after wave 0 | haiku | 12-11T13:41 | 2.5 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | None | 18 | 70617 |
| M3 S2 worn state AC MC | opus | 12-11T13:46 | 58.2 | 40 | 7 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 8 | 2 | 7.3 | 399 | 493217 |
| M3 K1 weapon skills | opus | 12-11T13:47 | 47.3 | 32 | 2 | 2 | 0 | 0 | 0 | 6 | 2 | 0 | 3 | 0 | 9.8 | 268 | 364858 |
| T-M C-to-Rust expression map | opus | 12-11T14:40 | 4.3 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | None | 31 | 39174 |

Total wall 368 min over 13 agents; whole-workspace test runs: 8.
- model: 258 min (70%)
- full checks: 18 min (5%)
- crate tests: 19 min (5%)
- C logic map: 3 min (1%)
- read C: 0 min (0%)
- read docs: 0 min (0%)
- read code: 25 min (7%)
- edit: 4 min (1%)
- oracle: 0 min (0%)
- other: 41 min (11%)

## Batches after the engine map (2026-12-11, gate 1 and the Commands batch)

Generated with `python3 scripts/plan/pipeline_metrics.py <subagents dir> --since 2026-12-11T15 --json`. "Navigation" here is model time before reading engine code plus the code reads themselves.

| Batch | Model | C lines (`engine_map.py --size`) | Wall min | Output tokens | Graph calls | First `.rs` edit | Navigation | Notes |
|---|---|---:|---:|---:|---:|---:|---:|---|
| Effects (S5+S6) | opus | ~2,000 | 35.6 | 329k | 0 | 10.6 | 27% | |
| Weapons (K2+K3) | opus | ~4,600 | 83.6 | 700k | 9 | 8.2 | 28% | |
| Wear (S3+S4) | opus | ~4,300 | 151 | 814k | 12 | 13.6 | 65% | the critical path of wave 1 |
| F54 repair | opus | small | 16.6 | 58k | 0 | 4.2 | 13% | engine map in the brief |
| Commands (A1+A2) | opus | 527 | 186.6 | 624k | 0 | 15.4 | 20% | about 44 min waiting on a cold full check that ran beside another cold full check in the main checkout |

What these say:
- The engine map works for C ports (F54: first edit at 4 minutes) but not for API work, whose code paths are key → command → prompt → action. `scripts/plan/api_map.py --flow` now covers that path; the frontend batches start from it.
- Batch size must come from `engine_map.py --size`: Wear (about 4,300 C lines) took four times as long as Effects (about 2,000).
- Do not run a full check in the main checkout while a batch builds: on 10 cores two cold workspace builds roughly doubled the batch's wait. Gates run the full check after the batches end.
- The disk had filled to 98% (about 121 GB of `target/` across worktrees). sccache, a lighter dev profile (`Cargo.toml` `[profile.dev]`) and deleting a lane's `target/` after its merge brought the main `target/` from 46 GB to 6.7 GB.

Gate 2 full check (`scripts/check-all.sh`, 23 steps, warm sccache at 33% hits, nothing else building): 217 s. The cold run beside a batch build at gate 1 took about 45 min.
