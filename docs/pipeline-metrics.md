# Pipeline metrics

Where worker agents spend their time and tokens, measured from their
transcripts with `scripts/plan/pipeline_metrics.py` (run it on the session's
`subagents/` directory). The orchestrator reruns it at every gate and adds a
dated section here.

## How to read

`python3 scripts/plan/pipeline_metrics.py <session>/subagents [--since T] [--until T] [--match TEXT] [--json] [--by-model]` prints one row
per agent: the agents of the session, the agents of workflows (`subagents/workflows/<run>/`, their workflow's
name in front of the description) and one row `orchestrator` (the main session's own transcript, beside
`subagents/`; `--no-main` leaves it out). Minutes unless said otherwise. Several session directories may
follow one another: a message that an earlier directory already gave is dropped from a later one, and the
total line says how many requests were dropped as copies (a session continued in a new one copies its
transcripts).

- **wall**: first to last line of the transcript. **active**: wall minus idle.
- **model, full checks, crate tests, C logic map, read C, read docs, read code, edit, oracle, other**: where
  the active time went; the model's time before a tool call counts with that call.
- **idle**: a gap of more than 10 minutes that nothing the agent did explains (a background command or a
  test run of its own does), and the time the Mac slept in any gap of more than 10 minutes. The sleep is taken
  out first, as the cause **sleep**: from `Entering Sleep` to a full `Wake` in `pmset -g log` (a DarkWake does
  not end it; on a machine without `pmset` there is none, and the log reaches only a few days back). The rest
  of the gap is split by cause, in this order:
  - **limit**: the gap ends at or after a harness line about a usage limit (`rate_limit` or `overloaded`
    errors, "You've hit your ... limit", a resume prompt that says the limit has reset);
  - **bg**: a background command it started is still pending and never reported (also a command that
    someone stopped by hand: this column over-counts for a long session such as the orchestrator);
  - **msg**: the gap ends in a message from the coordinator or the user after the agent had stopped;
  - **unexpl**: none of these (a network that dropped).
- **ws test runs, to 1st .rs edit, tool calls**: whole-workspace test runs, active minutes before
  the first edit of a `.rs` file, all tool calls.
- **in, cache read, cache write, out**: tokens of the requests, each assistant message counted once by its id
  (the transcript writes one message as several lines). **peak ctx**: the largest request, input plus cache
  read plus cache write. **full rewrites**: requests whose cache write is more than half their context (the
  first request does not count); **gap before each**: the minutes the agent stood still before that request
  (about five or more minutes lose a five-minute cache).
- **$, in $, write $, read $, out $**: dollars at list prices (the table `PRICES` in the script, per model
  family of each request's `message.model`; a Haiku request over 100,000 tokens costs five times; a model
  the table lacks stops the run, exit 2). Cache write is priced by the 5-minute and 1-hour parts of
  `usage.cache_creation`.
- **model, effort**: each model the agent used and each `effort` its lines carry. **requests**, **calls/req**:
  tool calls per request. **first ctx, mean ctx** (k tokens; **peak ctx** is above). **compactions**: requests
  whose context is under 70% of the one before. **think %**: thinking tokens
  (`usage.output_tokens_details.thinking_tokens`) over output tokens.
- **rewrite $ <5 min, 5-60 min, >60 min**: dollars of the cache writes of the full rewrites, by the gap before
  them.
- The line under the table gives the dollars and the shares of input, cache write, cache read and output;
  `--by-model` repeats it for each model.

`python3 scripts/plan/gate_metrics.py <previous gate tag> <head> [--test-log FILE] [--plan PLAN --subagents DIR]`
prints the rest in Markdown: the `#[test]` and `#[ignore` counts at both refs, the tests removed and the tests
ignored in between with their commits, from a `cargo test` log the failing tests by binary, the ten slowest
binaries, the total time and the agreement lines (`N calls, M agreed`), the runs of `check-all.sh` from the
stamps, and with a plan the C lines and the stubs left of each card and the output tokens per C line of each
agent that names its cards.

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

## Idle time and first edits (2026-12-12, wave 0 to gate 1)

Generated with `python3 scripts/plan/pipeline_metrics.py <subagents dir> --since 2026-12-12T07:00`. `idle` is a gap of more than 10 minutes with no activity that a background command or a test run of the agent's own explains; `active` is wall minus idle; the first `.rs` edit counts edits through Bash and leaves idle out.

| Agent | Model | Wall min | Idle min | Active min | First `.rs` edit min | Whole-workspace test runs |
|---|---|---:|---:|---:|---:|---:|
| Oracle O4 (M4 Oracle batch, Sonnet) | sonnet | 23.6 | 0.0 | 23.6 | 4.9 | 0 |
| Sim X0,X1 (M4 Seams batch, Sonnet) | sonnet | 25.2 | 0.0 | 25.2 | 3.2 | 0 |
| Tools T-P (M4 planning tools, Sonnet) | sonnet | 31.2 | 22.6 | 8.7 | - | 0 |
| Oracle T14: kit logs menu prompts (Sonnet) | sonnet | 10.4 | 0.0 | 10.4 | - | 2 |
| M4 batch Names N1,N2 | opus | 389.9 | 292.2 | 97.7 | 6.5 | 2 |
| M4 batch Ident I1,I2,I3 | opus | 398.4 | 244.9 | 153.5 | 7.6 | 5 |
| M4 batch Grammar E1,E2 | opus | 275.1 | 244.5 | 30.6 | 9.3 | 3 |
| M4 batch Mkobj G1,G2,G3 | opus | 398.4 | 290.2 | 108.2 | 21.2 | 4 |
| Agent A0 wiring (M4 Wiring batch, Sonnet) | sonnet | 266.6 | 246.9 | 19.7 | 0.7 | 0 |
| Sim X0b: extract grownups table (Sonnet) | sonnet | 158.8 | 147.8 | 11.1 | 0.4 | 1 |
| M4 batch Forms N3,E3 | opus | 88.7 | 35.5 | 53.2 | 3.0 | 0 |
| Oracle O4b: gate 0 repair (Sonnet) | sonnet | 69.7 | 50.6 | 19.1 | 5.2 | 0 |
| Sim X1b: gate 0 repair (Sonnet) | sonnet | 93.6 | 0.0 | 93.6 | 0.7 | 5 |
| Tools T-Pb: gate 0 repair (Sonnet) | sonnet | 6.8 | 0.0 | 6.8 | 3.4 | 0 |
| Sim X1c: lamplit object field (Sonnet) | sonnet | 25.7 | 0.0 | 25.7 | 1.0 | 0 |
| F1 gate 1 fixtures (Sonnet) | sonnet | 28.6 | 0.0 | 28.6 | 0.4 | 6 |
| Cw parity rows for gate 1 (Haiku) | haiku | 5.6 | 0.0 | 5.6 | 4.3 | 0 |
| Arena slot order survives a save (Sonnet) | sonnet | 18.0 | 0.0 | 18.0 | 0.9 | 4 |
| M4 repair Exercise and drop line | opus | 14.8 | 0.0 | 14.8 | 1.3 | 3 |
| Tools T-Pc: gate utilities (Sonnet) | sonnet | 8.7 | 0.0 | 8.7 | 1.0 | 1 |
| Names F2: callers that observe (Sonnet) | sonnet | 7.1 | 0.0 | 7.1 | 2.9 | 0 |
| Sim X2: wave 2 seams (Sonnet) | sonnet | 3.8 | 0.0 | 3.8 | 0.9 | 0 |

Total wall 2349 min, idle 1575 min (67%), active 773 min over 22 agents.

What this says:
- Two thirds of the wall time was a sleeping machine or a dropped network (six agents lost 148 to 292 min each); the active time is 773 min, not 2,349.
- With idle out, `other` falls from 63% of the wall time to 3%; the model (341 min), full checks and crate tests are the largest parts of the active time.
- The first `.rs` edit comes at 1 to 9 min for all but Mkobj (21 min); before, it showed `None` for nearly every agent because the edits went through Bash.
- A finished background command arrives as a queued command, not as a user message; the old reader missed it, so those waits fell into `other`.
- Plan wall time from the active column, not the wall column.

## Wave 2 of M4 (2026-12-12, gate 1 to gate 2)

Generated with `python3 scripts/plan/pipeline_metrics.py <subagents dir> --since 2026-12-12T15:36:28 --json` (UTC; tag `m4-gate-1`). Finished agents only; the reviews and the repairs of GR2 are not in it.

| Agent | Model | Active min | Output tokens | First `.rs` edit min | Whole-workspace test runs |
|---|---|---:|---:|---:|---:|
| M4 repair Ident: GR1 findings, true names | opus | 82.3 | 705k | 13.0 | 6 |
| M4 repair Mkobj: GR1 creation findings | opus | 57.1 | 338k | 5.9 | 9 |
| Agent GR1 repair: look, texts, tests (Sonnet) | sonnet | 27.2 | 101k | 0.7 | 3 |
| Agent A4: pending-question wiring (Sonnet) | sonnet | 26.6 | 85k | 1.6 | 0 |
| M4 batch Stacks K1,K2,K3 | opus | 84.9 | 690k | 7.2 | 7 |
| M4 batch Wish Q1 | opus | 97.1 | 849k | 7.8 | 0 |
| Oracle O5: reproduce two C hangs (Sonnet) | sonnet | 22.9 | 111k | - | 0 |
| Sim X3: creation sites (Sonnet) | sonnet | 29.1 | 128k | 3.3 | 3 |
| M4 batch Invent V1,V2 | opus | 32.7 | 274k | 7.1 | 0 |
| M4 batch Lists D1,D2,D3 | opus | 120.1 | 830k | 8.6 | 0 |
| Sim X3 split: code shape (Sonnet) | sonnet | 22.3 | 21k | 0.2 | 0 |
| Sim X4: pile order in the arena (Sonnet) | sonnet | 76.7 | 156k | 1.2 | 6 |
| Golden runs[3] cause proof (Sonnet) | sonnet | 7.9 | 30k | 0.2 | 0 |
| Stacks Y1: Ukrainian looks (Sonnet) | sonnet | 23.8 | 88k | 0.5 | 0 |
| Names A3: one source of rows (Sonnet) | sonnet | 45.4 | 120k | 1.6 | 0 |
| Oracle O6: reproduce F71 and F73 (Sonnet) | sonnet | 25.4 | 111k | 23.7 | 0 |
| Tools T16,T17,T18 (Sonnet) | sonnet | 27.7 | 153k | 1.0 | 1 |

Total: 17 agents, 809 active minutes of 827 wall minutes (Opus 474, Sonnet 335), 35 whole-workspace test runs.

| Part | Min | Share |
|---|---:|---:|
| model | 317 | 38% |
| whole-tree checks (`check-all.sh`, clippy, workspace tests, build, fmt) | 160 | 19% |
| crate tests | 134 | 16% |
| reading engine code | 127 | 15% |
| other | 35 | 4% |
| edits | 20 | 2% |
| idle | 18 | 2% |
| the oracle | 10 | 1% |
| C source and the logic map | 7 | 1% |

What this says:
- Nothing slept: idle is 18 min (67% in waves 0 and 1). Wave 2 took about 3 h 25 min from tag to tag.
- Checks take about as much time as the model: 294 min (36%) against 317. Each lane runs the whole `check-all.sh` and the whole workspace suite, and the merged tree runs them once more.
- Reading C and the logic map take almost no time; reading engine code is the only navigation left worth a tool.
- sccache hits 51%; its 10 GiB are full, so entries of one lane push out another's.
- Three agents learned from the last step of `check-all.sh` that a function or a file was too long. T16 moved the check to every commit (0.2 s).

## Wave 3 of M4 (2026-12-12, gate 2 to gate 3)

The sixteen agents that worked on wave 3's cards and on the repairs of the
reviews of gates 2 and 3.

| Agent | Model | Active min | Out tokens | To 1st `.rs` edit | Workspace runs |
|---|---|---:|---:|---:|---:|
| M4 batch Commands A2,A1 | opus | 67.4 | 558k | 10.2 | 3 |
| M4 repair Wish: GR2 | opus | 46.4 | 494k | 4.8 | 5 |
| M4 repair Stacks: GR2 | opus | 49.7 | 291k | 7.9 | 5 |
| M4 repair Naming: GR2 | opus | 28.1 | 392k | 8.9 | 7 |
| M4 repair Unicorn: GR2 | opus | 27.5 | 215k | 3.7 | 3 |
| M4 batch Purse A5 | opus | 49.2 | 574k | 12.7 | 0 |
| M4 repair Stacks: GR3 | opus | 35.7 | 281k | 3.1 | 3 |
| Clients GR2 repair (Sonnet) | sonnet | 32.0 | 118k | 1.9 | 4 |
| Names A3 (Sonnet) | sonnet | 45.4 | 121k | 1.6 | 0 |
| Browser W1 (Sonnet) | sonnet | 27.1 | 144k | 0.7 | 0 |
| Terminal T1 (Sonnet) | sonnet | 28.8 | 187k | 2.1 | 0 |
| Sim Z1, T19 (Sonnet) | sonnet | 72.5 | 272k | 1.6 | 6 |
| Terminal T21 (Sonnet) | sonnet | 16.7 | 127k | 4.6 | 0 |
| Tools T22 (Sonnet) | sonnet | 50.3 | 249k | 0.9 | 0 |
| Terminal GR3 repair (Sonnet) | sonnet | 8.0 | 29k | 0.2 | 0 |
| Browser GR3 repair (Sonnet) | sonnet | 5.5 | 61k | 1.6 | 0 |

What this says:
- Repairs of the two reviews took 233 active minutes, the wave's cards 357.
- The two frontend repairs of gate 3 took 8 and 6 minutes. They are small fixes, so they do not compare with the engine repairs of 27 to 50 minutes; but each agent got a sheet made from the review's JSON (place, C lines, repro, the refuter's evidence) and made its first edit within 2 minutes.
- CI's clippy on Linux refused a line that passed on the Mac: a change of `libc` calls runs `cargo clippy --target x86_64-unknown-linux-gnu -p nethacked-tui` first (83 s).
- sccache still hits 51% with its 10 GiB full.

## Wave 1 of M5a (2026-12-13, gate 0 to gate 1)

`pipeline_metrics.py` over the agents' transcripts; minutes, wall equals active (no idle gap).

| agent | model | wall | model time | full checks | crate tests | read code | to 1st .rs edit | tool calls |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| M5 batch Gear: G1,G2,G3 | opus | 72.5 | 37 | 6 | 12 | 14 | 4.8 | 257 |
| M5 batch Walk: W1,W2 | opus | 83.6 | 37 | 10 | 18 | 13 | 7.4 | 261 |
| M5 batch Sight: S1,N1 | opus | 90.1 | 37 | 11 | 22 | 8 | 3.2 | 264 |
| M5 batch Create: C1,C2,C3 | opus | 134.2 | 69 | 8 | 30 | 16 | 11.2 | 598 |
| Oracle X3 repair (Sonnet) | sonnet | 113.7 | | | | | | |
| Oracle O6 (Sonnet) | sonnet | 60.6 | | | | | | |
| M5 repair packs (Sonnet) | sonnet | 25.3 | 6 | | | | 0.5 | |
| M5 gate 1 merge and F1 (Sonnet) | sonnet | 64.5 | 14 | | | | 0.5 | |

What this says:
- The four Opus batches took 380 minutes for 7,854 C lines: 47% model, 22% crate tests, 13% reading code, 9% full checks. One whole-workspace test run in all.
- The first edit came after 3 to 11 minutes (target: 5). Create, the largest batch (2,172 C lines, three cards), was the slowest to start and to finish: it also repaired the tests of four other crates that its draws moved.
- The gate itself (five merges, F1, goldens, rows, `check-all.sh`) took 65 minutes on Sonnet. `check-all.sh` ran four times, because `cargo test` stops at the first failing test binary and the fixtures that `find_mac` broke showed up one family at a time. A `cargo test --no-fail-fast` before the full check would show them in one run.

## Wave 2 of M5a and gate 2 (2026-12-13 to 2026-12-14)

`pipeline_metrics.py` over the agents' transcripts (minutes and thousands of tokens), generated by the script with the columns of card K2: the old hand count agrees with it to the thousand.

| agent | model | wall | active | idle: limit | idle: bg | idle: msg | idle: unexpl | in (k) | cache read (M) | cache write (k) | out (k) | peak ctx (k) | full rewrites | gap before each (min) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| M5 batch Turn: T1,T2 | opus | 312 | 101 | 201 | 0 | 0 | 10 | 1 | 276 | 2,179 | 362 | 872 | 2 | 202,10.3 |
| M5 batch Death: D1,D2 | opus | 285 | 83 | 202 | 0 | 0 | 0 | 1 | 186 | 1,176 | 295 | 765 | 1 | 202 |
| M5 batch Pets: P1,P2 | opus | 323 | 121 | 202 | 0 | 0 | 0 | 1 | 165 | 4,416 | 266 | 717 | 6 | 201.8,10.6,14,11,15.4,10.5 |
| M5 batch Travel: V1,V2 | opus | 313 | 111 | 202 | 0 | 0 | 0 | 1 | 134 | 898 | 254 | 582 | 1 | 202 |
| M5 repair walk: F94 | opus | 224 | 22 | 202 | 0 | 0 | 0 | 1 | 83 | 494 | 103 | 271 | 1 | 202.1 |
| M5 gate 2 merge, joins and F2 (Sonnet) | sonnet | 299 | 24 | 275 | 0 | 0 | 0 | 0 | 15 | 431 | 51 | 226 | 1 | 275.1 |
| M5 repair main | opus | 236 | 236 | 0 | 0 | 0 | 0 | 1 | 128 | 2,440 | 219 | 578 | 4 | 0,0,16.2,16.5 |
| Speed F97 measure (Sonnet) | sonnet | 6 | 6 | 0 | 0 | 0 | 0 | 0 | 1 | 98 | 12 | 98 | 0 |  |
| orchestrator (the whole session, from 12-12 07:00) | opus | 3795 | 1134 | 476 | 1319 | 117 | 748 | 3 | 419 | 10,448 | 1,506 | 604 | 31 | 31 gaps, 0 to 296 min |

What this says:
- Idle was 62% of the wall time (1,294 of 2,091 minutes): the usage limit stopped every agent twice (about 16:00 and 23:50), and an agent outside the plan held gate 2 overnight (F98). The script now tells the causes apart: of the 1,294 idle minutes of the agents, about 1,285 are `limit` and 10 are unexplained, and nothing is `bg` or `msg`; the orchestrator's own 2,661 idle minutes split into limit 476, bg 1,319, msg 117 and unexplained 748.
- A batch agent of two cards reads 134 to 276 million cached tokens for 250 to 360 thousand written, and its context grows to 580 to 870 thousand. Every wait of more than five minutes (12 of 12) was followed by a full rewrite of the cache, because the cache of a subagent lived five minutes: Pets wrote 3.7 of its 4.4 million cache tokens that way. From 2026-12-14 the subagents' cache lives an hour (`subagentPromptCacheTtl`), and from wave 3 one agent runs one card and does not wait for `check-lane.sh`.
- The repair after the merges took 236 Opus minutes for 21 failing tests: about ten were one seed shift (every new game has a pet), five were `dmonsfree`, two asserted stubs that another lane had made real, and three were the seams the handoffs named. A trial merge when the lanes were done would have shown all of them while their agents still knew the code (card K3).
- One `cargo test --workspace` ran 299 test binaries for 1,910 seconds; 222 of them take less than a second, and the golden test took 694 seconds in one debug run and 31 in another. CI showed one failure of 21 because its test step stops at the first failing binary (card K1 adds `--no-fail-fast`).
- The turn was ten times slower after T2 (F97); two lookups fixed by a free model brought the round test from 520 to 202 ms.

## What the run costs (2026-12-18)

Dollars at list prices, counted request by request from the transcripts: the model of each request, cache writes at their own price (5-minute and 1-hour entries apart), each message once across sessions (a session continued in a new one copies its transcripts; the earlier session keeps the message). The owner pays a subscription, so a dollar here is a measure of how fast the limit is spent, not a bill. Card K5 puts this count into `pipeline_metrics.py`; the numbers below came from its prototype.

| session | what ran | dollars | cache write | cache read | output | orchestrator |
|---|---|---:|---:|---:|---:|---:|
| 12-09 | the first session (not looked into) | 124 | 35% | 32% | 32% | 52 |
| 12-09 to 12-13 | M2 to M5a wave 1 | 2,305 | 37% | 40% | 23% | 289 |
| 12-13 to 12-15 | M5a waves 2 and 3 | 474 | 24% | 63% | 13% | 62 |

- **The tables above rank by output tokens, and output is 13 to 23% of the cost of the two large sessions.** What costs is the context: every request reads all of it again at a tenth of the input price, and writes what is new at 1.25 times (2 times with the 1-hour cache).
- **Copies.** 1,135 requests of the third session's transcripts are copies from the second, and all 3,439 of a fourth are copies of the third. Counted per session, the third reads 618 dollars and its orchestrator 206: a third too much.
- **Wave 2 cost twice wave 1 per line.** The Opus batches of wave 1: 113 dollars for 7,854 C lines, 14.4 per thousand. The four batches of wave 2: 219 for 7,609, 28.8 per thousand. P3 alone, one card for one agent: 12.9 for 465, 27.7 per thousand, so one card per agent did not by itself lower the price. The difference is compaction: an agent of wave 1 that reached 367 thousand tokens compacted there (87 times in that session, down to about 57 thousand above its start), and no agent of waves 2 and 3 compacted at all; they peaked at 582 to 872 thousand. Why that session had a larger window was not found: no setting names one (the harness gives the full window, among other cases, to a session resumed past 400 thousand tokens).
- **What a smaller window would have cost** (a replay of the measured growth and waits of the six Opus agents of wave 2, 283 dollars as run; the replay with no limit gives 284): 178 at the default 367 thousand, 160 at 250 thousand, 155 at 200, 172 at 150. Per thousand C lines for the four batches: 28.8 as run, 16.8, 15.2. The 1-hour cache for agents costs more under a limit, 173 against 160 at 250 thousand: these agents seldom wait more than five minutes, and every written token costs 60% more. A replay is a model: it assumes an agent reads nothing again after a compaction.
- **What an agent starts with.** A `general-purpose` agent started at 29,393 tokens in a test launch (about 50 thousand with the brief in the real sessions): the skill list, the names of 517 deferred tools, the instructions of MCP servers, the instruction files. An agent type with four tools started at 4,270, with the six tools the workers use (Bash, Read, Edit, Write, Monitor, TaskStop) at 7,564. In the replay 35 thousand tokens less at the start takes the six agents from 160 to 141 dollars.
- **What fills the start of an interactive session here** (characters): skill list 29,604, of them 8,475 for the 97 skills of one plugin; deferred tool names 21,765; MCP instructions 15,292; instruction files 9,789; agent list 7,731; a SessionStart hook 3,769. Turning off, for this project only, the plugins and connectors it never uses took a headless start from 41,811 to 34,002 tokens.
- **What the context of a wave 2 batch was made of** (the cost of carrying each kind until the end): its own output 25%, code it read 16%, documents 11% (maps 9.5 dollars for 118 thousand tokens in 15 reads, briefs 8.3, the plan 3.2 in 13 reads), the start 8%, C 7%, the oracle 6%, crate tests 1%. A skeleton prints its function's part of the map, so the map was read twice.
- **One tool call per request**: 1.00 to 1.05 for every agent, Opus and Sonnet (1.3 to 1.67 for Opus between 12-12 07:58 and 12-13 12:00; the cause was not found). Each request reads the whole context again.
- **The orchestrator** re-wrote its whole context 44 times in the second session: 32 after compactions (34.3 dollars), 10 after a wait of more than an hour (18.8), 2 after a change of model (6.2). The replay of its own requests in the third session, from the first one after the copied history (58 dollars as run, average context 371 thousand): 36 with a window of 250 thousand.
- **Effort.** The Opus agents ran at `xhigh`; thinking is about 40% of the output of a port and 70 to 80% of a review finder's. Output being 13 to 23% of the cost, a lower effort saves a few percent at most: the owner's choice, not measured.

What changed on 2026-12-18: the agent types `porter`, `worker` and `chore` (`.claude/agents/`: six tools, no instruction files, window 250 thousand, 100 thousand for Haiku), the session's window in `.claude/settings.json`, and `brief.py` (it names the type, carries what a worker reads of `workflow.md` and the plan, and gives the map as an index). V3 is the first card to run this way. Read from its row: dollars per thousand C lines (wave 1 was 14.4), compactions, the context of the first request, tool calls per request.

### V3, the first card run this way (2026-12-18)

| Batch | Dollars | Requests | Dollars per request | Mean context | Peak | Compactions | Per 1,000 C lines | Per 1,000 Rust lines added | Requests per 1,000 Rust lines |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Wave 1, four batches | 113.39 | 1,003 | 0.113 | 227 to 245 thousand | 367 thousand | 18 | 14.4 | 4.3 | 38 |
| Wave 2, four batches | 219.31 | 1,620 | 0.135 | 390 to 554 thousand | 872 thousand | 0 | 28.8 | 14.1 | 104 |
| P3 | 12.90 | 152 | 0.085 | 236 thousand | 371 thousand | 0 | 27.7 | 11.2 | 132 |
| V3 (`porter`) | 14.78 | 282 | 0.052 | 124 thousand | 217 thousand | 2 | 47.5 | 12.1 | 231 |
| A1 (`porter`, the map of K6) | 4.75 | 84 | 0.057 | 113 thousand | 178 thousand | 0 | 13.0 | 7.1 | 126 |

- **A request costs half of what it did.** V3 started at 8,701 tokens, compacted twice and never passed 217 thousand; write 25%, read 46%, output 29% (thinking is 56% of the output, so about 16% of the card). It ran at `xhigh` on Opus 5.5, 50.9 active minutes. A dropped network stopped it once; the resume re-wrote the context for 0.32 dollars.
- **The card took twice the requests per line, so the price per line did not fall.** 311 C lines became 1,221 Rust lines in 24 files: a new kind of question, moved goldens with their proof, four traces. Per Rust line V3 costs what P3 and wave 2 did; per C line it is the dearest card so far. One card cannot tell the card from the setup: A1 is the next row.
- **What the requests were.** Of 287 tool calls, 243 searched or printed code (147 with `grep`, 57 in the C tree, 39 printed ranges), 28 ran `cargo`, 5 ran `c_logic.py` or `sheet_skeleton.py`. The map had no engine counterpart for any of the seven functions and, for `attack_checks` alone, a line of unmapped C names (`Detect_monsters`, `Underwater`, `S_EEL`, `M_AP_TYPE()`, `flags.confirm`, `context.forcefight` and more): the agent found each by search. The C callers of a function with no engine counterpart, with the Rust places of those callers, and an entry in `c_rust_map.toml` for each name a card had to find, are what would take requests away.
- **Tool calls per request (1.02) does not show batching.** 219 of V3's 220 search commands hold several commands: the agent batches inside one Bash call.
- **The lane check** passed 43 of 45 steps on V3's commit. `find-name-tests.py` took `match (&name, ..)`, a test of `Some`, for a test of a name (the variable is `label` now); `c_logic.py --check` is stale until the merge's `regen-generated.sh`, as for P3.

### A1, the first card on the map of K6 (2026-12-18)

A1 is the last row of the table above.

- **Per line A1 costs about half of V3.** 84 requests for 669 added lines in 11 files (514 of code, 155 of tests): 126 requests per 1,000 Rust lines against 231, and 7.1 dollars against 12.1. A request costs what it did in V3 (0.057 and 0.052), so the whole difference is the number of requests.
- **Fewer calls were searches.** Of 88 tool calls, 56 searched or printed code (40 with `grep` in the Rust tree, 11 in the C tree, 5 printed ranges), 14 ran `cargo`, 7 ran the project's tools. In V3 it was 243 of 287.
- **Twenty names were still found by search**: the `map:` section of the report (the glyph tests `glyph_is_monster`, `glyph_is_warning` and `glyph_is_invisible`, the species predicates `is_hider`, `hides_under`, `ceiling_hider` and `sticks`, `surface`, `is_pool`, `pmname`, `invisexplain` and more). They go into `c_rust_map.toml` when the lane is merged: most of them name code that only `lane/turn` has.
- **The count of C lines is about right.** The card's 364 lines count `do_mgivenname` (85 lines, ported by N1 before this card) and leave out `mhidden_description` (96 lines, ported here).
- **One card again.** A1 builds text and moved no golden and no trace; V3 added a kind of question and moved both. The two rows do not tell the map from the card. The next Opus port is the third row.
- **The run.** Start 9,099 tokens, mean 113 thousand, peak 178 thousand, no compaction; write 29%, read 39%, output 32% (thinking is 51% of the output); `xhigh` on Opus 5.5, 26.4 active minutes. The orchestrator's session ended 3.6 minutes into the run and stopped the agent; the resume re-wrote 97 thousand tokens for 0.50 dollars, inside the 4.75.
- **The lane check** on A1's commit (it covers V3 too) fails one step, `c_logic.py --check`: the index is stale until the merge's `regen-generated.sh`, as for P3 and V3. Every other step passes, `find-name-tests.py` among them.

## Wave 3 of M5a and gate 3 (2026-12-17 to 2026-12-18)

From `scripts/plan/pipeline_metrics.py` over this session's agents, at list prices. P3, Z1 and `pick_nasty` ran in the session before and are in the V3 table above.

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| Ports on Opus (`porter`): V3, A1, Q2 | 3 | 27.23 | 546 | peak context 216 thousand |
| Sonnet (`worker`): K5, K6, A2, Q1, T3, B1, Q3, K4, Q6, Q7 | 10 | 11.32 | 614 | Q1 3.88, the rest 0.29 to 1.18 each; K4 1.18 over 134 minutes, most of it builds |
| Gate 2 review, Fable | 10 | 75.08 | 787 | 18 confirmed (17 rows), 1 refuted: 4.17 dollars a confirmed finding |
| Gate 3 review, Fable, stopped on the limit | 4 | 7.78 | 55 | no finding |
| Gate 3 review, Opus 5.5 (`reviewer` type) | 6 | 26.25 | 588 | 10 confirmed, 3 refuted: 2.63 dollars a confirmed finding; first request about 11 thousand tokens, against 36 thousand without the type |
| A smoke run of the `reviewer` type | 1 | 0.12 | 2 | |
| Agents, together | 34 | 147.78 | | |
| The orchestrator (Fable, then Opus 5.5 from the gate 3 review) | 1 | 74.85 | 454 | peak context 364 thousand, 9 compactions |

- **Reviews were three quarters of the agents' money** (109 of 148 dollars); the ports were 27, the Sonnet work 11.
- **Fable against Opus on reviews:** the two diffs differ, so the price per finding is not a fair comparison. What the two runs show is the price of a request: 0.095 dollars on Fable, 0.045 on Opus.
- **Sonnet work stays cheap:** ten tasks for 11 dollars, none above 4.

After the gate: the repairs of the gate 2 and 3 reviews.

| Task | Model | Dollars | Requests | Note |
|---|---|---:|---:|---|
| Q4, the checks | Sonnet (`worker`) | 0.83 | 51 | turn replay 757 commands, 4,235 draws; a stop fails |
| Q5, the engine | Opus (`porter`) | 11.58 | 272 | 15 findings closed, 643 lines added; peak context 217 thousand, 1 compaction; turn replay 757 → 874 commands |

- **Q5 costs 0.77 dollars a closed finding**, against 2.63 to 4.17 dollars to find one in a gate review.

The review of the whole branch (R, Opus 5.5, 2026-12-18): 30.17 dollars over 8 agents and 729 requests for 18 confirmed findings, 1.68 dollars a finding; a first run lost to a network outage cost 4.00 more. Gate 3's review on Opus cost 26.25 for 10, gate 2's on Fable 75 for 18.

The repairs after R (2026-12-18): Q8 (Opus) 1.85 dollars, Q9 (Opus) 3.50, Q10 (Sonnet) 0.31, Q11 (Sonnet) 1.13; 6.79 dollars for 16 closed findings, 0.42 a finding, against 1.68 to find one.

## K4, one test binary for the engine (2026-12-18)

The 141 test files of `nethacked-sim` are modules of one binary, `crates/nethacked-sim/tests/all/main.rs`; a test is run by `cargo test -p nethacked-sim --test all <file>::<test>`. Measured on one machine, a clean `target` each time, one worktree on the base `444b14e3` and one on the commit after the move, with `RUSTC_WRAPPER=` (no sccache):

| Measure | Before (141 binaries) | After (1 binary) |
|---|---:|---:|
| `cargo test -p nethacked-sim --no-run`, cold | 35.2 s | 22.3 s |
| the same after a one-line change in `crates/nethacked-sim/src/lib.rs` | 12.4 s | 3.1 s |
| `target/debug` after that build | 3.0 GB (3,144,156 KB) | 0.86 GB (898,960 KB) |
| `cargo test --workspace` (sim built, the rest cold, sccache on) | 537 s | 241 s |
| test binaries of the workspace | 322 | 180 |
| tests that run | 3,084 passed, 0 failed, 14 ignored | 3,084 passed, 0 failed, 14 ignored |

- With sccache on, the cold build of the sim tests is no faster (30.2 s before, 32.3 s after): the cache holds the dependencies, and the 141 test crates are cheap to restore. The rebuild after an edit and the folder are the saving; they do not depend on the cache (12.4 against 2.6 s, 3.1 against 0.89 GB).
- The binaries that share the support files of `nethacked-sim/tests/all/support/` (four test files and `object_menus.rs` of `nethacked-agent`) read them from the new folder.

## Wave 0 and wave 1 of M5b, and gate 1 (2026-12-19)

From `scripts/plan/pipeline_metrics.py` over this session's agents (`--no-main`), at list prices.

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| Review of the plan, Opus (`reviewer`) | 8 | 23.25 | 463 | 57 confirmed, 10 partly, 1 refuted: 0.35 dollars a finding |
| Wave 0 on Sonnet (`worker`): K0, X0 → X1, O7, Z0, X2, X3 | 6 | 7.99 | 350 | X0 → X1 3.49 (one compaction), the rest 0.12 to 2.54 |
| Wave 0 on Opus (`porter`): H0 | 1 | 9.16 | 192 | 284 C lines; peak context 215 thousand |
| Gate 0 review, Opus | 8 | 21.25 | 455 | 27 confirmed, 1 refuted: 0.79 dollars a finding |
| Repairs after it: S1 (Opus), S2, S3 (Sonnet) | 3 | 4.66 | 192 | |
| Wave 1 ports, Opus (`porter`): H1 → H2, D1 → D2, G1 → G2, R1 → R2, M1 | 5 | 148.31 | 3,030 | 9,960 C lines: 14.9 dollars a thousand lines; each agent ran at the context ceiling (216 thousand) with 4 to 6 compactions, 93 to 133 minutes |
| I1, the meets of wave 1, Opus | 1 | 20.01 | 485 | 14 failing replays fixed, `burnarmor` ported; 76 minutes |
| Drafts of the wave 2 cards, Sonnet | 5 | 10.01 | 370 | |
| O8 and X4, Sonnet | 2 | 3.58 | 132 | |
| Review of the wave 2 cards, Opus | 8 | 27.85 | 572 | 71 confirmed or partly, 1 refuted: 0.39 dollars a finding |
| Plan fixes and the lane fixes of I1, Sonnet | 2 | 2.30 | 91 | |
| F1 and X5, Sonnet (main checkout) | 2 | 3.27 | 170 | F1 2.79 over 24 minutes (stubs out, cross-lane tests, T21, T22, F44); X5 0.47 |
| Agents, together | 51 | 281.60 | | |

- **The ports were 53% of the agents' money** (148 of 282 dollars), the reviews 26% (72), the Sonnet work 10% (29). In M5a's wave 3 the reviews were three quarters.
- **A thousand C lines cost 14.9 dollars on wave 1**, the low end of M5a's 14.4 to 28.8. Every port reached the context ceiling and compacted four to six times; the batch cap of 2,200 lines is about what one agent holds.
- **Reviewing a plan is the cheapest finding:** 0.35 to 0.39 dollars, against 0.79 at gate 0 and 2.63 to 4.17 in M5a's gate reviews. The wave 2 review's findings changed five cards' file split before any agent ran (card X5).
- **I1 cost 20 dollars** to make five lanes meet: 13% of the wave's ports.

## Wave 2 of M5b and the gate 2 merge (2026-12-19)

From `scripts/plan/pipeline_metrics.py` over this session's agents since the gate 1 tag (12:54 UTC), at list prices, and `scripts/plan/gate_metrics.py m5b-gate-1 HEAD`. S7 was still running (11.6 dollars so far).

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| Wave 2 ports, Opus (`porter`): E1, U1 → U2, U3 → W1, C1 → C2, Y1, L1 | 6 | 153.38 | 3,122 | 9,289 C lines by the cards: 16.5 dollars a thousand (wave 1: 14.9); each reached the ceiling (216 thousand) and compacted 2 to 6 times |
| Gate 1 review, round 1: four finders of two or three cards each | 7 | 26.71 | 607 | 6 confirmed: 4.45 dollars a finding; the finders ran out of context, one found nothing in 173 calls |
| Gate 1 review, round 2: seven finders of one card each (one rerun after the limit) | 15 | 52.83 | 1,058 | 15 confirmed, 1 refuted: 3.52 dollars a finding |
| Repairs after it: S4, S6 (Opus), S5, S8 (Sonnet) | 4 | 12.14 | 313 | 17 closed findings: 0.71 dollars a finding |
| Agents, together since gate 1 (S7 included) | 33 | 256.21 | 5,366 | the whole session, gates 0 to 2: 538 for the agents, 82 for the orchestrator (1,212 requests, 16 compactions) |

- **The weekly limit of Opus stopped wave 2 for 3.8 hours**: the five ports and six review finders idled 226 to 231 minutes each until the owner raised it. The session spent 620 dollars at list prices in one day.
- **A thousand C lines cost 16.5 dollars** (14.9 in wave 1, 14.4 to 28.8 in M5a). Ports need no change: they fill the 250 thousand window and compact.
- **A gate review finding cost 3.79 dollars** (79.54 for 21), five to ten times a finding of a plan review (0.35 to 0.39) or of gate 0 (0.79), and about what M5a's gate reviews cost (2.63 to 4.17). A finder of one card still read to the ceiling. The repairs closed them at 0.71 dollars each: the reviews pay, at a price.
- **The merges.** Files both sides changed since their merge base, for the five port merges of wave 2: 3 (engulf), 6 (muse), 8 (misc), 13 (cast), 21 (wizard); for the five of wave 1, 2 to 14. Of the ten, 9 touched the goldens' file, 9 `crates/nethacked-sim/tests/all/main.rs`, 9 `crates/nethacked-i18n/src/monster_lines.rs`, 5 `scripts/plan/c_rust_map.toml` and 5 the i18n `lib.rs`. The goldens were taken from our side every time and regenerated at the gate; the module lists kept both sides' lines. Card K1 lets git do both.
- **Failures after the merges.** Each lane passed alone; after all five, 17 tests of the engine failed: 10 written against another lane's stubs or behaviour (five `muse_misc_tests`, the archon's gaze, three `wizard_tests`, one `cast_tests`), 6 for four engine gaps the merge exposed (F173 to F176), 1 for the kit (F171). In wave 1 the meet (I1) cost 20 dollars for 14 replays. F176 had been excused under a card that does not own it.
- **What the measures could not say.** `gate_metrics.py` read nothing of the engine's one-binary `cargo test -q` log, its table of `check-all.sh` stamps says one step and 0 seconds for every run, and a repair card is priced by the C lines it cites (S7: 3,184). Card K1 fixes the three and adds two measures: the merges' overlap, and the dollars and limit idling per day.

## Gate 2 of M5b and the start of wave 3 (2026-12-19 to 2026-12-20)

From `scripts/plan/pipeline_metrics.py` over this session's agents, at list prices, and `scripts/plan/gate_metrics.py m5b-gate-1 f4aa2c4e`. E2 and Q1 were still running.

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| Gate 2 repairs: S7 (Opus), F2, K1 (Sonnet) | 3 | 17.40 | 514 | S7 13.66 for 10 closed (F173 to F176, GR10-7, -9, -10, -16, -18, -19); F2 2.86 for 3 and half of T23; K1 0.88 |
| Gate 2 review: six finders of one card or pair each, six refuters (`wf_196b4f9c-621`) | 12 | 35.77 | 884 | 15 confirmed, 2 refuted, 3 found twice: 12 rows (GR11), 2.98 dollars a row; the finders 31.06, the refuters 4.71 |
| Wave 3 so far: A1 done; E2, Q1 (Opus), T3, B1 (Sonnet) running | 5 | 17.06 | 445 | |
| The whole session, gates 0 to 2 and wave 3's start | | 687 | | 597 for the agents, 90 for the orchestrator |

- **A gate review row cost 2.98 dollars**, against 3.79 at gate 1: one finder per card or pair, not per two or three cards. Each of the six finders still peaked at 215 to 217 thousand tokens, the ceiling.
- **8 of the 12 rows are of four kinds a script finds:** a `not modelled` marker that names no owner or a stale one (GR11-2, -3), a replay filter that excuses differences and names no owner (GR11-5 to -7), a line C says through `You_hear` said without it (GR11-8, -9), a field the kit writes that no replay compares (GR11-4). 240 of the repo's `not modelled` and `not ported` markers name no owner (197 in plain comments, K2's count; a first grep that counted any text line gave 405). Card K2 makes the four kinds checks of the lane check, so a porter meets them in its lane, for cents, and the review's finders spend their window on the other kind: GR11-1, -10, -11, -12, read against C.
- **The merges after K1.** K1's merge: 2 files both sides changed. A1's merge (2a01f652): no conflict. No file recurs in more than half of the 10 merges since gate 1, where 9 of wave 1's and wave 2's 10 port merges shared the goldens and two module lists.

## The M5c spec and plan (2026-12-20)

From `scripts/plan/pipeline_metrics.py --since 2026-12-20T08:48` over this session, at list prices: the spec, the plan, its review and the fixes, 08:48 to 10:45 UTC. `--since` now cuts a transcript at that time; before, it dropped the orchestrator's row, whose session began a day earlier.

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| The orchestrator | 1 | 26.11 | 309 | 118 minutes, 71 active; 6 compactions, 7 full rewrites (4.38); cache writes 10.29 of the 26.11 |
| Review of the plan, Opus: four finders, four refuters (`wf_6329c2fc-f11`) | 8 | 26.20 | 538 | 47 findings, 34 confirmed, 13 partly, none refuted: 0.56 dollars a finding; the finders 17.62, the refuters 8.58 |
| The plan and spec fixes, Sonnet (`worker`) | 1 | 2.36 | 92 | 19 decisions applied in 28 minutes |
| Together | 10 | 54.68 | 939 | M5b's spec, plan and review took 83 minutes |

- **16 of the 47 findings were of two kinds the call graph answers:** a call into another lane that no card's line named or no stub stood for (10), and a call into a function of a later milestone that draws, where the card's trace parts from C (6). `call_tree.py --seams` now writes the lines, the stub table and the done ports' calls, `--seams-check` fails while the plan disagrees with them, and `docs/workflow.md` runs it before the review. The next plan review's finders need not look for them.
- **Writing the seams from the graph found what the hand had not:** markers naming M6 at `block_door`, `crawl_destination`, `sellobj` and `subfrombill` outranked the cards whose Ports lines name them, so the tool took the four for M6's. A card's Ports line now owns a function before any older marker. X1's hand-written table of the done ports' calls had 8 rows; the graph has 81 callees.
- **The orchestrator's cost is its context, not its output:** a mean of 158 thousand tokens a request and six compactions in two hours; writes were 39% of its dollars, output 24%. Plan prose went to a Sonnet worker at 2.36 dollars; wave 0 starts from a fresh session.
- **Making M5c's plan the latest exposed stale owners in tests:** four markers named M5b's cards (`G1`, `O7`, `S7`) or M5c with no card, and `check-exception-owners` failed. They were given live owners (F108, F179, the new F197 on Q3); a check that runs against the newest plan should run when a plan is added, not first at its gate.

## Gates 0 and 1 of M5c (2026-12-20 to 2026-12-22)

From `scripts/plan/pipeline_metrics.py --since 2026-12-20T10:45` over this session, at list prices, and `scripts/plan/gate_metrics.py m5c-gate-0 HEAD`, just before gate 1's `check-all.sh`. The whole is 436 dollars, 37 of them the first-person view's.

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| Wave 0: K0, X0, X1, D0, O1, X2 (Sonnet), H0, Q1 to Q3 (Opus) | 8 | 89.42 | 2224 | Q1 to Q3 59.21 in one agent with 9 compactions |
| Gate 0 review, four finders and four refuters | 8 | 28.10 | 681 | 46 of 47 findings confirmed: 0.61 dollars a finding |
| Gate 0 repairs: Y1 (Opus), Y2 (Sonnet) | 2 | 15.53 | 398 | 38 rows |
| Wave 1 ports: L1 L2, B1, S1, T1 V1, R1 C1 (Opus) | 5 | 164.21 | 3231 | 8,714 C lines: 18.8 dollars a thousand; 121 to 285 active minutes each |
| X3 (Sonnet) | 1 | 0.91 | 56 | |
| Gate 1 review, same form | 8 | 11.66 | 71 | 43 findings, none refuted, 40 rows: 0.29 dollars a row |
| Gate 1 repairs: Y3, Y4 Y5 (Opus), F1 (Sonnet) | 3 | 18.84 | 238 | 84 active minutes by Opus |
| Gate 1 chores (Haiku) | 2 | 0.07 | 62 | lane checks; rows, statuses, board and 12 checks |
| The orchestrator | 1 | 70.04 | 931 | 13 compactions, a mean of 155 thousand tokens a request |

- **One Sonnet card cost two Opus repairs.** X1 put the stub calls at the head of done ports, without C's conditions. Most rows of both reviews and Y1, Y4 (23 dollars with Y5) come from it. A stub call is part of the port: it goes where C has it, by a porter, or it is not written.
- **`--seams-check` passed while the calls were wrong:** it asks whether a port calls the stub, not under which condition. When Y4 took the false calls away it failed on `zap_dig` and `zap_over_floor`, whose branches with those calls are not ported.
- **Haiku does the gate's routine for cents,** and stopped where the brief told it to. `apply_rows.py` let the last report overwrite the statuses of an earlier one (GR15-2, -15, -16); that is the tool's gap, not the agent's.

## Gate 2 of M5c (2026-12-22)

From `scripts/plan/pipeline_metrics.py --since 2026-12-21T23:20:30Z` over this session, at list prices, just before gate 2's `check-all.sh`; A1 and Q4 had only started.

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| Wave 2 ports: L3, P1 P2, S2 (Opus) | 3 | 23.88 | 242 | 3,625 C lines: 6.6 dollars a thousand; 37 to 59 active minutes each, side by side |
| Gate 2 review, four finders and four refuters | 8 | 7.97 | 62 | 13 findings, none refuted, 11 rows |
| Gate 2 repairs: Y6 (Opus), F2 (Sonnet) | 2 | 4.83 | 94 | 9 rows and the cross-lane tests |
| Gate 2 chores (Haiku) | 1 | 0.02 | 20 | rows, map, findings |
| The orchestrator | 1 | 10.09 | 127 | 3 compactions |

- **A thousand C lines cost a third of wave 1's 18.8 dollars.** Part of it is the wave: smaller cards on helpers that wave 1 had made. The rest was not measured; the model changed within wave 1, so the two waves are no clean comparison.
- **11 rows against gate 1's 40.** Each brief of the wave said that a stub's call goes where C has it, under C's conditions, and no row of this review is of that kind.
- **The review's finders overlapped twice** (the credit lines' currency, the sale of a bag): two of four read the same card from two sides.

## Wave 3 and the final review of M5c (2026-12-22)

From `scripts/plan/pipeline_metrics.py --since 2026-12-22T02:35:36Z` over this session, at list prices, just before the release's `check-all.sh`. A1 started before gate 2 closed and is not in the table. The whole is 30 dollars.

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| Q4 (Opus) | 1 | 6.3 | 79 | 44 active minutes |
| N1, W1, Z1, Z2, Z3 (Sonnet) | 5 | 6.5 | 266 | 7 to 17 active minutes each |
| Final review, three finders and two refuters | 5 | 6.2 | 144 | 16 findings, none refuted, none in the engine |
| Final repairs: Y7 (Opus), Y8 (Sonnet) | 2 | 3.2 | 73 | 8 rows |
| The orchestrator | 1 | 7.9 | 91 | 3 compactions |

- **The engine had no finding; the clients and the records had all 16.** Four of them were one gap: the first-person scene read the live level where C shows the hero's memory.
- **An edit by the orchestrator passed its tests and failed clippy** (`dogmove.rs`), and a card's agent found it on its own base. A hand edit of the engine needs `cargo clippy` before its commit, as a card's does.
- **A `check-all.sh` started before the last two merges was stopped after 2 failures.** Both were real and cheap to find early; its remaining steps would have had to run again on the final tree.

## Gate 0 of M6a (2026-12-22)

At list prices, by `pipeline_metrics.py`; the orchestrator is not measured here.

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| Review of the plan and spec (Opus) | 8 | 8.9 | 65 | 42 findings before any code |
| K0, X1, O1, X2 (Sonnet) | 4 | 13.8 | 425 | tiles and stubs, 265 traces, their loader |
| H0 (Opus) | 1 | 11.1 | 97 | 55 helpers and C's timer queue |
| Review of the gate | 8 | 9.5 | 75 | 19 findings, 17 rows, none refuted |
| Repairs: Y1 (Opus), O2 (Sonnet) | 2 | 3.4 | 63 | 17 rows, 20 active minutes at most |

- **No row of the review was a stub called at the wrong place**, the main fault of M5c's waves 0 and 1: the port of the callee now makes the call.
- **A branch that climbs was the one fault with several faces** (Sokoban, Vlad's Tower): the engine counts its levels from the entry, C from the top. A helper that compares level numbers needs a test there.
- **Three script tests failed on the merged tree.** Two were old faults that no CI step ran until K0; the third was a table that a recording run overwrote. A tool that writes a shared table keeps the rows it does not own.

## Gate 1 of M6a (2026-12-22)

At list prices, by `pipeline_metrics.py`, from the tag of gate 0 to the run of `check-all.sh`.

| Group | Agents | Dollars | Requests | Note |
|---|---:|---:|---:|---|
| Ports of wave 1 (Opus) | 5 | 73.8 | 695 | 8,981 C lines, 42 to 152 active minutes each |
| Review of the gate | 8 | 13.0 | 91 | 30 findings, 27 rows, one refuted |
| Repairs: Y2, Y3 (Opus), I1 (Sonnet) | 3 | 14.0 | 212 | 27 rows, one of them in part, and the gate's shared tests |
| Rows and pages (Haiku) | 1 | 0.1 | 54 | 25 rows, 44 script checks |
| The orchestrator | 1 | 12.7 | 138 | |

- **A thousand C lines cost 8.2 dollars; in wave 1 of M5c they cost 18.9** (164 dollars, 8.7 thousand lines).
- **A stop table that cannot fail proves nothing.** 8 of the 14 rows of the water replays passed whatever the engine did. A row now names the exact count and a word of the difference, and an unused row fails.
- **`feeltrap` was missing at eight places and no card owned it**; `dosinkfall` had no owner either. Before a wave starts, each function its cards call needs a port or an owner.
- **The `map:` lines of two reports were refused whole**: short paths, and local names for arguments. The tool wants the path from the root and `{0}`.
- **One cause is still open** (GR19-26): what moved seeds 2 and 3 a second time in the merge. Four builds did not find it.

## Gate 2 of M6a (2026-12-22)

At list prices, by `pipeline_metrics.py`, from the tag of gate 1 to the start of wave 3.

| Group | Agents | Dollars | Active minutes | Note |
|---|---:|---:|---:|---|
| Ports of wave 2: D2, F1 and F2, L1 and T4 (Opus) | 3 | 39.7 | 56 to 86 each | digging and falling, fountains and thrones, locks and traps undone |
| Review of the gate | 8 | 10.6 | 1 to 5 each | 18 findings, 16 rows, one refuted, one double |
| Repairs: Y4 (Opus), I2 (Sonnet) | 2 | 4.3 | 21 and 23 | 16 rows and the gate's shared tests |
| Rows and pages (Haiku) | 1 | under 0.1 | 8 | 18 rows, 29 map lines |
| The orchestrator | 1 | 10.5 | | |

- **The worst defect was a reset that no card owned.** C's `reset_occupations` is called by the step, the drop and the engulfer; the card of the locks ported the lock and left the three callers. A context that lives over turns needs its callers named in the card.
- **`call_tree.py --calls` and `--seams-check` found 40 differences after the merge, and none was a missing behaviour**: markers without the callee in backticks, and helpers without a tag of the C function they stand for.
- **A test was enabled and committed without a run, and cost one full check.** An `#[ignore]` that comes off is a change of a test: run it before the commit.
- **`trial_merge.sh` builds the workspace anew in a temporary folder** (6 GB). For conflicts alone, `git merge-tree --write-tree` answers in a second.

## Gate 3 of M6a (2026-12-22)

At list prices, by `pipeline_metrics.py`, from the tag of gate 2 to the last full check.

| Group | Agents | Dollars | Active minutes | Note |
|---|---:|---:|---:|---|
| Q1 (Opus) | 1 | 14.3 | 105 | the markers of M6 without an owner |
| A1 and its repair, N1, B1, Z1 (Sonnet) | 5 | 7.4 | 11 to 41 each | the clients and the cleaning |
| A0 (Sonnet) | 1 | 0.6 | 9 | MCP over a port |
| LU1 (Sonnet) | 1 | 2.7 | 22 | the Lua interpreter of M6b, on its own lane |
| Final review, four finders and four refuters | 8 | 8.3 | 1 to 5 each | 16 findings, 13 rows, none refuted |
| Final repairs: Y5 (Opus), I3 (Sonnet) | 2 | 2.5 | 13 and 23 | 11 rows; one is left to M8, one was the orchestrator's |
| The orchestrator | 1 | 9.8 | | |

- **Two of the 13 rows were in the engine, the other 11 in the clients and the records**, as in M5c. The one of high severity was a client's: publishing an old action in a schema made its test-only argument public.
- **17 of the 18 rows the spec planned as ✅ stayed 🟡**: each names a part of a later milestone (steeds, the ball and chain). A plan's exit table has to subtract what the plan itself defers.
- **One C flag had become two fields, and the next caller set neither** (`u.umoved`). A field of ours that holds half of a C variable is a gap waiting for its third writer.
- **The disk stopped the work for some minutes**: builds of another project's session filled it. A full check needs 7 GB free before it starts.

## Gates 0 and 1 of M6b (2026-12-23)

At list prices, by `pipeline_metrics.py`, from the plan review of M6b to the review of gate 1. The orchestrator's row covers the whole run.

| Group | Agents | Dollars | Active minutes | Note |
|---|---:|---:|---:|---|
| Plan review, find and verify (Opus) | 8 | 9.1 | 2.0 to 5.3 each | four finders and four verifiers |
| Wave 0: K0, S1, O1, X0, X1, X2, S2, G1, L2 | 9 | 31.7 | 13.7 to 54.5 each | six on Sonnet, three on Opus |
| Gate 0 review, find and verify (Opus) | 9 | 11.4 | 1.0 to 8.1 each | five finders and four verifiers |
| Repairs: three Y0 | 3 | 6.4 | 14.5 to 63.9 each | one on Opus, two on Sonnet |
| Wave 1: D1, E1, L1, L3, R1, L4, M1, M2 (Opus) | 8 | 55.4 | 27.0 to 74.0 each | its merge failed the first full check |
| C1 and I1 (Sonnet) | 2 | 4.5 | 23.4 to 46.4 each | one of them a fix |
| Gate 1 review, find and verify (Opus) | 7 | 8.4 | 0.5 to 4.6 each | four finders and three verifiers |
| The orchestrator | 1 | 31.7 | | |

- **No finding of either review was refuted.** Gate 0's review gave 19 findings and gate 1's gave 3.
- **The first full check of the merged wave 1 failed in 5 of 74 steps, from three causes.** A constant visible only with the `oracle` feature broke every build without it, the page's too. Two page tests depended on the level a seed gives. A new test file had no CI step.
- **The engine's own tests showed none of it.** Every lane ran them, and they build with that feature.
- **The second full check (ec9f703f) passed all 74 steps.**
- **The total is $158.6 for 47 agents.** It leaves out C2, which is still running, and this page's own agent.

## Gate 2 of M6b (2026-12-23)

At list prices, by `pipeline_metrics.py`, from 2026-12-23T05:23:50 (the time of the tag `m6b-gate-1`) to the review of gate 2. The orchestrator's row covers the whole run since then.

| Group | Agents | Dollars | Active minutes | Note |
|---|---:|---:|---:|---|
| Card C2 | 1 | 27.6 | 171.8 | |
| Card V1 | 1 | 10.3 | 68.4 | |
| Card C3 | 1 | 6.7 | 64.3 | |
| Fix I2 | 1 | 1.7 | 89.8 | |
| Review, find:cutover | 1 | 2.8 | 5.8 | |
| Review, find:overview | 1 | 1.7 | 4.1 | |
| Review, find:arrival | 1 | 1.8 | 4.7 | |
| Review, verify:arrival | 1 | 0.4 | 1.1 | |
| Review, verify:overview | 1 | 0.5 | 1.5 | |
| Review, verify:cutover | 1 | 0.6 | 1.4 | |
| Repairs R2 and R3 | 1 | 12.3 | 100.0 | one agent; it also began R4, so this row was still growing |
| The orchestrator | 1 | 11.3 | | |

- **No finding of the review was refuted.** The review found 7 defects.
- **The work of repairing them and I2 found 6 more, GR24-8 to GR24-13 in `docs/findings.md`.**
- **check-all of 89f8f981 passed all 76 steps.** The test log of that run has 4506 tests: 4503 passed, none failed, 3 ignored.
- **`#[test]` went from 4231 at `m6b-gate-1` to 4236 at 89f8f981, and `#[ignore` from 4 to 3.**
- **A1, Q1 and R4 are still running and are not counted, and this page's own agent is left out.**

## Gate 3 and the release of M6b (2026-12-23)

At list prices, by `pipeline_metrics.py`, from 2026-12-23T16:11:55 (the time of the commit that the tag `m6b-gate-2` marks) to 22:25 UTC on the same day, when the figures were taken. The orchestrator's row covers the same window and was still growing.

| Group | Agents | Dollars | Active minutes | Note |
|---|---:|---:|---:|---|
| Agent A1 (Sonnet) | 1 | 2.3 | 47.1 | began before the window; counts from 16:11:55 |
| Fix Q1 (Opus) | 1 | 10.3 | 98.0 | the open items of the cards before |
| Repair R2 (Opus) | 1 | 5.5 | 39.0 | repairs of gate 2's review; gate 2 showed 100.0 minutes and $12.3 for R2 and R3, not reconciled with this row |
| Chore: gate 2 metrics (Haiku) | 1 | under 0.1 | 5.3 | |
| Browser B1 (Sonnet) | 1 | 2.1 | 29.8 | the page on the levels of C |
| Terminal N1 (Sonnet) | 1 | 1.9 | 56.5 | the terminal on the levels of C |
| Sim Z1 (Sonnet) | 1 | 2.8 | 66.2 | the cleanup and version 0.12.0 |
| Final review, find and verify (Opus) | 4 | 4.9 | 10.9 | two finders and two verifiers, of the engine and of the surface |
| Terminal R6 (Sonnet) | 1 | 1.1 | 23.5 | the screen and the APIs, from the final review |
| Repair R5 (Opus) | 1 | 2.3 | 23.3 | the engine, from the final review |
| Parity rows sweep M6 (Sonnet) | 1 | 2.8 | 10.3 | the parity rows after M6b |
| The orchestrator | 1 | 16.5 | 280.8 | still running at the measurement |
| Total | 15 | 52.5 | 690.7 | |

- **The release check passed.** check-all of 782e5b77 passed 75 of 75 steps, and 4,600 Rust tests passed, 0 failed, 3 ignored.
- **After main was merged in, 3 tests failed and were corrected.** The browser walk (`scripts/web-smoke.sh`) is not part of check-all, and it was found stale only at the release.
- **The wasm release build is 9,771,005 bytes at the end of the cleanup card, and 9,833,216 bytes in the released site.**
- **A save after 30 levels averages 5.58 MB over 12 seeds, and 200 bot games took 1.74 s.**
- **Parity is 177 present, 270 partial, 94 missing and 2 other, of 543 rows.**
- **The final review's findings are GR25-1 to GR25-10, and a probe after it found GR25-11.** Ten of the eleven are fixed. GR25-10, bones that bring back a quest artifact, is open for M8.
- **By model, the total is Opus 39.5, Sonnet 13.0 and Haiku under 0.1.**
- **The total is $52.5 for 15 agents and 690.7 active minutes.** It is a floor, because the orchestrator's row was still growing. This page's own agent is left out.

## M6c and the handbook, to v0.13.0 (2026-12-24)

At list prices, by `pipeline_metrics.py --since 2026-12-23T22:25 --by-model`, from 22:25 UTC on 2026-12-23, where the window of the M6b section ends, to 09:15 UTC on 2026-12-24, when the first agent of M7 began. The M7 agents and the agent that wrote this section are left out. The script cannot cut a row by time, so the orchestrator's row is cut at 09:15 UTC in a copy of its transcript; the whole row, as the script reports it, is in the note.

| Group | Agents | Dollars | Active minutes | Note |
|---|---:|---:|---:|---|
| Chore: M6b's last metrics (Haiku) | 1 | under 0.1 | 4.1 | started at 22:25 UTC, the window's start; kept, since the exclusions do not name it |
| Plan review of M6c (Opus) | 4 | 3.7 | 11.9 | two finders and two refuters, of the endgame and the world |
| Plan review of the handbook, h1 (Opus) | 2 | 1.4 | 3.7 | a finder and a refuter |
| Endgame state and oracle scenes (Sonnet) | 2 | 5.2 | 76.5 | Sim X1 and Oracle O1 on the endgame, started before M7; the M7 agents with the same names are left out |
| Handbook base, pages and calculator (Sonnet) | 4 | 8.2 | 163.9 | Book D1, Bookpage P1, Book D3 and Book P2 |
| Batches of cards (Opus) | 5 | 41.3 | 317.0 | Planes W1, End R1, Bridge B1, Music U1 and End E1 |
| Gate 1 review, find and verify (Opus) | 8 | 10.0 | 25.0 | GR26: the end, the handbook, the bridge and the planes |
| Fixes (Sonnet and Opus) | 4 | 10.2 | 113.3 | Surface F1, Markers Q1, Handbook repairs H2 and Cleanup Z1 |
| Final review, find and verify (Opus) | 5 | 6.3 | 12.2 | GR27: the surface, the way and the engine |
| Repairs Y1 and Y2 | 2 | 5.5 | 38.7 | charging (Opus) and corpses (Sonnet), the GR27 findings |
| The orchestrator | 1 | 26.6 | 324.4 | cut at 09:15 UTC; the whole row, uncut, is 350.6 minutes and $32.7 |
| Total | 38 | 118.4 | 1090.7 | the script's total line reads $119 |

- **The release check passed.** The check-all run at 1b2f81c1fb25 passed 75 of 75 steps, and 4,724 Rust tests passed, 0 failed, 3 ignored, in 160 test runs. At the M6b release the count was 4,600.
- **The tag v0.13.0 is on 9fa47842, the merge of PR #70, at 07:35 UTC.** The web build of that merge was made at 07:37 UTC.
- **The page-flow tests, the web smoke and the handbook smoke passed.** The node page-flow tests of step 75 ran 169 tests, with 169 passed and 0 failed. The web smoke has 113 ok steps and 0 page errors; the handbook smoke has 19 ok steps, and all steps passed.
- **The wasm of the release build is 10,200,594 bytes, and the view's wasm is 994,108 bytes.** Both are in `deploy/cloudflare/dist`.
- **The reviews found 17 things, and all 17 are fixed.** GR26, the gate 1 review of M6c, has 13 rows: 8 fixed by Q1 and 5 by H2, with 7 medium and 6 low, and 5 marked in part. GR27, the final review, has 4: 3 medium and 1 low, fixed by Y1 and Y2.
- **Parity is 185 present, 270 partial, 86 missing and 2 unsure, of 543 rows.** The M6b section had 177 present and 94 missing, so against that section the difference is 8 rows on each side.
- **By model, the rows of the cut run come to Opus $100, Sonnet $18 and Haiku under 0.1.**
- **Not measured: the orchestrator's share of M6c alone.** The cut at 09:15 UTC is the start of M7's first agent. Orchestrator work for M7 before that moment, and any M6c work after it, is in the wrong group. The orchestrator's model is blank in the table, so its share of the by-model line cannot be read off.
- **Not measured: the wasm against the M6b figure.** The M6b section does not say which file it measured, so no comparison is made.

## M7a, magic, to v0.14.0 (2026-12-24 to 2026-12-25)

At list prices, by `pipeline_metrics.py --since 2026-12-24T09:15 --until 2026-12-25T02:22:33 --json`, from 09:15 UTC on 2026-12-24, where the window of the M6c section ends and the first agent of M7 began, to the merge of the milestone's pull request. One agent of M6c's metrics, started inside the window, is left out. The findings, cards and replays are by `gate_metrics.py v0.13.0 v0.14.0` with the plan of M7a.

| Group | Agents | Dollars | Active minutes | Note |
|---|---:|---:|---:|---|
| State inventories before the plan (Opus) | 2 | 5.6 | 11.4 | |
| Plan review (Opus) | 4 | 5.0 | 11.0 | two finders and two refuters |
| State and oracle, wave 0 (Sonnet) | 3 | 17.5 | 356.4 | Sim X1,X2 and Oracle O1 and O2 |
| Port batches (Opus) | 6 | 138.5 | 872.1 | W1, C1, Q1 and G1, P1 and P2, S1, B1 |
| Frontends F1 and the handbook H1 (Sonnet) | 2 | 9.0 | 103.8 | |
| Gate 1 review, find and verify (Opus) | 9 | 11.8 | 27.3 | GR28 |
| Repairs Y1 and Y2 (Opus) | 2 | 20.3 | 116.7 | the GR28 findings |
| Final review, find and verify (Fable) | 6 | 39.4 | 86.1 | GR29 |
| Repairs Y3 (Opus) and Y4 (Sonnet) | 2 | 6.8 | 85.8 | the GR29 findings |
| Cleanup Z1 (Sonnet) | 1 | 2.3 | 39.1 | |
| The orchestrator | 1 | 34.6 | 554.6 | cut at the merge; it was idle 61 minutes waiting for a message, 274 unexplained and 139 asleep |
| Total | 38 | 290.5 | 2264.3 | Opus $221, Fable $39, Sonnet $31; cache write 47%, output 27%, cache read 26%, input under 0.1% |

- **The six port batches cost $138.5 for 13,782 C lines, $10.0 per 1,000 lines and 136 output tokens per line.** By batch: W1 $7.3 per 1,000 lines, Q1 and G1 $7.6, P1 and P2 $8.9, S1 $9.5, C1 $10.5, and B1 $53.5 (467 lines of the ball and the last fields of state).
- **The two reviews found 29 things, $1.76 each.** Gate 1 (Opus): 17 findings (2 high, 9 medium, 6 low), $11.8, $0.69 each. The final review (Fable): 12 findings (no high, 4 medium, 8 low), $39.4, $3.28 each. GR28-1 and GR28-11, the two high ones, were caught at gate 1.
- **The repairs and the cleanup closed 30 findings for $29.3, $0.98 each.** Y1 7 ($1.17 each), Y2 10 ($1.21), Y3 8 ($0.62), Y4 4 ($0.45) and Z1 1 ($2.26). Two tracker rows that are the same defects as two rows of GR29 are not counted again.
- **Of the recorded scenes, 1312 of 1379 replay whole (95.1%).** By table: B1 32 of 34, C1 119 of 129, G1 170 of 175, P1 127 of 133, P2 136 of 145, Q1 430 of 437, S1 74 of 78, W1 224 of 248. The tables did not exist at v0.13.0.
- **The Mac slept in the night, and the sleep is its own idle cause now.** It took 673 minutes from the active time of five agents (the orchestrator, F1, H1, Y1 and Y2), 133 to 139 minutes each. An agent's active time is not comparable with a section written before this one if the Mac slept in it.
- **The `#[test]` count went from 4460 to 4586, and `#[ignore` stayed at 3.** 41 tests were removed by name; the gate report lists each with its commit. No file was changed by both sides of more than half of the 35 merges in the range.
- **Parity is 212 present, 265 partial, 64 missing and 2 unsure, of 543 rows.** At v0.13.0 it was 183, 270, 88 and 2.
- **Not measured: the orchestrator's share of M7a alone.** Its row is one transcript for all the work in the window, the view's pull requests included if it worked on them.

## M7b, characters, to v0.15.0 (2026-12-25)

At list prices, for the window `--since 2026-12-25T02:22:33` of `pipeline_metrics.py`, from 02:22:33 UTC on 2026-12-25, where the window of the M7a section ends, to 13:29:05 UTC, the merge of pull request #84. The findings, cards and replays are by `gate_metrics.py v0.14.0 v0.15.0`.

| Group | Agents | Dollars | Active minutes | Note |
|---|---:|---:|---:|---|
| K0 and other tools (Sonnet) | 1 | 1.2 | 13.5 | the metric tools |
| Plan review (Opus) | 6 | 7.2 | 50.8 | |
| State and oracle, wave 0 (Sonnet) | 4 | 17.0 | 251.0 | Sim X1, X2 and Oracle O1, O2 |
| Port batches (Opus) | 5 | 110.7 | 761.1 | R1, E1 and E2, L1 and K1, A1 and A2, D2 and D1 |
| Gate 1 review (Opus) | 9 | 13.5 | 29.7 | GR30, 17 findings |
| Repairs Y1 and Y2 (Opus) | 2 | 14.1 | 105.8 | the GR30 findings |
| Frontends, F0 page flow tests and F1 (Sonnet) | 2 | 4.9 | 63.6 | |
| Final review (Fable finders, Opus refuters) | 6 | 33.7 | 77.2 | GR31, 8 findings |
| Repair Y3 (Opus) | 1 | 4.9 | 32.9 | the GR31-1 to GR31-5 findings |
| Repair Y4 (Sonnet) | 1 | 1.7 | 34.2 | the GR31-6 to GR31-8 findings |
| Cleanup Z1 (Sonnet) | 1 | 1.6 | 29.7 | |
| Inventories for M7c (Sonnet) | 2 | 2.6 | 9.2 | |
| The orchestrator | 1 | 37.2 | 372.5 | wall 668 minutes, of which 296 idle |
| Total | 41 | 250.3 | 1831.2 | Opus $188.8, Fable $32.5, Sonnet $29.0; cache write 45%, cache read 27%, output 27%, input 0% |

- **The five port batches cost $110.7 for 11,864 C lines, $9.3 per 1,000 lines.** By batch: Food (E1, E2) $7.5 per 1,000 lines on 2,987 lines, Scrolls (D2, D1) $7.4 on 3,206 lines, Roles (R1) $10.8 on 2,249 lines, Light (L1, K1) $11.3 on 1,196 lines, and Arti (A1, A2) $12.0 on 2,226 lines. The batch dollars in gate_metrics add to $110.7, while its own total for the batches is $110.6; the difference is rounding.
- **Cost per finding.** The gate 1 review found 17 (GR30-1 to GR30-17) for $13.5, $0.79 each. The final review found 8 (GR31-1 to GR31-8) for $33.7, $4.21 each. The repairs for gate 1 (Y1 and Y2) cost $14.1 together, $0.83 each over the 17; the fix commits for GR30-1 to GR30-17 are ancestors of the Y1 and Y2 merges. The repairs for the final review (Y3 and Y4) cost $6.6 together, $0.83 each over the 8; the commit messages put GR31-1 to GR31-5 on Y3 and GR31-6 to GR31-8 on Y4. The cleanup Z1 closed 1 finding for $1.6. The split between Y1 and Y2, and per repair for Y3 and Y4, is not measured: the repair table in gate_metrics gives closed counts only for Z1, with none for Y3 and Y4. No refuted finding is recorded in the sources, so refutations are not measured.
- **Of the recorded scenes, 2112 of 2207 replay whole (95.7%).** At v0.14.0 it was 1312 of 1379 (95.1%). By table at v0.15.0: A1 76 of 94, A2 44 of 51, B1 32 of 34, C1 120 of 129, D1 76 of 79, D2 155 of 160, E1 176 of 186, E2 74 of 74, G1 173 of 175, K1 36 of 38, L1 79 of 80, P1 127 of 133, P2 137 of 145, Q1 434 of 437, R1 66 of 66, S1 77 of 78, W1 230 of 248. A1, A2, D1, D2, E1, E2, K1, L1 and R1 have no count at v0.14.0.
- **The `#[test]` count went from 4586 to 4710, and `#[ignore` stayed at 3.** gate_metrics lists 24 tests removed by name, each with its commit. The v0.15.0 test run had 4977 tests in 171 binaries: 4974 passed, none failed and 3 were ignored. The window had 17 whole-workspace test runs.
- **Idle time was 306 minutes of 2137 wall minutes across the 41 agents, by cause:** 191 unexplained, 92 in background work, 23 waiting for a message, 0 at a usage limit and 0 asleep. There was no sleep in this window.
- **Parity is 234 present, 265 partial, 42 missing and 2 unsure, of 543 rows.** At v0.14.0 it was 212, 265, 64 and 2.
- **Not measured:** the refuted count of each review, the split of the Y1 and Y2 closed findings between the two repairs, and the split of the plan review between finders and refuters.

## M7c, forms, riding and tools, to v0.16.0 (2026-12-26)

At list prices, for the window of `pipeline_metrics.py` from 13:29:05 UTC on 2026-12-25, where the window of the M7b section ends, to 02:20 UTC on 2026-12-26, the merge of pull request #92. The tests and the replays are by `gate_metrics.py v0.15.0 v0.16.0`.

| Group | Agents | Dollars | Active minutes | Note |
|---|---:|---:|---:|---|
| Plan review (Fable finders, Sonnet refuters) | 6 | 25.7 | 56.0 | |
| State and oracle, wave 0 (Sonnet) | 3 | 17.1 | 274.2 | Sim X1 and X2, Oracle O1 and O2 |
| Port batches (Opus) | 4 | 66.3 | 491.2 | T2, L1 and S1, T1 and T3, H1 and H2 |
| Gate 1 review (Fable) | 9 | 66.4 | 152.0 | GR32, 11 findings |
| Repairs Y1, Y2 and Y3 (Opus) | 3 | 32.4 | 307.6 | the GR32 findings and the markers of M7 still in the code |
| Frontends F1 and F2 (Sonnet) | 2 | 2.9 | 81.4 | F2 also closed GR33-10 to GR33-13 |
| Final review (Fable) | 8 | 46.8 | 103.5 | GR33, 13 findings |
| Repair Y4 (Opus) | 1 | 4.9 | 55.3 | GR33-1 to GR33-9 |
| Cleanup Z1 (Sonnet) | 1 | 3.4 | 67.6 | |
| Metrics of M7b (Haiku) | 1 | 0.0 | 5.0 | under five cents |
| The orchestrator | 1 | 26.0 | 431.9 | |
| Total | 39 | 292 | 2026 | Fable $138, Opus $130, Sonnet $24; cache write 41%, output 34%, cache read 25% |

- **The three reviews cost $138.9, 48% of the release, and twice the port batches ($66.3).** In M7b the reviews were $54.4 of $250.3 (22%).
- **A finding of gate 1 cost $6.04 with Fable and $0.79 with Opus at M7b's gate 1.** Here 11 findings for $66.4, there 17 for $13.5. The diffs are not the same, so this compares the prices and not the quality of the two models. The final review cost $3.60 a finding (13 for $46.8), M7b's $4.21.
- **Of the recorded scenes, 2878 of 2977 replay whole (96.7%).** At v0.15.0 it was 2112 of 2207 (95.7%). A scene that ends at a death which C's debug hero outlives is `dies` since F2 and no longer `whole`; that took 16 rows out, and it is why D2, E1 and E2 went down.
- **The `#[test]` count went from 4710 to 4831, and `#[ignore` stayed at 3.** Four tests were removed by name, each with its commit in the report of gate_metrics.
- **Idle time was 832 of 2858 wall minutes:** 494 in background work, 250 unexplained, 88 waiting for a message, none at a usage limit and none asleep.
- **The full check of the released commit took 2590 seconds, against 602 to 1216 on a free machine the day before.** A first run was stopped by the system for want of memory: other sessions' builds and an iOS simulator ran beside it.
- **Parity is 251 present, 253 partial, 37 missing and 2 unsure, of 543 rows.** At v0.15.0 it was 234, 265, 42 and 2.
- **The page's wasm grew by 4.7%, from 11,980,076 to 12,542,524 bytes.** A save after 28 to 29 levels grew by 0.2%.
