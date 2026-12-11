# M2 Progression and Endings Implementation Plan

> **For agentic workers:** this plan is run by the *Run protocol* below: one
> orchestrator, lane subagents, one review at the end. Do not wrap tasks in a
> per-task review loop (`superpowers:subagent-driven-development`); the M1
> design rules that out. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver roadmap milestone M2 (hero progression and endings) with a
standing C oracle that checks each ported mechanic against recorded C draws.

**Architecture:** A local kit records C traces; Rust replays them through C-named
draws on `SimulationWorld`. The sim lane ports `exper.c`, `attrib.c`, the
hero-side turn loop and the death path; the agent lane builds the session side
(save, endings flow, status line, repeat counts) on the M1 command API; the
frontends store saves and high scores and draw what the engine gives them.

**Tech stack:** Rust workspace (cargo), Python 3 standard library, C (clang,
make, Lua 5.4.8) for the local oracle kit only, wasm-pack, browser ES modules.

**Spec:** [`docs/superpowers/specs/2026-12-10-m2-progression-endings-design.md`](../specs/2026-12-10-m2-progression-endings-design.md).
Worker rules: [`docs/workflow.md`](../../workflow.md).

## Global Constraints

- Milestone branch `feat/m2`, cut from `main` at `f8e2350` or later. Lanes work in
  `.worktrees/<lane>` on `lane/<lane>`.
- `$NETHACK_SRC` is the absolute path of `NetHack-5.0.0/` in the main checkout. It is
  read-only, not in the repo, never committed. Every worktree has a symlink
  `NetHack-5.0.0` to it. Only the oracle kit builds or runs C, under
  `~/.cache/nethacked-oracle/`. Product code and CI never compile or run C.
- Models: O1, the agent lane, S0b and S1a–S2b on Opus; S0a, C1 and the terminal
  and browser lanes on Sonnet; Cw on Haiku; the review (R step 1) on Fable, as
  the owner asked for reviews on 2026-12-10. Repair and CI-fix agents use the
  slice's model. The orchestrator runs on the owner's session model. One model
  and one effort level per agent.
- No new crate dependency outside the sim lane (`Cargo.lock` is the sim lane's).
  A slice that needs one stops and reports.
- In a report's `rows:` lines, append `(engine only)` to a row that needs no
  frontend work; Cw uses it to decide ✅.
- `file:line` numbers in the cards were taken before wave 0 moved code; find
  the code by name (`grep -n`).
- Read C through the logic map before reading a C file raw: first
  `python3 scripts/extract/c_logic.py --card <command or function>` (what it
  reaches, from the syntax tree), then `--sheet <function>` for each function
  you port. `sed` on a C file only for what a sheet leaves out.
- Never write a C message or prompt from memory. Copy it from
  `data/nethack-5.0/logic-messages.tsv` (every message call in C with its
  text: `grep -P '\t<function>\t' data/nethack-5.0/logic-messages.tsv`) or
  from a trace.
- Lane ownership:
  - Oracle: `scripts/oracle/`, `tests/oracle/`.
  - Sim: `crates/nethacked-{sim,core,data,types,dungeon,arena}`, `data/`,
    `scripts/extract/{c_tables,gen_rust}.py`, `Cargo.lock`,
    `crates/nethacked-agent/tests/golden_determinism.rs`,
    `crates/nethacked-i18n/src/hero.rs`.
  - Agent: `crates/nethacked-agent` (not the golden test), the rest of
    `crates/nethacked-i18n`.
  - Terminal: `crates/nethacked-tui`.
  - Browser: `crates/nethacked-wasm`, `web/play`, `web/js`, `web/index.html`,
    `scripts/build-cf.sh`.
  - Chores (main checkout): `docs/`.
  - `crates/nethacked-py` and `crates/nethacked-pack` belong to no lane. A change
    that breaks them is a bug of the slice that made it.
- The sim lane only adds public API. If a sim change would break a caller in
  another lane's crate, the slice stops and reports.
- New enum variants that frontends match on (`Command`, `PromptKind`, `Reply`)
  are added in wave 0 only (A0a, A0b). Those two slices may add the minimal
  match arms in `crates/nethacked-tui` and `crates/nethacked-wasm` that keep
  them compiling, and nothing else there.
- Goldens (`crates/nethacked-agent/tests/golden_determinism.rs`) may change in
  S1a, S1b, S1c, S2a and S2b only. Such a slice updates the expected values
  in its commit and lists each family's old and new value and the cause in its
  report. Anywhere else a changed fingerprint is a bug to report.
- `ActionAst` is not changed. The MCP, JSON-RPC and GraphQL `step(ActionAst)`
  surfaces and the wasm `step(action, arg)` export keep working.
- All user-visible game text comes from the engine, localized (English and
  Ukrainian). The sim lane's new strings go in `crates/nethacked-i18n/src/hero.rs`
  as `impl Messages` functions; the agent lane's go anywhere else in that crate.
  Frontends hold no game text and no game rules.
- Tables are never typed by hand (`scripts/check-no-static-tables.sh`): they come
  through `c_tables.py` and `gen_rust.py`. Ukrainian translations of extracted
  names go in `crates/nethacked-i18n/data/*.uk.tsv`.
- Code shape: a new or changed function is at most 60 lines, a new or changed
  product file at most 500. Files already over the cap that M2 touches:
  `sim/world.rs` 2,330, `sim/actions/stairs.rs` 1,700, `sim/actions/items.rs`
  1,133, `agent/commands.rs` 913, `sim/combat.rs` 778, `wasm/lib.rs` 764,
  `sim/progress.rs` 595. A touched file or function over the cap must end no
  longer than it started; new code goes in new files. Splits go in their own
  `split: ...` commit. Every slice that changes `.rs` or `.js` runs
  `python3 scripts/check-code-shape.py --base origin/main` before committing.
- New hero or session fields are `#[serde(default)]` with a load test that
  deletes the key from a saved JSON.
- Python scripts use the standard library only and run as `python3`.
- New code cites C at function level: `// C: attrib.c exerchk`.
- Wave exit gate, run by CI on the pushed milestone branch:
  `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`;
  `cargo test --workspace --exclude nethacked-py --locked`;
  `cargo build -p nethacked-wasm --target wasm32-unknown-unknown --locked`; the docs job.
- Commit subjects start with `feat:`, `fix:`, `split:`, `test:` or `docs:` and end
  with the attribution lines your harness gives you.

## Review Focus

Inputs the spec implies and a person will hit. Each has a test in the task in
brackets.

1. A save restored in a fresh session and played on equals never having
   saved; a truncated file, another format version, or random bytes are refused
   with a message and nothing else changes. [A0a]
2. Dying in the middle of a repeat count or an occupation (`20s` while a
   monster attacks; eating while hit) ends the game once: no further turn runs,
   and the end flow starts. [S2b, A2]
3. Dying while wearing an amulet of life saving: the hero lives, the amulet is
   gone, no end flow; a second death ends the game. [S1a]
4. A high-score list that is missing, empty or garbled: the game still ends
   normally and a fresh list is written. [A1a, T2, W2]
5. A terminal narrower than 80 columns, or a long name or rank: the status
   lines are cut as C cuts them and nothing panics. [A1b, T2]

---

## Run protocol (orchestrator)

You read this plan, `docs/status.md`, worker reports and CI results. You never
read code or diffs. Find a task's line range with
`grep -n '^## \|^### ' docs/superpowers/plans/2026-12-10-m2-progression-endings.md`.

- **Tick.** Each time you wake (start, an agent's completion notice, a CI
  result, a restart), make one pass, then end the turn:
  1. Read `docs/status.md`. If a wave gate is in progress, continue it from its
     first unfinished step and do nothing else this tick.
  2. For each agent that finished: save its reply verbatim to
     `~/.cache/nethacked-m2/reports/<slice>.md` and set the slice's row (state,
     commit, a one-line note). A reply of `stopped` is recorded as `blocked`.
  3. Dispatch every `todo` slice whose predecessors are `done` (the one before
     it in its lane, and the slice named in its *after* note) and whose previous
     wave's gate is green. Mark it `running` first.
  4. When every lane slice of the wave is `done`, run the wave gate. A `blocked`
     lane slice holds the gate until the owner answers.
- **Cross-lane edge.** Before dispatching a slice with an *after* note, merge
  the other lane into its worktree:
  `git -C .worktrees/<lane> merge --no-edit lane/<other lane>`. The lanes own
  disjoint files, so this is clean; a conflict means ownership was broken: stop
  and ask.
- **Concurrency.** At most five agents at once.
- **Dispatch, lane slice.** One `Agent` call per slice,
  `subagent_type: general-purpose`, `model` as the task says. Prompt, verbatim
  apart from the blanks:

  ```text
  You are the worker for slice <ID> of NetHackED milestone M2.
  Worktree: <absolute path> (branch <branch>). C source: NETHACK_SRC=<absolute path>.
  Read docs/workflow.md, then in docs/superpowers/plans/2026-12-10-m2-progression-endings.md
  read lines <a>-<b> (Global Constraints) and <c>-<d> (your task). Read nothing else first.
  Handoff from the previous slice in your lane: <its handoff lines, or "none">.
  Handoff from the slice you depend on in another lane: <its handoff lines, or "none">.
  Extra step from the orchestrator: <text, or "none">.
  Do the steps in order. Commit in your worktree. Do not push.
  Reply with the report format from docs/workflow.md and nothing else.
  ```
- **Strings.** A report's `strings:` lines go, as the `Extra step` line, to the
  next agent-lane slice dispatched (or to the agent repair in R).
- **Failure.** On `blocked`, do not design a fix. If the report names one small
  concrete cause and the agent finished less than five minutes ago, send it one
  instruction of at most five lines (`SendMessage`). Otherwise dispatch a fresh
  agent of the same model with the report as the handoff, at most once per
  slice. After that the slice stays `blocked`: write the question under
  *Waiting on the owner* in `docs/status.md`. Slices that depend on it wait;
  the rest go on to the end of the wave.
- **Wave gate.** In the main checkout:
  1. Merge each lane with work in the wave (`git merge --no-ff lane/<lane>`). A
     conflict means ownership was broken: stop and report.
  2. Dispatch Cw with the wave's `rows:` lines, each prefixed with its slice id,
     and wait for it.
  3. Push `feat/m2`. Wait for CI with one background command:
     `until id=$(gh run list -b feat/m2 -c "$(git rev-parse HEAD)" -w CI --json databaseId --jq '.[0].databaseId') && [ -n "$id" ]; do sleep 10; done; gh run watch "$id" --exit-status >/dev/null; echo "ci=$? id=$id"`.
  4. Red CI: fast-forward the owning lane's worktree to `feat/m2`, dispatch a
     fresh agent of that lane with `gh run view <id> --log-failed | tail -40`
     as the handoff; when it reports `done`, merge, rerun Cw with no rows, push
     and wait again. A second red run at the same gate: stop and ask the owner.
  5. Green: record the gate in `docs/status.md`, post one progress note to the
     portfolio hub, fast-forward every lane worktree
     (`git -C .worktrees/<lane> merge --ff-only feat/m2`) and start the next wave.
- **GitHub.** Push only `feat/m2`. If `gh api repos/{owner}/{repo} --jq .permissions.push`
  prints `false`, run each `gh` write as the owner:
  `GH_TOKEN="$(gh auth token --user "$(gh repo view --json owner --jq .owner.login)")" gh ...`.
  Never print a token; never switch the active account.
- **Restart.** Resume from `docs/status.md` and the saved reports alone. A slice
  marked `running` with no live agent is dispatched again with this handoff: "an
  earlier worker may have left commits or uncommitted work in the worktree; run
  `git status` and `git log --oneline feat/m2..HEAD` first and continue from there".

| Wave | Sim | Agent | Oracle and frontends |
|---|---|---|---|
| Prep | | | P |
| 0 | S0a → S0b (after O1) | A0a → A0b | O1 · W0 |
| 1 | S1a → S1b → S1c | A1a (after S1a) → A1b (after S1c) | T1 · W1 |
| 2 | S2a → S2b | A2 (after S2b) | T2 · W2 |
| Review | | | R, repairs, Cw, pull request, V |

---

### Task P: Prep (orchestrator)

Every step can be rerun: skip what already exists.

- [ ] **Step 1.** On a clean `main` that contains `f8e2350`: `git switch -c feat/m2`
  (or `git switch feat/m2` if it exists and contains `origin/main`).
- [ ] **Step 2.** Create `crates/nethacked-i18n/src/hero.rs`:

  ```rust
  //! Hero progression and endings messages. Owned by the sim lane (M2).
  use crate::{Locale, Messages};

  impl Messages {}
  ```

  and add `mod hero;` next to `mod commands;` in `crates/nethacked-i18n/src/lib.rs`
  (remove the `use` line if clippy flags it unused). `cargo build -p nethacked-i18n -q` passes.
- [ ] **Step 3.** In `docs/roadmap.md`, M2: replace the *Exit criteria* paragraph with
  the spec's *Exit* list (rows by name) followed by "Golden fingerprints are
  updated on purpose; the pull request lists each cause."; mark M2 "· L · in progress".
  In `docs/workflow.md`, change "in the slice whose card says so" to "in the
  slices whose cards say so; the milestone's pull request is the one update to
  `main`". In `docs/status.md`, replace *Next* with the wave table above as a
  status table (slice, lane, model, state `todo`, commit, note).
- [ ] **Step 4.** Commit the spec, this plan, `hero.rs`, `lib.rs`, the roadmap,
  workflow and status as `docs: M2 design, plan and lanes`. Push with `-u origin`.
- [ ] **Step 5.** For each of `oracle sim agent terminal browser`:
  `git worktree add .worktrees/<lane> -b lane/<lane>` unless it exists, then
  `ln -sfn "$NETHACK_SRC" .worktrees/<lane>/NetHack-5.0.0`. Check `.worktrees/`
  is in the file `git rev-parse --git-path info/exclude` names.
  `mkdir -p ~/.cache/nethacked-m2/reports`. Set P to `done` and start wave 0.

### Task O1: Oracle kit and traces (Opus, lane `oracle`)

**Files:**
- Create: `scripts/oracle/README.md`, `scripts/oracle/rnglog.patch`,
  `scripts/oracle/driver.c`, `scripts/oracle/build.sh`, `scripts/oracle/record.py`,
  `scripts/oracle/scenarios/<name>.lua` and `<name>.script`,
  `tests/oracle/README.md`, `tests/oracle/traces/<name>.trace`
- Read: the spike report `docs/plans/2026-12-09-oracle-spike.md` (all of it) and
  the spike's scratch `~/.cache/nethacked-spikes/oracle/` (`c-rnglog.patch`,
  `driver/driver.c`, `driver/run.sh`, `driver/open.script`, `open-1.log`)

**Interfaces — produces:** the trace format, written down in
`tests/oracle/README.md`, which S0b parses:
- header lines `# <key>: <value>`: `scenario`, `role`, `race`, `gender`, `align`,
  `St Dx Co In Wi Ch` (St as C prints it, e.g. `18/50`), `hp`, `hpmax`, `pw`,
  `pwmax`, `xl`, `exp`, `dlvl`, `nutrition`, `moves` (the turn counter at the
  first recorded command), `luck`, `encumbrance` (C's tier name),
  `debug_flags` (`mongen=<on|off> hunger=<on|off>`), `setup` (the Lua file name);
- body lines, in C's order: `rng <fn>(<args>)=<result> @<caller> <file>:<line>`
  (outer calls only, as the spike logs them), `msg <text>`, `ask <text>`,
  `menu <text>`, `win <text>` (text-window lines: tombstone, DYWYPI lists,
  high scores), `cmd <what the script sent>`.

**Decisions:**
- `build.sh` copies `$NETHACK_SRC` to `~/.cache/nethacked-oracle/nh` when missing,
  applies `rnglog.patch`, runs the spike's build steps 2–4 (including the second
  `make` and the link fixes), and lays out the playground (step 5). It is
  idempotent. macOS only; it says so and exits on Linux.
- `record.py <scenario|--all>` deletes stale lock files, runs the driver with the
  spike's options (step 6), and writes the trace. A scenario whose result C
  rolls is recorded as numbered runs (`door-open-01` …).
- Scenarios, endings first (they may fail because `done()` ends the process;
  if one cannot be recorded, say which and why in the report and go on):
  `die-jackal-dywypi` (die to a monster, answer `y` to every DYWYPI question,
  keep the tombstone and the high-score text), `quit-dywypi`, `escape-dl1`;
  `door-open` (13 runs, as the spike); `levelchange-valkyrie` and
  `levelchange-wizard` (1 → 14 → 1); `quaff-gain-level-blessed`,
  `-uncursed`, `-cursed-dl2`; `quaff-gain-ability-blessed`,
  `quaff-restore-ability` (after a loss you can cause in C); `eat-wraith`;
  `rest-xl1`, `rest-xl14`, `rest-burdened` (injured and below full Pw, `20s`,
  `mongen` off); `rest-long` (about 1,000 turns of `s` with hunger on, from 900
  nutrition until Hungry, `mongen` off: C still makes the generation draw, and
  generated monsters would start fights that cannot be replayed before M5).
- Prompt and message text is recorded exactly as C prints it.
- Traces over 200 KB are cut to the first 200 KB and say so in the header.

- [ ] **Step 1.** Port the kit; `scripts/oracle/build.sh` builds from scratch.
- [ ] **Step 2.** Write the scenarios and `record.py`; record the endings first.
- [ ] **Step 3.** Record the rest. Running `record.py door-open` twice gives
  traces that parse the same way (results may differ).
- [ ] **Step 4.** Write both READMEs (how to rebuild, how to add a scenario, the
  trace format, which scenarios failed and why).
- [ ] **Step 5.** Commit. No rows. Handoff: the trace list with sizes, the format
  summary, which C states could not be set and what you did instead.

### Task S0a: C-named draws (Sonnet, lane `sim`)

**Files:**
- Create: `crates/nethacked-sim/src/rng.rs`
- Modify: every file under `crates/nethacked-sim/src` (not `owner_persistence*`)
  with a draw on `self.rng` or `world.rng`; list them with
  `grep -rln 'self\.rng\|world\.rng' crates/nethacked-sim/src | grep -v owner_persistence`

**Interfaces — produces:**

```rust
impl SimulationWorld {                              // rng.rs, C: rnd.c
    pub fn rn2(&mut self, x: u32) -> u32;          // 0..x; x == 0 returns 0 without a draw (C rn2 debug path)
    pub fn rnd(&mut self, x: u32) -> u32;          // 1..=x
    pub fn rn1(&mut self, x: u32, y: i32) -> i32;  // y + rn2(x)
    pub fn rnl(&mut self, x: u32) -> u32;          // C rnl, luck-adjusted
    pub fn d(&mut self, n: u32, x: u32) -> u32;    // n dice of x, in order
    pub fn rne(&mut self, x: u32) -> u32;          // C rne
    pub fn rnz(&mut self, i: i32) -> i32;          // C rnz
}
```

**Decisions:**
- Each helper's body is the exact sampling call the sites use today
  (`rn2` = `self.rng.random_range(0..x)`, `rnd` = `random_range(1..=x)`), so every
  migrated site draws the same value. A site with another range form becomes
  `rn1` only if the goldens stay unchanged; otherwise it keeps its call and is
  listed. Float draws, shuffles and `random_bool` keep their calls and are listed.
- Closures passed to core (`|b| self.rng.random_range(0..b)`) become `|b| self.rn2(b)`
  where the borrow checker allows; otherwise list them.
- After the slice, `rng.rs` is the only file that touches `self.rng`, apart from
  the listed exceptions and serde.

- [ ] **Step 1.** Write `rng.rs` with unit tests: `rn2(0) == 0`; `rnd(1) == 1`;
  `d(3, 1) == 3`; for a fixed seed, `rn2(17)` equals `ChaCha8Rng::seed_from_u64(seed).random_range(0..17)`.
- [ ] **Step 2.** Migrate the sites file by file.
- [ ] **Step 3.** `cargo test -p nethacked-agent --test golden_determinism -q` passes
  unchanged; `cargo test -p nethacked-sim -q` passes (about five minutes: run it
  in the background). Clippy and the shape check pass.
- [ ] **Step 4.** Commit. No rows. Handoff: the exceptions list.

### Task S0b: Tape, replay harness, door (Opus, lane `sim`, after O1)

**Files:**
- Create: `crates/nethacked-sim/src/oracle.rs` (behind cargo feature `oracle`),
  `crates/nethacked-sim/tests/oracle_door.rs`
- Modify: `crates/nethacked-sim/Cargo.toml` (feature `oracle`, and a
  dev-dependency on itself with that feature), `src/rng.rs`, `src/lib.rs`,
  `src/actions/doors.rs`
- Read: the spike's `~/.cache/nethacked-spikes/oracle/rust-replay-spike.patch`;
  `tests/oracle/README.md`; C `lock.c` `doopen_indir` through
  `python3 scripts/extract/c_logic.py --sheet doopen_indir`

**Interfaces — produces:**

```rust
#[cfg(feature = "oracle")]
pub mod oracle {
    pub struct Trace { pub header: std::collections::BTreeMap<String, String>, pub events: Vec<TraceEvent> }
    pub enum TraceEvent { Rng(Draw), Msg(String), Ask(String), Menu(String), Win(String), Cmd(String) }
    pub struct Draw { pub func: String, pub args: Vec<i64>, pub result: i64, pub site: String }
    pub fn load(name: &str) -> Trace;                      // tests/oracle/traces/<name>.trace
    pub fn hero_from_header(world: &mut SimulationWorld, t: &Trace); // HP, Pw, XL, exp, attributes, nutrition, moves, luck;
                                                           //   S2a adds the debug flags
    impl SimulationWorld {
        pub fn attach_tape(&mut self, draws: Vec<Draw>);
        pub fn tape_left(&self) -> usize;
    }
    pub fn messages(t: &Trace) -> Vec<String>;             // the msg lines
}
```

**Decisions:**
- The tape is a `#[serde(skip)]` field, so the save JSON does not change. With a
  tape attached, each C-named draw takes the next draw, checks the function name
  and arguments, and returns C's result; a mismatch panics with the Rust caller
  (`#[track_caller]`) and the C site. `rnl` takes one `rnl` line (C logs outer
  calls only).
- Port `doopen_indir` for a closed, unlocked or locked door: the `rnl(20)` test
  against `(ACURRSTR + ACURR(A_DEX) + ACURR(A_CON)) / 3`, "The door opens.",
  "The door resists!", "This door is locked.", and `exercise(A_STR, TRUE)` on a
  resisted door through the existing exercise counter. Until S1b, the
  attributes are the stored base values; S1b switches the call to `acurr`.
- `oracle_door.rs` replays every `door-open-*` trace through
  `step_player_action(ActionAst::OpenDoor…)` and checks draws, messages and the
  door's state, and that `tape_left() == 0` for the mechanic's draws.

- [ ] **Step 1.** Failing tests: `oracle_door.rs` `door_opens_or_resists_as_in_c`,
  plus parser tests in `oracle.rs` on a three-line trace.
- [ ] **Step 2.** Implement the parser, the tape and the door.
- [ ] **Step 3.** `cargo test -p nethacked-sim --features oracle --test oracle_door -q`
  passes; goldens unchanged; `cargo build -p nethacked-wasm --target wasm32-unknown-unknown -q`
  does not compile `oracle` (check `cargo tree -e features -p nethacked-wasm | grep oracle` prints nothing).
- [ ] **Step 4.** Commit. Rows: flow-ui.md A "`o` open" row (engine part).

### Task A0a: Save and restore (Opus, lane `agent`)

**Files:**
- Create: `crates/nethacked-agent/src/save.rs`, `crates/nethacked-agent/tests/save_api.rs`
- Modify: `crates/nethacked-agent/src/session.rs`, `command.rs`, `lib.rs`,
  `keymap.rs`; the minimal match arms in `crates/nethacked-tui/src/app.rs` and
  `crates/nethacked-wasm/src/command.rs`
- Read: `crates/nethacked-sim/src/world.rs:600-660` (`to_save_json`, `from_save_json`,
  `decode_native_import`); C `save.c` `dosave`, `restore.c` `dorecover` sheets

**Interfaces — produces:**

```rust
pub enum Command { /* … */ Save }                       // key 'S' (C dosave)
pub enum Reply   { /* … */ Saved { bytes: Vec<u8> } }   // the session has ended
impl AgentSession {
    pub fn save_bytes(&self) -> Vec<u8>;
    pub fn restore(bytes: &[u8]) -> Result<(AgentSession, Vec<String>), String>; // greeting lines
}
pub const SAVE_FORMAT_VERSION: u32 = 1;
```

**Decisions:**
- `Command::Save` asks `YesNo` "Really save?" (C text, choices `yn`, default
  `n`). On `y`: `Reply::Saved`. On `n`: `Reply::Refused` with an empty message.
- Envelope: JSON object `{ "magic": "NetHackED-save", "format": 1, "version":
  <crate version>, "world": <to_save_json>, "session": { "ring": [...] } }`.
  `restore` rejects another magic or format with one localized message and
  reattaches the ruleset the way `from_save_json` does (vanilla, or the pack
  named by `ruleset_ref` if the caller can supply it; otherwise an error naming
  the pack).
- The greeting is C's `welcome(FALSE)` (`allmain.c:855-916`):
  `"%s %s, the%s, welcome back to NetHack!"` with `Hello()` (the role's
  greeting, role.c: "Velkommen" for a Valkyrie, "Hello" by default), the name,
  and the alignment and gender only if they changed, then the race adjective and
  the role name. An unchanged Valkyrie: "Velkommen <name>, the human Valkyrie,
  welcome back to NetHack!".

- [ ] **Step 1.** Failing tests in `save_api.rs`:

  ```rust
  fn save_then_restore_continues_identically() { // 40 scripted steps, save, restore, 40 more ==
  }                                              //   80 steps unsaved: equal observation JSON and ring
  fn save_asks_first() {                         // command(Save, []) asks "Really save?"; [n] refuses; [y] gives bytes
  }
  fn restore_refuses_bad_input() {               // truncated bytes, format 2, random bytes: Err with a message
  }
  fn old_world_without_progress_loads() {        // delete "progress" from the world JSON inside an envelope: Ok
  }
  fn restore_greets_welcome_back() {}
  ```
- [ ] **Step 2.** Implement; add the arms the frontends need to compile.
- [ ] **Step 3.** `cargo test -p nethacked-agent --test save_api -q`, `cargo test -p nethacked-tui -q`,
  `cargo test -p nethacked-wasm -q` pass; goldens unchanged.
- [ ] **Step 4.** Commit. Rows: flow-ui.md B "Save game" and "Restore game" (engine part).

### Task A0b: Leftovers, welcome, text pages, end-flow commands (Opus, lane `agent`)

**Files:**
- Modify: `crates/nethacked-agent/src/command.rs`, `session.rs`, `messages.rs`,
  `look.rs`, `here.rs`, `keymap.rs`, `lib.rs`, `crates/nethacked-i18n/src/lib.rs`;
  minimal arms in `crates/nethacked-tui/src/app.rs`, `crates/nethacked-wasm/src/command.rs`
- Test: `crates/nethacked-agent/tests/flow_api.rs`

**Interfaces — produces:**

```rust
pub enum Command { /* … */ Quit, Disclose, Count(u8) }  // Quit: C #quit (done2); Disclose: continue the end flow; Count: a digit
pub enum PromptKind { /* … */ Page { lines: Vec<String> } } // C text window; any key answers Answer::Cancel
pub enum Reply { /* … */ Ended(EndSummary) }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndSummary { pub how: String, pub score: i64, pub record_line: String, pub dumplog: String }
impl AgentSession {
    pub fn welcome(&self) -> Vec<String>;                  // C allmain.c welcome(TRUE)
    pub fn more_label(&self) -> String;                    // "--More--", localized
    pub fn empty_inventory_text(&self) -> String;          // "Not carrying anything."
}
```

**Decisions:**
- Until A1a and A2 implement them, `Quit`, `Disclose` and `Count` return
  `Reply::Refused` with an empty message. `Ended` and `Page` are not produced yet.
- `welcome()` is C's `welcome(TRUE)` (`allmain.c:855-916`), localized:
  `"%s %s, welcome to NetHack!  You are a%s."` with `Hello()` (A0a added it),
  the name, then the alignment, the gender only when the role has no female
  name and allows both genders, the race adjective and the role name (the
  female name if it has one). A Valkyrie: "Velkommen <name>, welcome to
  NetHack!  You are a neutral human Valkyrie."; a male human Wizard: "Hello
  <name>, welcome to NetHack!  You are a neutral male human Wizard.".
- `look_here` and `check_here` get C's blind branches (`invent.c look_here`:
  "You try to feel what is lying here on the floor." and the blind object list).
- `^P` returns C's packed top lines: each entry is what one `pack_messages`
  page showed, not the single messages.

- [ ] **Step 1.** Failing tests in `flow_api.rs`: `welcome_is_c_text` (the two
  exact strings above; Ukrainian not equal to English), `more_and_empty_texts_come_from_engine`,
  `blind_look_feels_the_floor`, `prev_msg_shows_packed_lines`,
  `new_commands_refuse_until_implemented`.
- [ ] **Step 2.** Implement; add the frontend arms.
- [ ] **Step 3.** The agent, TUI and wasm tests pass; goldens unchanged.
- [ ] **Step 4.** Commit. Rows: flow-ui.md B "Welcome message" (engine part);
  flow-ui.md C look row (blind branch). `strings:` the new exports.

### Task W0: Old canvas path (Sonnet, lane `browser`)

**Files:** `crates/nethacked-wasm/src/lib.rs:362` (`get_canvas_render_data_json`),
`web/js/game.js:727-740`, `web/index.html:318`.

- [ ] **Step 1.** Find out whether `web/index.html` still offers a game through
  `web/js/game.js` (load the built site locally, `scripts/build-cf.sh` output, in
  a browser). If it does, make its canvas mode draw from the session's `Screen`
  (an existing `screen_json` export, or add one) and delete
  `get_canvas_render_data_json`. If it does not, delete the canvas branch and the
  export.
- [ ] **Step 2.** `cargo test -p nethacked-wasm -q`, the wasm build, and a manual
  check that the page still loads with no console errors.
- [ ] **Step 3.** Commit. Rows: none; note in `gaps:` what the page is.

### Task S1a: Death path and end state (Opus, lane `sim`)

**Files:**
- Create: `crates/nethacked-sim/src/end.rs`, `crates/nethacked-sim/tests/end_tests.rs`
- Modify: the hero death sites (`combat.rs:310`, `progress.rs:382,445,466`, `turns.rs:99`,
  `world.rs:1307,1774`, `actions/items.rs:577,894`, `actions/inventory.rs:306`,
  `actions/wand_legacy.rs:164`; check each is the hero's), `world.rs:1699-1725`
  (killer types), `actions/stairs.rs:1046-1190`, `actions/religion.rs:211-235`,
  `progress.rs` (`more_experienced`), `events.rs`, `crates/nethacked-i18n/src/hero.rs`
- Read the sheets: `done`, `done_in_by`, `savelife`, `really_done` (score part),
  `more_experienced`, `mondead` (mvitals part)

**Interfaces — produces:**

```rust
pub enum EndHow { Died, Choking, Poisoning, Starving, Drowning, Burning, Dissolved,
                  Crushing, Stoning, TurnedSlime, Genocided, Panicked, Tricked,
                  Quit, Escaped, Ascended }                      // C game_end_types order
pub struct GameEnd { pub how: EndHow, pub killer: Killer, pub turn: u64,
                     pub depth: i32, pub deepest: i32, pub score: i64 }
pub struct Killer { pub format: KillerFormat, pub name: String } // KillerFormat as in world.rs
impl SimulationWorld {
    pub fn end_game(&mut self, how: EndHow, killer: Killer) -> Vec<GameEvent>; // C done(): savelife first
    pub fn game_end(&self) -> Option<&GameEnd>;
    pub fn killer_text(&self) -> Option<String>;          // "killed by a jackal", as C formats it
    pub fn score_experience(&self) -> i64;                // u.urexp
    pub fn vanquished(&self) -> Vec<(String, u32)>;       // C mvitals died, by species, C order
    pub fn deepest_level(&self) -> i32;
}
// No new GameEvent variant: other lanes match GameEvent; callers read game_end().
```

**Decisions:**
- Every hero death site calls `end_game` with C's end type and killer. `is_dead`
  stays set for existing readers. Deaths that printed nothing now print C's
  messages. After `game_end()` is `Some`, `step_player_action` does nothing.
- `savelife` (worn amulet of life saving, `hero_is_lifesaved`): C's messages,
  the amulet is used up, HP and nutrition reset as C does, `game_end` stays
  `None`.
- `GameEvent::Victory` paths call `end_game(Ascended, …)`. DL1 up stairs without
  the Amulet ends the game as `Escaped` (the confirmation prompt is A1a's); the
  "celestial force" refusal goes. DL1 up stairs with the Amulet stays the
  shortcut to victory it is today: in C it leads to the Planes, which M6 adds.
  Say so in `gaps:`; the "Ascension ending" row stays 🟡 for it.
- Score: C `really_done`'s formula from `score_experience`, gold, deepest level
  and the end type. `more_experienced(exp, rexp)` keeps `u.urexp`.
- New fields are `#[serde(default)]`. Goldens may change; report each family.

- [ ] **Step 1.** Failing tests in `end_tests.rs`: `death_by_monster_records_killer`
  ("killed by a jackal"), `starvation_and_stoning_killers`, `lifesaving_once`
  (lives, amulet gone; second death ends), `victory_ends_ascended`,
  `dl1_up_without_amulet_escapes`, `score_matches_c_formula` (a fixed state, the
  number worked out from C), `vanquished_counts_by_species`,
  `old_save_without_game_end_loads`, `no_turn_after_the_end`.
- [ ] **Step 2.** Implement.
- [ ] **Step 3.** `cargo test -p nethacked-sim --test end_tests -q`; the full sim tests
  in the background; goldens updated if they moved.
- [ ] **Step 4.** Commit. Rows: flow-ui.md B "Death", "Death cause / killer string",
  "Life saving", "Escape the dungeon" (engine part); "Ascension ending" 🟡 (the
  ending is C's; it is reached by the DL1 shortcut until the Planes, M6).
  Handoff for A1a: the end types reachable and the score inputs.

### Task S1b: Attributes (Opus, lane `sim`)

**Files:**
- Create: `crates/nethacked-sim/src/attributes.rs`, `crates/nethacked-sim/tests/attribute_tests.rs`,
  `crates/nethacked-sim/tests/oracle_attributes.rs`
- Modify: `progress.rs` (fields; it must not grow), `exercise.rs` (S0b put
  `exercise`, `exercise_str_abuse` and `encumber_msg` there; keep one
  `exercise`, with the signature below or S0b's, and say which in the
  handoff), `sim/combat.rs` (abon/dbon
  callers), `actions/inventory.rs` (capacity, pickup/drop messages),
  `passive_regeneration.rs` (Con), `actions/doors.rs` (S0b's door), the potion
  handler in `actions/items.rs` (gain ability, restore ability), `crates/nethacked-i18n/src/hero.rs`
- Read the sheets: `acurr`, `acurrstr`, `adjattrib`, `gainstr`, `losestr`,
  `restore_attrib`, `exercise`, `exerper`, `exerchk`, `encumber_msg`, and
  `potion.c peffects` for `POT_GAIN_ABILITY` and `POT_RESTORE_ABILITY`

**Interfaces — produces:**

```rust
pub enum Attr { Str, Int, Wis, Dex, Con, Cha }           // C order A_STR..A_CHA
impl SimulationWorld {
    pub fn acurr(&self, a: Attr) -> i32;                 // C acurr
    pub fn acurrstr(&self) -> i32;                       // C acurrstr
    pub fn adjattrib(&mut self, a: Attr, incr: i32, msgflg: i32) -> (bool, Vec<GameEvent>);
    pub fn gainstr(&mut self, cursed: bool, incr: i32, givemsg: bool) -> Vec<GameEvent>; // C gainstr(otmp, incr, givemsg)
    pub fn losestr(&mut self, num: i32, killer: Killer) -> Vec<GameEvent>;            // C losestr(num, knam, k_format); may kill
    pub fn restore_attrib(&mut self) -> Vec<GameEvent>;
    pub fn exercise(&mut self, a: Attr, inc_or_dec: bool);
    pub fn exerper(&mut self) -> Vec<GameEvent>;         // called each turn by S2a
    pub fn exerchk(&mut self) -> Vec<GameEvent>;         // called each turn by S2a
}
pub fn attr_text(a: Attr, value: i32) -> String;         // "18/50", "18/**", "25" (C botl get_strength_str)
```

**Decisions:**
- `HeroProgress` gains C's `atemp`, `atime` and `abon` arrays (`#[serde(default)]`).
  `acurr` includes C's own branches (gauntlets of power, dunce cap); bonuses from
  rings and armour arrive with M3.
- Every rule that reads an attribute reads `acurr`. `exercise` is called at the
  C sites that exist in Rust (listed in the handoff). `exerper`/`exerchk` are not
  called per turn yet (S2a).
- Goldens may change (messages); report each family.

- [ ] **Step 1.** Failing tests: `attribute_tests.rs` `acurr_clamps_and_branches`,
  `adjattrib_messages_both_ways` ("You feel strong!", "You feel weak!", and the
  "You're already as strong as you can get." limit), `exerchk_raises_on_tape`
  (a hand-built tape), `encumbrance_messages_on_pickup_and_drop`,
  `attr_text_formats_strength`; `oracle_attributes.rs` replays
  `quaff-gain-ability-blessed` and `quaff-restore-ability`.
- [ ] **Step 2.** Implement.
- [ ] **Step 3.** Targeted tests, then the full sim tests in the background; goldens
  updated if they moved.
- [ ] **Step 4.** Commit. Rows: hero.md "St/Dx/Co/In/Wi/Ch tracked", "Attribute
  gain/loss", "Str/Dex to-hit and damage" (🟡, note), "Carry capacity" (🟡, note).

### Task S1c: Experience (Opus, lane `sim`)

**Files:**
- Create: `crates/nethacked-sim/src/experience.rs`, `crates/nethacked-sim/tests/oracle_experience.rs`
- Modify: `scripts/extract/c_tables.py`, `gen_rust.py` and their outputs (rank
  titles from `role.c` `rank`; level intrinsics from `attrib.c` `*_abil`; the
  `.`/`s` self-direction keys into `DIRECTION_KEYS`); `progress.rs` (`newpw`;
  it must not grow), `world.rs` (starting HP and Pw), `actions/ranged.rs:107`,
  `actions/wand/effects.rs:39`, the potion and eat handlers, `crates/nethacked-i18n/src/hero.rs`
- Read the sheets: `newexplevel`, `pluslvl`, `losexp`, `newpw`, `newhp`,
  `adjabil`, `rank_of`, `u_init` (HP and Pw part), `peffects` (`POT_GAIN_LEVEL`),
  `cpostfx` (`PM_WRAITH`)

**Interfaces — produces:**

```rust
pub fn rank_title(role: RoleId, xl: u32, female: bool) -> &'static str; // nethacked_data, C rank_of
impl SimulationWorld {
    pub fn rank(&self) -> &'static str;
    pub fn adjabil(&mut self, oldlevel: u32, newlevel: u32) -> Vec<GameEvent>;
}
Direction::None                                        // `.` and `s` map to it in DIRECTION_KEYS
```

**Decisions:**
- One kill path: ranged and spell kills go through `on_actor_killed`; the wand's
  second award goes.
- The hero has no gender today. Add `female` to the hero's state
  (`#[serde(default)]`; true for a Valkyrie, otherwise what the character
  config gives, default male; choosing it is M7) for `rank_title` and the
  welcome lines. Emit the race adjective (`races.toml` has it: "elven") from
  `gen_rust.py` as `RaceStats.adjective`, and each role's female name
  (`roles[].name.f`) and whether it allows both genders; the handoff tells the
  agent lane to use them in `save.rs` `Greeting::of` and to drop the
  hand-written `shows_gender()` in `session.rs`.
- Starting HP and Pw: `newhp()`/`newpw()` at level 0 with race, as `u_init`.
- `adjabil` sets and clears the hero's intrinsics that exist in Rust and prints
  C's messages; an intrinsic Rust lacks is listed in `gaps:`.
- Cursed gain level on DL2 or deeper: "You rise up, through the ceiling!" and the
  level above, as C; the DL1 case as C.
- Goldens may change (starting HP); report each family.

- [ ] **Step 1.** Failing tests in `oracle_experience.rs`: replay
  `levelchange-valkyrie`, `levelchange-wizard`, the three `quaff-gain-level-*`
  and `eat-wraith` (draws, messages, HP/Pw/XL after). Plus unit tests:
  `rank_titles_from_c` (Valkyrie: XL1 "Stripling", XL10 "Woman-at-arms", XL14
  "Warrior"; a male Samurai or Knight row for the male titles), `ranged_kill_gives_experience_once`, `starting_hp_valkyrie_is_c`.
- [ ] **Step 2.** Extract the tables (`c_tables.py`, `gen_rust.py`, both `--check`,
  `check-no-static-tables.sh`), then implement.
- [ ] **Step 3.** Targeted tests, the full sim tests in the background; goldens
  updated.
- [ ] **Step 4.** Commit. Rows: all seven hero.md Experience rows; hero.md
  "Starting HP" and "Starting Pw". Handoff for A1b: `rank_title` and `attr_text`.

### Task A1a: Endings flow, quit, escape prompt, high scores (Opus, lane `agent`, after S1a)

**Files:**
- Create: `crates/nethacked-agent/src/ending.rs`, `crates/nethacked-agent/src/topten.rs`,
  `crates/nethacked-agent/src/rip.rs`, `crates/nethacked-agent/tests/ending_api.rs`
- Modify: `command.rs`, `session.rs` (`is_game_over` from `game_end`), `keymap.rs`,
  `crates/nethacked-i18n/src/lib.rs`
- Read: the traces `die-jackal-dywypi`, `quit-dywypi`, `escape-dl1`; the sheets
  `done2`, `disclose`, `genl_outrip`, `topten`, `outentry`, `dump_everything`,
  `enlightenment` (final mode), `list_vanquished`, `list_genocided`, `show_conduct`

**Interfaces — consumes:** S1a's `game_end`, `killer_text`, `vanquished`,
`deepest_level`, `score_experience`. **Produces:**

```rust
pub struct TopTenEntry { /* the fields of C's `struct toptenentry` (topten.c): points, deathdnum,
                            deathlev, maxlvl, hp, maxhp, deaths, deathdate, birthdate, uid,
                            plrole, plrace, plgend, plalign, name, death */ }
pub fn parse_record(text: &str) -> Vec<TopTenEntry>;     // C's record line format (`writeentry`); garbled lines skipped
pub fn insert_entry(list: &mut Vec<TopTenEntry>, e: TopTenEntry) -> Option<usize>; // rank, C order and limits
pub fn record_text(list: &[TopTenEntry]) -> String;
impl AgentSession { pub fn set_end_context(&mut self, year: i32, date: u32, record: Vec<TopTenEntry>); }
```

**Decisions:**
- When a step ends the game, the reply is `Done` as usual and
  `observation.is_game_over` is true. The frontend then sends `Command::Disclose`
  with growing answers: the DYWYPI questions as `YesNo` (`ynq`, default `n`, C
  text and order; `q` skips the rest; the questions C asks only when there is
  something to list are asked only then), each `y` followed by a `Page`; then,
  for the end types C draws one for, the tombstone `Page` (C `genl_outrip`
  layout, year from `set_end_context`); then the
  high-score `Page` (C's "You reached the N-th place" and the list); then
  `Reply::Ended(EndSummary)` with the new record line and the dumplog text.
- `Command::Quit`: "Really quit without saving?" (C `done2`; `yn`, default `n`), then `end_game(Quit, …)`
  and the same flow. `Command::Up` on DL1 without the Amulet asks "Beware, there
  will be no return!  Still climb?" first.
- The attributes page shows the final `enlightenment` sections the engine has
  data for; the overview page lists visited levels. Both are 🟡 for the rest (M8).
- The ending traces were recorded in C's wizard mode. Skip their `ask Die?`,
  `ask Save bones?` and `ask Dump core?` lines, and take the hero's name
  ("wizard") from the trace. No trace holds the high-score list (wizard mode
  prints "Since you were in wizard mode, the score list will not be checked."):
  the list's rank rule, limits and text come from `topten.c` (`topten`,
  `outentry`, `writeentry`), and the tests say so.

- [ ] **Step 1.** Failing tests in `ending_api.rs`: `dywypi_questions_in_c_order`
  (text equal to the trace's `ask` lines), `tombstone_matches_c` (the trace's
  `win` lines, with the trace's name, killer, gold and year),
  `quit_asks_then_ends`, `escape_asks_first`, `garbled_record_is_skipped`,
  `record_rank_and_limits`, `q_skips_the_rest`, `dumplog_has_the_pieces`.
- [ ] **Step 2.** Implement.
- [ ] **Step 3.** Agent tests pass; goldens unchanged.
- [ ] **Step 4.** Commit. Rows: flow-ui.md B "DYWYPI" (🟡, enlightenment and
  overview), "Tombstone", "Score calculation and high-score list", "Quit flow",
  "Dumplog", and B "Death" / "Escape" (agent part). `strings:` none expected.

### Task A1b: Status line (Opus, lane `agent`, after S1c)

**Files:**
- Create: `crates/nethacked-agent/src/status.rs`, `crates/nethacked-agent/tests/status_api.rs`,
  `crates/nethacked-i18n/data/ranks.uk.tsv`
- Modify: `session.rs`, `lib.rs`, `command.rs`, `crates/nethacked-i18n/src/lib.rs`
- Read the sheets: `bot`, `do_statusline1`, `do_statusline2`, `rank_of`,
  `get_strength_str`, and `botl.c`'s condition list

**Interfaces — produces:**

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status { pub title: String, pub attrs: [String; 6], pub align: String, pub dlvl: String,
                    pub gold: i64, pub hp: i32, pub hpmax: i32, pub pw: i32, pub pwmax: i32,
                    pub ac: i32, pub xl: u32, pub exp: i64, pub turn: u64, pub hunger: String,
                    pub encumbrance: String, pub conditions: Vec<String> }
impl AgentSession {
    pub fn status(&self) -> Status;
    pub fn status_lines(&self, width: usize, show_time: bool, show_exp: bool) -> [String; 2];
}
```

**Decisions:**
- C's classic two lines with C's defaults (no turns, no experience points)
  unless the flags are set; cut to `width` as C does; conditions in C's order
  for those the sim tracks (blind, confused, stunned, hallucinating, and any
  others it has). Ukrainian labels and ranks come from i18n.
- `save.rs` `Greeting::of` takes S1c's race adjective, the hero's gender and
  the generated role fields; `shows_gender()` in `session.rs` goes. Extend
  `flow_api.rs` `welcome_is_c_text` with an elven hero.
- S1c adds `.` and `s` to `DIRECTION_KEYS` as `Direction::None`. A direction
  prompt answered with it means "self" (C `getdir`: `u.dx = u.dy = u.dz = 0`):
  commands whose C code accepts self (zap, apply, cast) pass it on; the others
  answer as C does. Add `direction_self_keys` to `status_api.rs` or
  `command_api.rs`.

- [ ] **Step 1.** Failing tests in `status_api.rs`: `classic_lines_match_c`
  (a Valkyrie at turn 1, exact strings), `time_and_exp_flags`,
  `conditions_in_c_order`, `narrow_width_cuts_without_panic` (width 40 and 10),
  `ukrainian_status_differs`.
- [ ] **Step 2.** Implement.
- [ ] **Step 3.** Agent tests pass; goldens unchanged.
- [ ] **Step 4.** Commit. Rows: every flow-ui.md C "Status:" row (engine part);
  hero.md "Score/rank titles by XL" (agent part); flow-ui.md B "Welcome
  message" (engine part).

### Task T1: Terminal: save, restore, welcome, pages (Sonnet, lane `terminal`)

**Files:** `crates/nethacked-tui/src/*`. Read A0a and A0b's handoffs.

- [ ] **Step 1.** `S` sends `Command::Save`; on `Reply::Saved`, write the bytes to
  `<data dir>/save/<name>.ned` (data dir: `$XDG_DATA_HOME/nethacked` or
  `~/.local/share/nethacked`, read from the environment with no new
  dependency; create it) and exit. At start, if a save for the
  chosen name exists, restore it, delete the file, and show the greeting; a
  refused restore shows the engine's message and keeps the file.
- [ ] **Step 2.** The engine's welcome replaces the terminal's own text;
  `--More--` comes from `more_label()`; `PromptKind::Page` draws the lines in a
  full-screen window and any key answers `Cancel`. `^C` keeps its present
  behaviour until T2.
- [ ] **Step 3.** `cargo test -p nethacked-tui -q`; a pty run: start, move, save,
  restart, continue (the report says what was seen).
- [ ] **Step 4.** Commit. Rows: flow-ui.md B "Save game", "Restore game",
  "Welcome message" (terminal part).

### Task W1: Browser: save, restore, welcome, pages (Sonnet, lane `browser`)

**Files:** `crates/nethacked-wasm/src/*`, `web/play/*`. Read A0a and A0b's handoffs.

- [ ] **Step 1.** Exports: `save_bytes`/`command` already reply `Saved`; add
  `restore(bytes) -> session or error`, `welcome_json`, `more_label`,
  `empty_inventory_text`. The page keeps one save per name in `localStorage`
  (base64, key `nethacked.save.<name>`); the role picker offers "Continue" when
  one exists; restore deletes it; a refused restore shows the engine's message.
- [ ] **Step 2.** Remove `web/play/strings.js`'s copies of engine text; draw
  `Page` prompts.
- [ ] **Step 2b.** In `web/js/game.js`, give the legacy page's canvas mode its
  tiles back: W0 (`124c8ea`) replaced the hand-drawn tile art with glyph text.
  Restore the tile drawing from that commit's parent and choose each tile from
  the `Screen` cell's kind and character (floor, corridor, walls, doors, stairs,
  fountain, hero, monster, object); a cell with no tile falls back to its
  glyph; remembered cells are dimmed.
- [ ] **Step 3.** `cargo test -p nethacked-wasm -q`; a browser run: start, save,
  reload, continue, with no console errors.
- [ ] **Step 4.** Commit. Rows: as T1 (browser part).

### Task S2a: Turn loop, regeneration, whole-turn replay (Opus, lane `sim`)

**Files:**
- Create: `crates/nethacked-sim/src/moveloop.rs`, `crates/nethacked-sim/tests/oracle_turns.rs`
- Modify: `turns.rs` (`process_turn_ticks` delegates hero-side steps to
  `moveloop.rs`), `passive_regeneration.rs`, `actions/engrave.rs` (wipe), the
  random spawn call into `monster_generation.rs`, hunger's per-turn part,
  `crates/nethacked-i18n/src/hero.rs`
- Start from `python3 scripts/extract/c_logic.py --card moveloop_core` (99
  mechanics functions within two calls): port the hero-side per-turn steps,
  and list each other one under `gaps:` with the milestone that owns it.
- Read the sheets: `moveloop_core`, `regen_hp`, `regen_pw`, `maybe_generate_rnd_mon`,
  `u_wipe_engr`, `wipe_engr_at`, `gethungry`, `exerper`, `exerchk` (call sites
  only); `--card regen_hp` and `--card gethungry` for what they reach.
- Use D1's dice oracle (`tests/support/isaac64.rs`, `attach_raw`) for any draw
  helper you add.

**Decisions:**
- Hero-side per-turn order and draws as `moveloop_core`, in live play and under
  the tape alike. A spawn picks a random spot out of the hero's sight and uses
  `spawn_random_monster_at`; species by difficulty stays M5.
- `regen_pw` as C, including the Wizard and encumbrance terms and the Energy
  regeneration intrinsic if Rust has it.
- The traces were recorded with C's debug flags (`# debug_flags:` in the header;
  `mongen` off everywhere, `hunger` off except in `rest-long`). Mirror them as
  C has them: a `debug_mongen`/`debug_hunger` pair on the world
  (`#[serde(default)]`, off in play, set by `oracle::hero_from_header`), read
  exactly where C reads `iflags.debug_mongen` (`makemon.c:1168`, after the
  draw) and `iflags.debug_hunger` (`eat.c:3167`). A live spawn has no trace:
  give it a hand-written test.
- Goldens will change; report each family.

- [ ] **Step 1.** Failing tests in `oracle_turns.rs`: replay `rest-xl1`, `rest-xl14`,
  `rest-burdened` turn by turn (draws, HP and Pw each turn) and `rest-long`
  (draws, the exercise and hunger messages, attributes after).
- [ ] **Step 2.** Implement.
- [ ] **Step 3.** Targeted tests, the full sim tests in the background; goldens
  updated.
- [ ] **Step 4.** Commit. Rows: hero.md "Exercise / abuse", "HP regeneration",
  "Energy regeneration", "Hunger rate" (as far as the per-turn part goes);
  flow-ui.md B "Main turn loop" (🟡, monster speed M5). Gaps: what a draw
  decides that Rust cannot do yet.

### Task S2b: Occupations and interruption (Opus, lane `sim`)

**Files:**
- Create: `crates/nethacked-sim/src/occupation.rs`, `crates/nethacked-sim/tests/occupation_tests.rs`
- Modify: the eat handler (multi-turn eating), `actions/mod.rs` (the step runs an
  occupation turn by turn until it ends or is interrupted), `crates/nethacked-i18n/src/hero.rs`
- Read the sheets: `set_occupation`, `stop_occupation`, `interrupt_occupation`,
  `monster_nearby`, `nomul`, `eatfood`, `start_eating`; `--card start_eating`
  (9 mechanics functions) and `--card lookaround` for what they reach.

**Interfaces — produces:**

```rust
impl SimulationWorld {
    pub fn monster_nearby(&self) -> bool;          // C hack.c monster_nearby
    pub fn occupation(&self) -> Option<&'static str>; // C occtxt, e.g. "eating"
    pub fn interrupted(&self) -> bool;             // set by stop_occupation/nomul(0) this step
}
```

**Decisions:** one `step_player_action(Eat …)` runs the whole meal, turn by turn,
stopping where C stops it ("You stop eating."); the hero being hit or a monster
appearing next to the hero interrupts. Goldens will change; report.

- [ ] **Step 1.** Failing tests: `meal_takes_c_turns`, `hit_interrupts_eating`,
  `death_during_meal_ends_once`, `monster_nearby_matches_c`.
- [ ] **Step 2.** Implement.
- [ ] **Step 3.** Targeted tests, full sim tests in the background; goldens updated.
- [ ] **Step 4.** Commit. Rows: flow-ui.md B "Occupations" (engine part).

### Task A2: Repeat counts (Opus, lane `agent`, after S2b)

**Files:** `crates/nethacked-agent/src/count.rs` (create), `command.rs`, `keymap.rs`,
`session.rs`; test `crates/nethacked-agent/tests/count_api.rs`. Read the sheets
`rhack` (count part), `lookaround` and `moveloop_core` (the `multi` part).

**Decisions:** digits bind to `Command::Count(d)` (number_pad off, C default);
`Count` accumulates and replies `Refused { message: "Count: 20" }`; the next
command runs up to that many times, stopping when `interrupted()` or
`monster_nearby()` (C's checks) or the game ends; one `Done` reply carries all
messages. `n` as a prefix is for number_pad, which is off; it is not bound.

- [ ] **Step 1.** Failing tests: `count_20_search_runs_20_turns`,
  `count_stops_when_monster_appears`, `death_during_count_ends_once`,
  `count_shows_count_text`.
- [ ] **Step 2.** Implement. **Step 3.** Agent tests pass; goldens unchanged.
- [ ] **Step 4.** Commit. Rows: flow-ui.md B "Occupations" (agent part).

### Task T2: Terminal: status line, endings, high scores (Sonnet, lane `terminal`)

**Files:** `crates/nethacked-tui/src/*`. Read A1a, A1b and A2's handoffs.
Direction prompts map keys through `nethacked_agent::direction_for_key`, so
`.` and `s` answer "self" (A1b); the terminal's own direction table goes.

- [ ] **Step 1.** Draw `status_lines(width, show_time, show_exp)` on the two bottom
  rows; the turn counter is a display toggle key that the key map does not bind
  (default on, as the terminal shows it today). Delete the terminal's own status
  code.
- [ ] **Step 2.** On game over, drive `Command::Disclose` to `Ended`; read and write
  `<data dir>/record` through `parse_record`/`record_text` (missing or garbled
  file: start empty); write the dumplog to `<data dir>/dumplog/<name>-<turn>.txt`;
  pass the year and date to `set_end_context`. `^C` sends `Command::Quit` (the
  process exit on `^C` goes). Digits are forwarded as keys.
- [ ] **Step 3.** `cargo test -p nethacked-tui -q`; a pty run to death and to quit,
  and at 60 columns.
- [ ] **Step 4.** Commit. Rows: the flow-ui B and C rows A1a, A1b and A2 reported
  (terminal part).

### Task W2: Browser: status line, endings, high scores (Sonnet, lane `browser`)

**Files:** `crates/nethacked-wasm/src/*`, `web/play/*`. Read A1a, A1b, A2's handoffs.
Direction prompts map keys through `nethacked_agent::direction_for_key`, so
`.` and `s` answer "self" (A1b); the page's own direction table goes.

- [ ] **Step 1.** One `status_json` export replaces the single-field getters
  (wasm `lib.rs:173-282`); `web/play/draw.js` draws the two lines; the turn
  counter is a display toggle.
- [ ] **Step 2.** End flow as T2; the record in `localStorage`
  (`nethacked.record`), garbled → empty; the dumplog offered as a download; year
  and date from the browser. `#quit` reaches `Command::Quit` through the key
  map; digits are forwarded as keys.
- [ ] **Step 3.** `cargo test -p nethacked-wasm -q`; a browser run to death and to
  quit with no console errors.
- [ ] **Step 4.** Commit. Rows: as T2 (browser part).

### Task Cw: Wave chore (Haiku, main checkout, after each wave's merges)

The orchestrator gives you the wave's `rows:` lines.

- [ ] **Step 1.** Apply them to `docs/parity/*.md`; change only status cells and
  notes. Write a status cell exactly as `✅ PRESENT` or `🟡 PARTIAL`. Each line
  starts with its slice id: `S*` and `A*` slices are the engine, `T*` the
  terminal, `W*` the browser, `O*` the oracle. A row is `✅ PRESENT` when the
  engine reports it done and both frontends report it done, or when the engine
  line says `(engine only)`; otherwise `🟡 PARTIAL` with the notes joined (an
  engine-only `done` reads "frontends pending").
- [ ] **Step 2.** Regenerate: `python3 scripts/extract/c_logic.py --join`,
  `python3 scripts/parity-summary.py`, `python3 scripts/behaviour-coverage.py`.
- [ ] **Step 3.** `git add docs/parity data/nethack-5.0/logic-index.json`.
- [ ] **Step 4.** `python3 scripts/parity-summary.py --check`, `python3 scripts/behaviour-coverage.py --check`,
  `python3 scripts/extract/c_logic.py --check` and `bash scripts/check-doc-links.sh` pass.
- [ ] **Step 5.** If anything is staged, commit as `docs: M2 wave <n> rows and summaries`;
  otherwise report "nothing to commit". Report the new row totals in one line.

### Task C1: Evidence column (Sonnet, main checkout, at wave 0's gate, before Cw)

- [ ] **Step 1.** In `docs/parity/flow-ui.md` section A, the fourth column still
  cites pre-M1 code (`main.rs:…`, `play.js:…`). For each row, find where the
  command lives now (`grep -n` in `crates/nethacked-agent/src/keymap.rs`,
  `command.rs`, `commands.rs`, `getobj.rs`, `look.rs` and
  `crates/nethacked-data/src/generated/commands.rs`) and rewrite the citation.
  Change no status cell. A row you cannot place keeps its text and gets
  "(pre-M1 citation)" appended.
- [ ] **Step 2.** `bash scripts/check-doc-links.sh` and
  `python3 scripts/parity-summary.py --check` pass. Commit as
  `docs: flow-ui evidence after M1`. Report how many rows changed.

### Task D1: Dice oracle (Sonnet, lane `sim`, any time the lane is free)

The rust-anything spike (`docs/plans/2026-12-09-rust-anything-spike.md`)
ported C's ISAAC64 and dice to Rust and matched C on 1,439 recorded cases. The
port and the cases sit outside the repo, in
`~/.cache/nethacked-spikes/ra/wrap/rust/wrap-rs/` (`src/port.rs`,
`cases.jsonl`). This task keeps them as the test oracle the spike recommended.
The core RNG stays ChaCha (spec, Decisions 2).

**Files:**
- Create: `crates/nethacked-sim/tests/support/isaac64.rs` (a copy of
  `port.rs` without the `w_*` FFI wrappers, a header naming its source and the
  spike), `tests/oracle/dice/cases.jsonl` (a copy),
  `crates/nethacked-sim/tests/oracle_dice.rs`
- Modify: `crates/nethacked-sim/src/rng.rs`, `src/oracle.rs`

**Interfaces — produces:**

```rust
#[cfg(feature = "oracle")]
impl SimulationWorld {
    /// Raw 64-bit draws: while any are left, rn2(x) is C's RND(x) = next % x
    /// and rnd(x) = next % x + 1; the wrappers draw through them as usual.
    pub fn attach_raw(&mut self, raw: Vec<u64>);
}
```

- [ ] **Step 1.** Failing tests in `oracle_dice.rs`:
  `isaac64_port_matches_recorded_c` (every case in `cases.jsonl` whose
  arguments are in C's domain, `x > 0`; the wrapper returned 0 for the rest)
  and `world_draws_match_c_on_one_stream`: for seeds 1..=50, feed the same
  ISAAC64 stream to `isaac64.rs` (`rn2_with`, `rnd_with`, `rnl_with` with
  Luck -13..=13 and x in {2, 15, 16, 20, 100}, `d_with`, `rne_with` with
  level 1, 14, 15, 30, `rnz_with`) and to the world (`attach_raw`, then
  `player_luck` and the hero's level set) and compare every result.
- [ ] **Step 2.** Implement `attach_raw` (a `#[serde(skip)]` field under
  `cfg(feature = "oracle")`, next to the tape). A mismatch in Step 1 is a bug
  in `rng.rs`: fix it there and say so in the report.
- [ ] **Step 3.** `cargo test -p nethacked-sim --test oracle_dice -q`; goldens
  unchanged; `cargo tree -e features -p nethacked-wasm | grep oracle` prints
  nothing.
- [ ] **Step 4.** Commit. Rows: none. `gaps:` what the stream test could not
  cover.

### Task R: Review, repair, pull request

- [ ] **Step 1: Review as a Workflow (find, then refute; Fable; at most 10
  agents).** The owner asked for it on 2026-12-10. The orchestrator loads the
  `workflow-authoring` skill and runs one Workflow over the hand-written diff:
  `git log -p origin/main..HEAD --invert-grep --grep='^split:' --grep='^docs:' -- crates web scripts tests ':!data' ':!crates/nethacked-data/src/generated*' ':!tests/oracle/traces'`.
  Reviewers, one per dimension, each with the spec, the Global Constraints,
  the Review Focus and its own slice of the diff:
  1. C fidelity: each mechanic against its port sheet (`c_logic.py --sheet`)
     and `--card`; a recorded mechanic without its replay test; a draw made
     only under the tape; a mechanic written twice.
  2. Text and boundaries: every English string against
     `data/nethack-5.0/logic-messages.tsv` or the C source; game text or rules
     in a frontend; C reaching the product.
  3. Tests and rows: a ✅ row whose test does not encode C; a test that pins a
     non-C value as if it were C (A1b: the Valkyrie's AC 10 and 50 gold); a
     Review Focus line without its test.
  4. Saves, endings and bad input: the Review Focus lines, run as inputs.
  Each finding goes to a separate refuter that tries to disprove it against
  the code and C; only confirmed findings come back, at most 40 lines, most
  severe first, each `file:line — defect — the input that shows it`.
- [ ] **Step 2: Repair.** One fresh agent per lane with findings, on the lane's
  model, in the lane's worktree fast-forwarded to `feat/m2`. One pass; what is
  not fixed is listed.
- [ ] **Step 3.** Merge the repaired lanes, run Cw, push, wait for CI.
- [ ] **Step 4: Pull request** into `main`: the M2 items with the test covering
  each; the replay tests and their traces; golden fingerprints old → new per
  slice with the cause; rows left 🟡 with their notes; the count of agent runs.
- [ ] **Step 5.** With CI green, merge it as the owner's standing rule of
  2026-12-10 allows (merge commit, `--match-head-commit`, owner token). Set
  `docs/status.md` accordingly in the release PR (Task V).

### Task V: Release v0.5.0 (orchestrator)

- [ ] **Step 1.** On a branch `release/v0.5.0` from `main`: bump `0.4.0` → `0.5.0` in
  the twelve crate manifests, `lakefile.toml`, `python/pyproject.toml`,
  `nat/pyproject.toml`; `cargo check --workspace --offline` updates `Cargo.lock`;
  `docs/roadmap.md` Done table gains v0.5.0 and M2 is marked merged; `docs/status.md`
  says no milestone is running and M3 is next. PR, CI green, merge.
- [ ] **Step 2.** Annotated tag `v0.5.0`; GitHub release with before and after
  counts from `scripts/parity-summary.py` and the rows that changed.
- [ ] **Step 3.** `scripts/build-cf.sh` from the tag, a local smoke run (start,
  status line, save, restore, die, high scores), `wrangler deploy` from
  `deploy/cloudflare`, the same smoke run on the live site. Remove the worktrees
  and the merged branches. Post the final note to the hub.

---

## Closeout wave (after v0.5.0)

v0.5.0 left 11 of the spec's exit rows 🟡. The owner agreed on 2026-12-11 to
close them before M3. Each row was checked against the engine. Part of each gap
can be closed now. The rest needs a source the engine does not have yet; those
parts move to the milestone that brings the source, and the spec's exit is
corrected to say so **(call)**.

| Row | Close now | Moves on, and why |
|---|---|---|
| hero "Exercise / abuse" | every C `exercise()` site whose action exists in Rust: mhitu.c (hits, AD_* effects), pray.c, eat.c, uhitm.c | sites of actions Rust lacks are listed |
| hero "Potion/wraith gain level" | `ceiling()` text (vault, temple, shop, water level); the arrival spot as C draws it | — |
| hero "Level loss / drain" | — | drain resistance comes from artifacts and polymorph forms: M7 |
| hero "HP regeneration" | — | Regeneration and Sleepy come from rings and amulets (M3); the eel form is polymorph (M7) |
| hero "Energy regeneration" | — | Energy_regeneration comes from artifacts and worn items: M3/M7 |
| flow-ui "Occupations" | `stop_occupation` from every ranged, breath, gaze and theft path the engine has | mimics, hiders and sleeping monsters need monster fields (M5); rotten food needs object age (M4) |
| flow-ui "Death cause" | shopkeeper, priest and ghost forms where the engine marks them | invisible and named monsters need monster fields (M5) |
| flow-ui "Life saving" | `multi = -1`, `nomovemsg`, `multi_reason` as C savelife | the sickness cure (no Sick in the engine, M7); releasing a holder (no u.ustuck, M5) |
| flow-ui "Score" | gems and other valuables carried, as C really_done counts them | artifacts (M7) |
| flow-ui "Dumplog" | the time of death; spells and skills sections | the gamelog needs an event log (M8) |
| flow-ui "Status: hunger" | "Fainted" while the hero is fainted (C u.uhs FAINTED) | — |

Rules for every card: the Global Constraints above, in particular
`c_logic.py --card` / `--sheet` before `sed` on C, and every C text from
`data/nethack-5.0/logic-messages.tsv`. Each fix has a test that encodes C. A
part the card cannot close goes on a `gaps:` line with the milestone that owns
it.

### Task K1: Engine closeout (Opus, lane `sim`)

Exercise sites (`grep -n 'exercise(A_' $NETHACK_SRC/src/{mhitu,pray,eat,uhitm}.c`,
then `--sheet` each enclosing function), `ceiling`, the gain-level arrival spot,
`savelife`'s `multi`/`nomovemsg`/`multi_reason`, the occupation interrupts,
`done_in_by`'s shopkeeper/priest/ghost forms, and the FAINTED state from
`newuhs` exposed as `SimulationWorld::fainted() -> bool`. Goldens may change;
report each cause, checked.

### Task K2: Endings closeout (Opus, lane `agent`)

The score's valuables (`--sheet really_done`, the `u.urexp` lines), the dumplog's
time of death, spells and skills (`--sheet dump_everything`, `--sheet
dump_spells` if indexed). A new `AgentSession::set_end_time(hhmmss: u32)` gives
the time without changing `set_end_context`. After K1 merges, the status line's
hunger word shows "Fainted" from `fainted()`. Goldens must not change.

### Task K3: Frontends (Sonnet, lanes `terminal` and `browser`, after K2)

Each frontend calls `set_end_time` with the local time when the end flow
starts.

### Task KR: Review and release

1. A Workflow review (find, then refute) of the closeout diff: two areas, the
   engine and the endings plus frontends.
2. One repair pass, then Cw, the PR, and v0.5.1.
3. In the same PR, correct the spec's and the roadmap's M2 exit to name the
   milestone that owns each part that moved on.
