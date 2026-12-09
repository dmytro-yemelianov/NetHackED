# Logic map, single mechanics core, lean workflow, and M1

Design, 2026-12-09. Supersedes the execution model of
[the autonomous parity run](../../plans/2026-10-07-autonomous-parity-run.md) and
[its process controls](../../plans/2026-10-07-parity-process-optimization.md).
The [roadmap](../../roadmap.md) milestones and the [parity tables](../../parity/README.md) stay.

## Intent

NetHackED aims at parity with the NetHack 5.0 C source. The October run made
progress too slowly and at too high a token cost to ever get there. This design
changes the three things that set the price of every ported mechanic, and then
uses the new shape to deliver roadmap milestone M1.

## What was measured

| Fact | Number | Source |
|---|---|---|
| Micro-units accepted in the busiest day | 6 in 14 h; 12 of 18 commits were approvals | `git log` 2026-10-13 |
| One unit's model passes | contract, contract review, implementation, implementation review (about 100K uncached input tokens each for the last two) | process doc, SAVE1 |
| Queue growth | 16 accepted sub-units registered 31 new open ones; 0 of 53 families closed | run ledger |
| Mechanics written twice | legacy route `crates/nethacked-sim/src/actions/` and world code, 15.9K lines; owner runtime `src/owner_persistence/`, 35.6K lines plus 14K of tests; no shared code for, e.g., opening a door | `wc`, `grep` |
| Context loaded by every agent | `MEMORY.md` 59 KB, run ledger 145 KB, process docs 71 KB | `wc -c` |
| C logic ever extracted mechanically | tables only (`scripts/extract/`, 1,029 lines); function bodies were read by agents each time | repo |
| Size of the C logic | 5,087 functions; 1,599 carry mechanics (an RNG draw, a player message or a prompt); 2,640 RNG draw sites; 4,700 message sites; 349 prompt sites | regex spike, 2026-12-09 |
| Rust coverage of those 1,599 | 177 referenced (11%, a lower bound) | same spike |
| Prompts asked mid-action | 285 of 349; only 64 are a leading item or direction choice | same spike |

The spike was a throwaway 150-line regex script. Its numbers are approximate and
its grouping of files into areas was done by hand.

## Decisions already made by the owner (2026-12-09)

1. Work runs as three file-disjoint lanes with an orchestrator and subagents.
2. Goldens are updated at most once per milestone. The pull request lists what
   changed and why. Merging the pull request is the approval.
3. PR #24 is merged first. M1 starts on a fresh branch from `main`.
4. The owner runtime is parked. The single mechanics core is the legacy route,
   `SimulationWorld::step_player_action`.
5. C may be built and run as a test-time oracle. It never ships, is never linked
   into any product binary, and its source is never committed.
6. Order: logic map, then single core and API, then M1, with the oracle spike in
   parallel.

## Goals, non-goals, anti-goals

**Goals**
- G1. A logic map generated from the C source, kept in the repo, whose coverage
  table is the distance-to-goal figure.
- G2. One mechanics core behind one small API that all frontends use, with a
  prompt protocol that can also ask mid-action.
- G3. The seven M1 scope items work the same in the terminal and the browser.
- G4. A workflow where one slice costs one worker pass and a milestone costs one
  review.
- G5. Priced recommendations from three throwaway spikes: the C oracle (S1),
  c2rust on a few mechanics files (S2), and the `rust-anything` record-and-diff
  loop on the C dice (S3).

**Non-goals**
- Porting mechanics beyond M1 scope.
- Deleting the owner runtime or the kernel, owners, persistence, resources,
  owner-services, timers, inputs and workflows crates.
- Reviving `EffectAst` as an intermediate form for mechanics. It stays as it is.
- Automatic C-to-Rust translation in the product. Spikes S2 and S3 only
  measure what the tools can do; nothing they produce is merged.
- Whole-game trace equality with C. It needs C level generation, which is not
  ported.
- Persistent C inventory letters. Prompts map letters to inventory order for now.

**Anti-goals** (a result that does any of these has failed)
- Per-unit contract files, JSON ledgers or evidence archives come back.
- A mechanic is implemented in two places.
- A parity row turns ✅ without a test that encodes the C behaviour.
- C executes in, or ships with, the product.
- The orchestrator reads code or diffs.

## Approaches considered

**How to run the work.** (A) Three lanes that own disjoint files, in waves:
picked, fastest without merge conflicts. (B) Seven vertical slices in sequence:
simplest, about three times the wall-clock, every worker loads all three layers.
(C) Seven vertical slices in parallel: all of them edit
`crates/nethacked-tui/src/main.rs` and `web/play/play.js`; rejected.

**What the core is.** (A) Keep both routes: every mechanic costs double;
rejected. (B) Start from scratch: about 90% of the mechanics are unwritten either
way, and it discards 1,886 tests, the goldens, the C data pipeline and five
frontends; rejected. (C) One core in place, owner runtime parked: picked. A
fourth option, hosting the whole world as a single owner so the kernel stays in
use, was not evaluated.

**How logic is extracted.** (A) Agents read C each time: the October cost.
(B) A static map from the compiler's syntax tree: picked. (C) Express mechanics
as effect lists (`EffectAst`): it would mean rewriting the existing 24K lines of
mechanics; rejected.

**How exactness is checked.** Reading only, or a test-time C oracle. The oracle
is allowed; a spike prices it before anything is built on it.

## Design

### Part 1. Logic map

A script in `scripts/extract/` (working name `c_logic.py`), in the same family as
`c_tables.py`. It only parses C. It never compiles or runs it.

- **Input.** The local `NetHack-5.0.0/` tree (gitignored), tag
  `NetHack-5.0.0_Released`, parsed with the tree's own default configuration
  headers, as the spike did.
- **Finding the tree.** Lane worktrees do not contain the gitignored tree.
  `c_logic.py` and `c_tables.py` read the path from the `NETHACK_SRC`
  environment variable and default to `<repo>/NetHack-5.0.0` as today
  (`c_tables.py:18`). The orchestrator gives every worker the absolute path of
  the tree in the main checkout. clang is `/usr/bin/clang` on the dev machine.
- **Parser.** The clang syntax tree (`-ast-dump=json -fsyntax-only`). Where a
  file cannot be parsed, for example because a build-generated header is
  missing, the script falls back to the spike's regex method for that file and
  marks the file as fallback in the output. Python standard library only.
- **Per function.** File, line range, callees, RNG draw sites in source order
  (function and bound expression), message sites (function and format string),
  prompt sites (kind), the state it writes (fields of `u`, `struct monst`,
  `struct obj`, the level grid and `flags`/`context`, shown on its port sheet),
  and the C tags its `switch` statements dispatch on (`AD_FIRE`, `WAN_STRIKING`).
  Reads are left for a later card that needs them.
- **Grouping.** By area, through a small checked-in file that assigns every
  `src/*.c` file to one area (start from the spike's seven; the script fails on
  an unassigned file). By command, for slice cards: the mechanics functions a
  command-table entry reaches, bounded so that hub functions do not pull in
  everything.
- **Join with Rust.** A C function counts as *referenced* when non-test Rust
  code cites it (`file.c:line` inside its range, or `file.c function`), and as
  *tested* when a test cites it. New code cites C at function level:
  `// C: zap.c dozap`.
- **Outputs.** A generated coverage page in `docs/parity/` (totals, per area,
  per file: mechanics functions, referenced, tested). A compact machine-readable
  index under `data/nethack-5.0/`, sorted and stable, at most about 1 MB. A
  `--check` mode run by CI. A `--card <command|function|file>` mode that prints
  a slice-card skeleton.
- **Port sheets.** `--sheet <function>` prints, from the syntax tree, the
  function's branches, RNG draws (including draws inside conditions), messages,
  state writes and calls, in source order. A worker ports from the sheet and
  opens the C file only for the lines the sheet points at. A 2026-12-09 spike
  produced such a sheet for `mhitm_ad_fire` with a six-line stub for the
  build-generated `nhlua.h`; eight mechanics files parsed with no errors.
- **Per-tag handlers.** The map lists the C handler families that are already
  one function per tag (39 `mhitm_ad_*`, 25 `peffect_*`, 23 `seffect_*`, 22
  `trapeffect_*`, 35 `use_*`) and the switch cases keyed by a tag (`AD_`,
  `WAN_`, `SPE_`, `POT_`, `RIN_`, `AT_`, `PM_`, ...). For a tag family it can
  print Rust handler stubs and the dispatch table, each stub carrying its sheet
  as a comment. It also extracts the message strings as a catalog. It does not
  write handler bodies.
- **Flags.** The map marks C god functions (long, or many draws, such as
  `m_initweap` with 92) and functions that branch on "is this the hero"
  (194 such tests in 27 files), so a port splits the first and folds the second.
- **CI.** The docs job checks out all of `src/` and `include/` instead of a
  hand-kept file list (the list caused the 2026-10-12 failure). CI does not run
  clang: the parse result is committed as the index, and `--check` only
  refreshes the Rust join against it, so clang versions cannot make it flaky.
- **Done when.** Every `src/*.c` file is parsed or flagged; totals are in the
  range the spike found (about 5.1K functions, about 1.6K with mechanics); the
  coverage page is committed; `--check` is wired; the card for `dozap` is in the
  pull request as a sample.

Referenced is not the same as ported exactly. The coverage page says so.

### Part 2. Single core and API

**2.1 One core.**
- `AgentSession` (`crates/nethacked-agent/src/session.rs`) holds a
  `SimulationWorld` and steps it with `step_player_action`, as it did before
  commit `18ea159` (that commit is the reference for the reverse change: 13
  frontend and agent files, +446/−242).
- `crates/nethacked-sim/src/owner_persistence*` moves behind a cargo feature
  `owner-runtime`, off by default. `nethacked-kernel`, `nethacked-owners`,
  `nethacked-persistence` and `wat` become optional dependencies of that
  feature. The 25 test files that use it are gated on the feature.
- CI does not build the feature. Its tests are no longer kept green.
- Before the switch, the worker runs the existing facade oracle tests and lists
  anything the owner route does that the legacy route does not. Differences are
  reported, not ported silently. The list goes into `docs/status.md` and the
  pull request. It does not pause the run unless a difference removes something
  an M1 item or a frontend relies on; then the orchestrator stops and asks.
- E0 keeps the public signatures of `AgentSession` as they are now
  (constructors return `Result`, `world()` stays), so no frontend file changes
  in wave 0. Today only the browser binding uses `AgentSession`; the terminal
  steps `SimulationWorld` directly. If a compile-only edit in a frontend cannot
  be avoided, E0 makes the smallest one and lists it in its report.
- All three goldens run on the legacy route (`arena::run_seed_games` and
  `step_player_action`), not through `AgentSession`. E0 must leave them
  unchanged; a change is a bug.
- `cargo test --workspace` green is the exit gate of every wave, wave 0
  included.
- The terminal frontend moves onto `AgentSession` in wave 1 (T1). `arena` and
  `demo` keep calling the core directly.

**2.2 API.** In `nethacked-agent`, on `AgentSession`. No new crate.

```text
command(cmd: Command, answers: &[Answer]) -> Reply

Reply   = Done { events, messages, observation }
        | Ask(Prompt)          nothing applied, no time passes, no RNG consumed
        | Refused { message }  no time passes

Prompt  = { id, text, kind }     text is the whole localized C prompt line
kind    = Item { verb, candidates, all }   C getobj
        | Direction                        C getdir
        | Position                         C getpos
        | YesNo { choices }                C y_n, yn_function, ynq, ynaq
        | Text                             C getlin
        | Menu { items, mode }             C select_menu
Answer  = the matching value for each kind, or Cancel
```

The plan fixes the Rust names
([m1-core-loop](../plans/2026-12-09-m1-core-loop.md), tasks E0b and E0c).

- `Command` names the C command-table entries (`zap`, `quaff`, `look`,
  `glance`, `whatis`, `prevmsg`, ...). A shared default key map from C sits next
  to it. Frontends turn device events into keys, look the key up, send the
  command and draw the reply. They hold no game rules.
- Each prompt carries a stable id (C function and site), so answers can be
  validated, logged and replayed.
- `Ask` is implemented so that a missing answer leaves the world untouched:
  leading prompts are resolved before the action is built; a mid-action prompt
  runs the step on a clone of the world and discards it. The world is one
  cloneable value with its RNG inside, so this is deterministic.
- M1 needs only leading prompts and read-only commands. The reply and answer
  shapes are fixed now so that the first mid-action prompt (M2 or later) does
  not change the API. No mid-action plumbing is built in M1.
- E0 defines all six prompt kinds as types and implements `Item` (with the C
  `?` and `*` listings), `Direction` and `Text`. In wave 1 the frontends draw
  `Item`, `Direction`, `Text` and `YesNo`, and answer any kind they cannot draw
  with `Cancel`. In wave 2 they draw `Position` (for `;` and `/`) and a
  pick-one `Menu` (C 5.0 opens `/` with a menu, `pager.c` `dowhatis`).
- `ActionAst` stays the core's input and the replay format. MCP, JSON-RPC and
  GraphQL keep their current `step(ActionAst)` surface.
- Read-only queries: `observation()`, `inventory()`, `messages()`,
  `look_here()`, `farlook(coord)`, `whatis(symbol)`.
- The browser binding exposes the command call and the key map as JSON. The
  existing `step(action, arg)` export stays for `web/js/game.js` and the pack
  tools.

**2.3 What M1 adds behind the API.** The authoritative list of M1 scope is the
seven bullets under M1 in `docs/roadmap.md`:

1. map memory, so explored tiles stay drawn;
2. item prompts in the terminal, the same as the browser;
3. look commands `;` `:` `/` and "You see here";
4. message history `^P`, and every message shown;
5. monsters and objects drawn with their C glyphs;
6. doors blocking diagonal moves;
7. the `z` command choosing which wand to zap.

Each gets at least one API-level test. The table below says where each lives.

| Item | Where it lives | C reference |
|---|---|---|
| Map memory | remembered glyph grid per level in `SimulationWorld`, `#[serde(default)]`; updated after each hero step from the field of view | `display.c` |
| Glyphs | monsters from the extracted `glyph` field; object classes and terrain extracted by `c_tables.py`; one shared `glyph_at` used by the ASCII renderer, the terminal and the browser | `drawing.c:24` `def_oc_syms`, `defsym.h` |
| Message history | ring buffer in the session, default length 20 | `options.c:7177`, `cmd.c:164` |
| "You see here" | derived by the session after a move onto objects; not a sim event, so event-log goldens do not change | `invent.c:4104` `look_here` |
| Look commands `:` `;` `/` | read-only session queries; `;` asks a `Position`; `/` asks a `Menu`, then a `Position` or a symbol | `invent.c:4319`, `pager.c:657`, `pager.c:2322`, `pager.c:2329` |
| Item prompts and wand choice for `z` | command layer builds the existing `ActionAst` variants, including `ZapSelectedWand`; candidates come from each command's C `getobj` callback. `Esc` at the zap direction keeps today's "Never mind."; C spends the charge there ("glows and fades"), so the `z` row keeps that note | `invent.c:1752` `getobj`, `cmd.c:3958` `getdir`, `zap.c` `dozap` |
| Doors block diagonal moves | the core, for the hero and for monsters | `hack.c:1147`, `hack.c:1212`, `hack.c:4073`; `mon.c` `mfndpos` |

The door rule is the only M1 change to mechanics. The core has no single
neighbour function today: the hero moves in `actions/movement.rs` `handle_move`,
monsters decide steps at about nine `is_passable` call sites in `monsters.rs`,
and `DijkstraField` (`nethacked-core/src/pathfinding.rs:76`) tests cells, not
moves between cells. E2 therefore adds one shared "may step from A to B" rule
and routes those sites through it, and the arena bots' path search with them
(a refused move passes no time, so a bot that kept choosing one would loop
forever). In C a closed door is auto-opened before the diagonal test, so in
practice the hero is stopped only at an open door. The dungeon generator places
no doors today (only quest levels have them), so the goldens may not change and
players will meet the rule once level generation places doors. That is a medium
slice, not a one-line fix. The unmerged October branch `feat/m1-core-loop` already
has the rule for the hero and monsters (`3eed816`, goldens green on today's
`main`), so E2 ports it and adds the arena bots.

Vision (line of sight) is not in M1. Its parity row stays 🟡, and the roadmap's
M1 exit line is corrected to say so.
It changes movement, so the golden fingerprints change; the pull request lists
them. The goldens hash event
logs and run results, not the serialized world, so the memory field should not
move them. A fingerprint change that no mechanics change explains is a bug.

### Part 3. Lean workflow

One page, `docs/workflow.md`, replaces the run contract and the process doc.

- **Unit.** A slice of a roadmap milestone: a group of parity rows. Never a
  single C branch.
- **Card.** At most 40 lines: goal, rows, C functions (from `--card`), files the
  worker may edit, API it provides or consumes, test command, done criteria.
- **Loop.** Card, then code and tests, then commit. One worker pass.
- **Tests.** At the public API (`AgentSession` or `step_player_action`). Aim for
  no more test code than product code. No per-unit test archives.
- **Status.** ✅ needs a test that encodes the C behaviour. 🟡 is allowed with a
  one-line note of what is missing. Gaps never become new units.
- **Checks.** The worker runs its targeted tests, `cargo fmt` and clippy on the
  crates it touched. The full gate is CI, once per wave.
- **Review.** One independent review per milestone, by a model that wrote none
  of the code, over the milestone diff. One repair pass.
- **Stop rule.** Two failed repairs of the same defect: the worker stops and
  reports.
- **Report.** At most 15 lines: commit, tests run and result, rows to change,
  gaps left 🟡, anything blocked.
- **State.** `docs/status.md`, at most 60 lines. The orchestrator reads that
  file, the cards, the reports and the CI result, and nothing else.
- **Shared files.** Workers do not edit the parity tables, `docs/status.md` or
  `Cargo.lock` outside the engine lane. The orchestrator applies row changes
  from the reports and regenerates the summaries.
- **Git.** Each lane works in its own worktree off the milestone branch. The
  orchestrator merges lane branches at the end of a wave and pushes the
  milestone branch so CI runs. It opens the pull request. It never merges it.
- **Agent files.** `AGENTS.md` shrinks to at most 40 lines and points at
  `docs/workflow.md` and `docs/status.md`. It no longer tells agents to load
  `MEMORY.md`. `MEMORY.md`, the run ledger and the two October process docs get
  an "archive, do not load" header. The ledger's `run_state` becomes `stopped`.
  The 31 open sub-units of the October run (15 families, most of them P11a)
  become 🟡 notes on their families' rows.

**Models.** Fable is used for this planning only, never in the run.
Orchestrator: Opus. Engine lane and oracle spike: Opus. Terminal lane, browser
lane, logic map, the c2rust and rust-anything spikes, and archiving the October
run: Sonnet. Wave chores (row edits, regenerating summaries): Haiku. Review:
Opus in a fresh context that saw none of the implementation. The worker models
are a proposal; the owner can change them.

### Part 3a. Code shape

The live code (parked runtime, infra crates, generated files and tests
excluded) has 1,392 functions; 105 are longer than 60 lines, 14 longer than
200, 4 longer than 400. Eighteen files exceed 600 product lines. M1 touches
four of the worst: `handle_move` (324 lines), `step_monsters` (396), the
terminal's `main` (291) and `render` (222) in a 1,353-line `main.rs`, plus the
540-line `web/play/play.js`.

- **Caps.** A new or changed function stays within 60 lines. A new or changed
  product file stays within 500 lines. Generated code, data tables and a
  dispatcher that only routes (one line per arm) are exempt.
- **Ratchet, then split.** A touched function or file that is already over
  the cap must end no longer than it started. A slice that changes more than
  about twenty lines of one first splits it: behaviour unchanged, tests and
  goldens unchanged, in its own commit titled `split: ...`. The change follows
  in a second commit. Review skips pure moves. M1 splits the terminal's
  `main.rs`, `play.js`, `handle_move` and `step_monsters` this way.
- **Only what you touch.** No drive-by refactors. A lane splits only files it
  owns.
- **Shape of ported mechanics.** One handler per C tag behind a dispatch table,
  as C itself does. The hero and monsters share one handler; where C's three
  branches differ, the difference is explicit in the handler. A C god function
  is ported as a dispatcher plus per-case handlers or data rows, never as one
  Rust function.
- **No second copy.** Before writing a helper, the worker searches the core for
  one. The pairs `wand.rs` / `wand_legacy.rs` and `item_lifetime.rs` /
  `item_lifetime_legacy.rs` are untangled or explained by E0.
- **Check.** A small script reports functions and files over the caps among the
  files a branch changed against `main`. CI runs it. Existing offenders do not
  fail until someone touches them.

### Part 3b. Context and caching

- **Fresh orchestrator.** The run starts in a new Opus session that reads the
  plan and `docs/status.md` and nothing else. It does not continue the planning
  conversation. It can be restarted at any wave boundary from
  `docs/status.md` alone.
- **No polling.** The orchestrator waits for completion notices. It never tails
  logs or re-reads state in a loop.
- **Worker input.** A worker gets its card and a pointer to `docs/workflow.md`.
  It reads only the files and line ranges the card lists. Files over 400 lines
  are read by range. C is read through port sheets. If something is missing
  from the card, the worker reports it instead of exploring.
- **Read once, append only.** A worker reads what it needs at the start and
  does not re-read a file it has just edited. Command output is kept short
  (quiet test runs, the last lines only). Nothing large is pasted into context
  twice.
- **What the cache actually rewards** (checked against the Claude Code and API
  docs on 2026-12-09). Each agent caches its own loop: a cache read costs about
  a tenth of normal input or less, a write 1.25 times. A subagent's cache lives
  5 minutes and every request refreshes it. Switching model, effort or fast
  mode, and compaction, throw the cache away. Sharing a prefix between sibling
  subagents is documented only for workflow fan-outs with the same model,
  effort, agent type, tools and working directory; our lanes differ in model
  and worktree, so the design does not count on it.
- **Rules that follow.** One model and one effort level for an agent's whole
  life. No tool call inside a worker runs longer than 5 minutes: workers run
  targeted tests, the full gate runs in CI. Slices are sized so that no agent
  reaches compaction; a slice that would is split.
- **Repairs.** A fix needed straight away goes to the agent that wrote the
  code, while its cache is warm. A fix that arrives later (after review) goes
  to a fresh agent with the finding and the file ranges, because resuming a
  cold agent pays to rewrite its whole context. A new slice always gets a fresh
  agent and a handoff note of at most 20 lines from the previous worker in the
  lane.
- **Cheapest sufficient model.** See Models above.
- **Hub.** Workers do not call the portfolio hub or write the journal. The
  orchestrator posts progress once per wave.
- Small functions and files are also a context rule: an agent that must load a
  1,300-line file to change ten lines pays for all of it on every turn.

### Part 4. Order of work

Lanes own files:

| Lane | Owns |
|---|---|
| Engine | `crates/nethacked-{sim,agent,core,data,i18n,types,arena,dungeon}`, `data/`, `scripts/extract/c_tables.py` and `gen_rust.py`, `Cargo.lock`, the golden test |
| Terminal | `crates/nethacked-tui` |
| Browser | `crates/nethacked-wasm`, `web/play` |
| Logic map (wave 0 only) | `scripts/extract/c_logic.py`, its inputs and outputs, `scripts/check-code-shape.py`, the CI workflow file |
| Chores (main checkout) | `docs/parity/*.md`, `docs/status.md`, `AGENTS.md`, archive headers |

All user-visible prompt and message text comes from the engine lane, already
localized. A frontend that needs a new string lists it in its report.

| Wave | Agents (parallel) | Delivers |
|---|---|---|
| Prep | orchestrator; C0 | PR #24 merged on 2026-12-09 (`7cb876c`). Branch `feat/m1-core` from `main`; this design and the plan committed; `docs/workflow.md`, `docs/status.md`, slim `AGENTS.md`; C0 archives the October run |
| 0 | L1a map and coverage, then L1b sheets, cards, stubs and the shape check; E0a one core, then E0b command API core (prompts, message history), then E0c key map from C and the remaining commands; T0 splits the terminal's `main.rs`; W0 splits `play.js`; spikes S1, S2, S3 | coverage page; one route; API that frontends can build on; three spike reports |
| 1 | E1a memory, C glyphs and one shared screen, then E1b look queries and "You see here"; T1 and W1 move their frontends onto the API with prompts and `^P` | prompts identical in both frontends; wand choice for `z` |
| 2 | E2 ports the October door commit (`3eed816`, never merged), routes the arena bots through it and splits `handle_move` and `step_monsters`; T2 and W2 draw the screen, the position cursor and the look commands | the rest of M1 |
| Review | R | findings; one repair pass per lane; rows, summaries and coverage regenerated; pull request opened |

Nineteen agent runs (each slice sized to finish without compaction), at most
three repairs, and four short Haiku chores at wave ends.

**S1, the oracle spike.** Throwaway. It builds the C game as a library from the
local tree (`sys/libnh`, `win/shim`) outside the repo, drives one small scripted
scenario, and logs RNG draws (function, bound, result) and messages. It shows
one end-to-end comparison for one small mechanic, with Rust replaying the
recorded draws. It reports how scenarios are set up in C, how many of the 149
RNG call sites in the core would need an injectable source, what CI would need,
and a price for making it a standing gate. It writes a report under
`docs/plans/`. It adds no product code.

**S2, the c2rust spike.** Throwaway. It transpiles four files (`rnd.c`,
`hacklib.c`, `zap.c`, `uhitm.c`) and reports what comes out: `unsafe` counts,
how globals and `struct monst *` look, whether it compiles, and whether a
transpiled game could serve as a Rust-only oracle.

**S3, the rust-anything spike.** Throwaway. The installed `rust-anything`
(3.3.0) analysed the tree on 2026-12-09: 113 of 130 `src/` files "keep in C",
46 of 150 exports bridgeable, because its C bridge takes plain arguments and
NetHack passes structs and globals. The one clean fit is the dice: `rnd.c` and
`isaac64.c`. S3 ports them with its record, diff and gate loop and reports
whether C's random stream can be reproduced exactly in Rust. Adopting that
stream would move every golden, so S3 changes nothing in the core.

## Done when

- The coverage page is generated, committed and checked by CI.
- The default build has one route and `cargo test --workspace` is green.
- Each of the seven M1 scope items has an API-level test in `nethacked-agent`
  and works in both frontends; each lane's report says how it was exercised.
- M1 rows are ✅ or 🟡 with a note; the pull request lists golden changes.
- One review is done and its findings are closed or listed.
- The three spike reports each give a price and a recommendation.

## Risks and what would change the plan

- clang may not parse some files without build-generated headers. The per-file
  fallback keeps the map complete; many fallbacks would mean adding stub headers.
- The owner route may do something the legacy route does not. E0 reports it;
  the owner decides whether to port it.
- Parking lets the October kernel work go stale. Accepted by the owner.
- The browser page and the WebAssembly binding change together; the site
  deploys from `main` on merge.
- If the spike shows the oracle is expensive, exactness stays read-and-test and
  later milestones are priced accordingly.

## Left to the builder

Type and field names, the memory data structure, the key map contents, the
format of the index and the coverage page, how command reachability is bounded,
test names, and how each frontend draws a prompt.
