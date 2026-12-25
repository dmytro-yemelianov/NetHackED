# How work is done here

One page. It replaces the October run contract and its process doc, which are an
archive. The reasons are in
[the design](superpowers/specs/2026-12-09-logic-map-single-core-design.md).

## The unit of work

- A **slice** of a roadmap milestone: a group of parity rows that one worker can
  finish in one pass. Never a single C branch.
- A slice has a **card**: goal, files it may edit, interfaces, tests, done
  criteria. Cards live in the milestone's plan under `docs/superpowers/plans/`.
- The loop is: read the card, write the tests, write the code, commit, report.
  There are no per-slice contract files, ledgers or evidence archives.

## Findings

- Every divergence from C, bug, tool problem or API gap a worker or a review
  finds goes into [findings.md](findings.md), with C and Rust file:line, kind,
  and owner. The orchestrator adds them from each report's `gaps:` lines;
  workers only report them.
- A C-side problem becomes an upstream candidate only after the checks in
  findings.md (oracle trace, no existing `BUG`/`FIXME`/`XXX`, still on
  NetHack's `master`). The owner decides whether to send it.

## Writing a plan

- Start from the call tree, not from a list of functions (owner, 2026-12-20).
  `data/nethack-5.0/call-graph.json` holds every C function with a body, its
  direct calls, the functions it passes as callbacks, the dispatch tables, and
  the line of each call (`scripts/extract/c_calls.py --build`, clang on all
  130 files; rebuild it when the C tree, `scripts/extract/stubs/` or the
  script change). `python3 scripts/plan/call_tree.py --owners --plan <plan>`
  walks from every function on the cards' **Ports** lines through the
  unported functions they call, stopping at one a later milestone owns, and
  fails on a function without an owner. An owner is, in order: an entry of
  `[functions]` in `scripts/plan/c_file_milestones.toml`; a `not modelled`
  marker that names the function, or the condition of the C branch that calls
  it, with an owner; a card that names it; the milestone of its file. A file
  of a shipped milestone owns nothing. It must pass before the plan's review.
- The calls between the plan's lanes come from the graph too (2026-12-20: 10
  of the 47 findings of M5c's plan review were such calls, missed by hand).
  `call_tree.py --seams --plan <plan>` prints each card's **Calls into other
  lanes** line, the stubs they need (a call to a card in a later wave, another
  lane of the same wave, or later in the card's own lane), the calls of done
  ports into the cards (the card of the *callee* makes them, at C's line and
  under C's condition, when it ports the callee; paste the table: a seam card
  that wrote them ahead cost M5c a repair at two gates, GR14 and GR15), and each card's calls into a later milestone's
  function that draws (6 more of those findings: the card's trace stops at
  such a call, so port the callee on the card or say where it stops). Paste
  the lines and the stub table (`| Stub | Card | Body until then |`) into the
  plan; `--seams-check` fails while a card's line or the table disagrees with
  the graph, and must pass before the review. A function whose body starts
  with `entered_stub(` is a stub, not a port. A card's Ports line owns a
  function before any older marker does. `call_tree.py --calls` (in CI)
  reads only the cards the board in `docs/status.md` marks `done`, since a
  card not run yet misses the calls it is there to make; mark a card done on
  the board when its batch merges, and `--calls` holds it to them.
- `docs/parity/call-tree.md` (generated, `scripts/regen-generated.sh`) lists,
  for every ported C function, the C calls its Rust does not make: neither
  directly nor through untagged helpers up to four calls deep (the engine's
  fns come from syn, `tools/rust-calls`), and no marker of the port names the
  callee or the condition of the branch the call sits in. A call is
  *observable* when the callee, or what it calls, draws, prints or asks.
  `brief.py` puts the card's own items in each brief; a card is done when its
  items are cleared: the call made, the function ported or tagged, or named
  in a marker with an owner.
- Only a live owner excuses a call or owns a function: M5c and later, the
  interface (`ui`), or a findings.md row whose status names a later
  milestone. A marker that names a card of the plan, a shipped card or
  milestone (`V1`, `M3`), a fixed row or no owner excuses nothing (2026-12-20:
  such markers hid calls to `abuse_dog`, `erode_armor` and `rnd_hallublast`,
  all ported). C's error paths (`panic`, `impossible`) are leaves, and a text
  builder (`char *`) counts only when it draws: the engine composes its own
  text, but `currency` and `x_monnam` roll under hallucination.
- Draft against C and the code, not from memory: card and sheet each C
  function a card names, and copy every C text from
  `data/nethack-5.0/logic-messages.tsv`.
- Before a review or a dispatch, run `python3 scripts/check-plan-refs.py` on
  the plan and spec. It must print `plan references ok`: every quoted message
  is in C, every named function exists in C or the code, every `file.c:N`
  points at what its sentence names, and every path exists, unless the plan
  says it creates it. It needs the C tree, so it runs locally, not in CI.
- Before fixing lanes, list the files and symbols each card edits and check
  them against the crate graph. Two lanes that edit one file or one function
  are not parallel.
- Write full cards for the next wave only. Write the later waves' cards after
  the gate before them, against the code that exists then.
- Review the plan and spec with a find-then-refute Workflow before wave 0.

## If you are a worker

1. Your brief carries this section, the two after it, the plan's common
   sections and your card: open neither this page nor the plan. Read the files
   and line ranges the card names, and nothing else, before you start.
2. Read C through port sheets: `python3 scripts/extract/c_logic.py --sheet
   <function>`. Open a C file only at the lines a sheet points to. Until
   `c_logic.py` is in your worktree (wave 0), open C only at the files and lines
   your card names. The C tree is at `$NETHACK_SRC`; it is not in the repo and
   is never committed. Its files are closed for writing (owner, 2026-12-13): to
   try a patch, copy the tree, as `scripts/oracle/build.sh` does.
   Start each port from its skeleton: `python3 scripts/plan/sheet_skeleton.py
   <function>`. Keep every draw, branch and message of the skeleton in C's
   order, or turn it into a `// not modelled: <what> (<milestone>)` comment.
3. If the card leaves out something you need, say so in the report. Do not
   explore the repo to fill the gap.
4. Every turn re-reads your whole context, so its size is what the run costs
   (2026-12-18: cache reads were 63% of the session of waves 2 and 3, output 13%). Send tool calls
   that do not depend on each other in one response. Print a range
   (`sed -n 'A,Bp'`), not a whole file.
   Read a file once. Do not re-read a file you just edited. Keep command output
   short (`cargo test -q`, `| tail -20`). No command may run longer than five
   minutes: run your slice's tests (`-p nethacked-sim --test all <file>::<test>` for the
   engine, whose test files are the modules of one binary, `tests/all/`; or a
   name filter), not the whole workspace. Where the card names a longer command, run it with
   `run_in_background` and wait for the notice.
   Stop only what you started, by its task id or PID. Never `pkill`, `killall`
   or a kill by name: other lanes and other projects run the same commands on
   this machine (2026-12-12: one `pkill -f 'cargo test'` ended a check here and
   test runs of another project). In the owner's profile that has the hook, it
   refuses such a command (owner, 2026-12-13); the rule holds without it.
5. Work only in your worktree and only on files your lane owns. Never edit the
   parity tables, `docs/status.md` or, outside the engine lane, `Cargo.lock`.
6. Commit in your worktree. Do not push. Do not call the portfolio hub and do
   not write its journal: only the orchestrator does.
7. Two failed attempts to repair the same defect: stop and report.
8. Tasks that run in the main checkout (C0, Cw) edit the parity tables and
   commit there when their card says so; their card wins over rules 5 and 6.
9. When you replace a state field, or C's condition behind it (a macro such as
   `Stunned` or `Upolyd`), find every reader of the old one in the same card
   (`git grep`), and switch it or name it in the report with the reason it
   stays. A test sets the new state and goes through one reader of each kind
   (owner, 2026-12-25: at least 5 of the 29 findings of M7a's two reviews were
   readers left on the old field).

## Tests and status marks

- Tests sit at the public API: `AgentSession` or
  `SimulationWorld::step_player_action`. Aim for no more test code than product
  code.
- New code cites C at function level: `// C: zap.c dozap`.
- ✅ needs a test that encodes the C behaviour. 🟡 is fine with a one-line note
  of what is missing. A gap is a note, never a new unit.
- Goldens (`crates/nethacked-agent/tests/golden_determinism.rs`) change at most
  once per milestone, in the slices whose cards say so;
  the milestone's pull request is the one update to `main`. Anywhere else a changed
  fingerprint is a bug.

## Code shape

- A new or changed function is at most 60 lines. A new or changed product file
  is at most 500 lines. Generated code, data tables and string tables are
  exempt (`scripts/code-shape-exempt.txt`).
- Ratchet: if you touch a file or function that is already over the cap, it
  must end no longer than it started. If you change more than about twenty
  lines of it, split it first, in its own commit titled `split: ...`, with
  behaviour, tests and goldens unchanged. A function you replace wholesale may
  instead be deleted and rewritten as small functions in the behaviour commit.
- One handler per C tag behind a dispatch table. The hero and monsters share a
  handler. A C god function becomes a dispatcher plus small handlers.
- Before writing a helper, search the core for one. No second copy.
- `python3 scripts/check-code-shape.py --base origin/main` checks this (the commit hook runs it on the staged files). Before
  that script exists (wave 0), compare `wc -l <path>` with
  `git show origin/main:<path> | wc -l` yourself.

## Checks

- `scripts/check-lane.sh` is a lane's check (owner, 2026-12-13): the CI steps for the crates the lane changed and the crates that depend on them, dev-dependencies too. A batch is done when it passes on a clean tree (`git status --short` is empty). Base is `git merge-base HEAD <trunk>` (`--trunk`, default the branch of the main checkout); changed files are base..HEAD plus staged, unstaged and untracked ones. `cargo fmt`, the cheap steps of CI, `clippy` and `cargo test` run for the affected packages only; the example pack and the wasm build run when their crate is affected; `scripts/tests` run when `scripts/` changed (those with a line `# reads: crates/` also when `crates/` changed), the page tests when `web/` changed. A change of the root `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, or of a file nothing explains, takes every package, and the output says so. `--list` prints what would run and why, and runs nothing. It ends with one PASS/FAIL line per step and the steps of check-all that were left out. A change in a crate near the root of the graph (the sim, types, data) affects nearly everything: there it saves little.
- `scripts/check-all.sh` is the full check: every CI step, in CI's order, on the whole workspace. It is for the merged tree at a gate (and for a lane when the owner asks), not for each batch. Both read the steps from `.github/workflows/lean_action_ci.yml` through `scripts/ci_steps.py`, so neither drifts from CI.
- Before the merges of a gate, run `python3 scripts/plan/lane_collisions.py <milestone>-gate-<n-1> lane/<a> lane/<b> ...` (every lane of the wave). It lists the `// C: <file>.c <function>` markers and the method or function names that two lanes added since their merge base, the same name added twice on one lane, and the files that conflict in a trial merge of each pair (`git merge-tree`; nothing is checked out). Exit 1 means work done twice: settle which copy stays, and tell the lane, before the merge.
- At a gate the parity tables are not edited by hand: run `python3 scripts/plan/apply_rows.py --check <report> <report> ...` on the wave's reports (earlier first: a later report wins for a row), then without `--check`. It writes the status, the evidence and the note of each row, prints each change old -> new, never lowers a `✅ PRESENT` row without `lower:` in the line, and refuses (with `<report>:<line>`) a line it cannot read or a row it cannot find, writing nothing. The same run reads each report's `findings:` line (`F108, F160` or `none`) and sets those rows of `docs/findings.md` to `fixed (<report name>, <first commit of its commits: section>)` (`--findings FILE` names another table). `python3 scripts/plan/map_lines.py [--check] <report> ...` adds the `map:` lines of the reports to `scripts/plan/c_rust_map.toml` (`[call]` for an expression with a `{0}` slot, `[global]` otherwise) and, with `--check`, exits 1 when one is missing. The Haiku step Cw is left with what a tool cannot write: notes that fit no row line and the commit.
- `python3 scripts/plan/pipeline_metrics.py <subagents dir> [<later session's dir> ...] --since <time>` prints what each agent cost at list prices and what made the cost (context, compactions, tool calls per request, rewrites), each message once across sessions; `gate_metrics.py` gives dollars per 1,000 C lines of a card. Judge a card by that, not by output tokens: output is 13 to 23% of the cost. The script also splits each worker's wall time; a gap of more than 10 minutes that no background command or test run of the agent explains is `idle` (a sleeping machine, a dropped network), and `active` is wall minus idle. Plan from `active`. Its first `.rs` edit counts edits through Bash too.
- After any merge, run `scripts/regen-generated.sh`: it rebuilds the generated files (`logic-index.json`, `logic-coverage.md`, `behaviour-coverage.md`, `call-clusters.md`, `call-tree.md`) that `.gitattributes` keeps on our side (`scripts/setup-merge-driver.sh`, once per clone).
- **Merge attributes** (`.gitattributes`). `merge=union` keeps both sides' lines where two branches add lines at the same place, for `scripts/plan/c_rust_map.toml`, `crates/nethacked-sim/tests/all/main.rs` and `crates/nethacked-i18n/src/monster_lines.rs` (the module lists; the module doc of the last names no module, so a union cannot duplicate prose). `merge=regen` keeps our side for the generated files and for `crates/nethacked-agent/tests/golden_determinism.rs`: the orchestrator regenerates the goldens at every gate with `python3 scripts/update-goldens.py`, and a lane proves each golden it moves in its report. A union merge does not check that the result is right: a conflict in code shows as a build error, and two entries of one key in the map fail the map's own load (`tomllib` refuses them). So after a union merge the orchestrator builds the workspace (`cargo build --workspace --all-targets`) and loads the map (`python3 scripts/tests/test_c_rust_map.py`). `scripts/tests/test_merge_attributes.py` tests each attribute on a throwaway repository.
- `python3 scripts/check-exception-owners.py --check` (a step of CI, so of `check-lane.sh` and `check-all.sh`) reads the reasons of the exception tables of `crates/nethacked-sim/tests/all/*.rs`: a reason that names a card of the current plan must name a card that exists, and each C function it names must be in that card's text; a reason that names the plan's milestone and no card fails. `scripts/exception-owners-allowed.txt` holds the cases the orchestrator accepts, each with its finding or card; an entry that no longer matches fails. It reads the replay filters of those files too (`known_gap`, `purse`, the `excuse` functions): each reason a filter returns names an owner (an F, GR or T row, a card, M5c to M8), and each arm of a `bool` filter has an owner comment.
- `python3 scripts/check-markers-owned.py --check` (CI, `check-lane.sh`, `check-all.sh`): a `// not modelled` or `// not ported` comment that a diff adds names an owner (an F, GR or T row of `docs/findings.md`, a card of the current plan, M5c to M8). The diff is against the lane's base (`CHECK_BASE`, set by `check-lane.py`), else the nearest `*-gate-*` or release `v*` tag that HEAD reaches (a release ends its milestone's gates); the markers without an owner today (`scripts/markers-owned-baseline.txt`) do not grow.
- `python3 scripts/check-hear-lines.py --check`: a `Messages::` function whose English line opens as C's `You_hear` (pline.c:436) is called from `crates/nethacked-sim/src` only in a function that calls `you_hear(` or tests `deaf(` and `unaware(`. `scripts/hear-lines-allowed.txt` names the sites that stay and their owner.
- `python3 scripts/check-oracle-fields.py --check`: each key `scripts/oracle/oraclestate.h` writes on a `hero` line is compared by `compare_hero`, or skipped with a comment that names an owner; so is each skipped key of a `mon` line. `scripts/oracle-fields-allowed.txt` lists the rest with their owner.
- `gate_metrics.py` reads the quiet log of `cargo test -q -p nethacked-sim --test all` (one binary: tests, failures by name, ignored, time), the stamps `check-all.sh` writes (a step carries its seconds; an older stamp says `n/a`), prices a repair or meet card (id S or I) per closed finding, and prints a "Merges" section (the files both sides of each merge changed, and those in more than half of them). `pipeline_metrics.py DIR... --by-day` prints the dollars and the minutes idle on a usage limit per local calendar day.
- `scripts/web-smoke.sh [DIR]` is a headless Chrome run of the built web game (default `deploy/cloudflare/dist`, from `scripts/build-cf.sh`): it serves DIR on a free port, plays the steps of `scripts/web-smoke/steps.mjs` (role menu, inventory, drop, pick up, discoveries, `#name`, `#quit`) and fails on any step or page error. No npm packages; needs Chrome (`CHROME=<path>` to point at another); never a visible window. Run it after a change to `web/` or the wasm crate, before a deploy.
- `scripts/handbook-smoke.sh [DIR]` walks the built handbook the same way (`scripts/handbook-smoke/`): a search, an entry, a depth, a price, both languages, 360 px width, no console error, under the site's Content-Security-Policy. Run it after a change to `web/handbook/`.
- `scripts/setup-hooks.sh` (once per clone) sets `core.hooksPath` to `scripts/hooks`, a relative path: each worktree runs the hooks of its own checkout, and a branch without the folder runs none. `pre-commit` and `pre-merge-commit` run `check-code-shape.py --base origin/main --worktree --staged` when the commit stages a `.rs` or `.js` file (about 0.2 s: only the staged files are read) and refuse the commit with the script's lines; fix the function or file, or skip once with `git commit --no-verify`. A fault of the hook itself (no `python3`, no `origin/main`) only warns. `check-all.sh` runs the same check, over the whole branch, right after `cargo fmt`.
- `python3 scripts/find-data-copies.py [--by-lane --trunk <branch>]` (trunk: the branch of the main checkout) lists hand-written copies of C data in `crates/*/src`: a table that is a generated table or a run of one, one constant name in two files, a constant whose name is a C `#define` with another value, a bare number beside a comment naming its macro. A list, not a repair; `scripts/data-copies-allowed.txt` keeps the findings that stay, each with a reason. `--check` is a step of `check-all.sh` and CI, right after the shape check (Z1 emptied the list).
- A commit of documents only: run `scripts/check-docs.sh` first (it checks the plans and specs of the current milestone: the newest `m<N>` number among the plan and spec files, all its parts; a spec without a plan is fine; `scripts/milestones.py` says which). A plan edit makes `call-clusters.md` stale (`python3 scripts/plan/call_clusters.py` rebuilds it).
- A merge into the milestone branch outside a gate needs the same proof as a gate: `cargo test --workspace` on the merged tree, and a watched CI run on the pushed commit, before any lane starts from it. A worker's green `check-lane.sh` (at a gate, `check-all.sh`) counts only when its worktree is clean (`git status --short` is empty) at the commit it reports. After that merge, run `scripts/plan/clean_targets.py <lane>` for the merged lane.
- After a lane's batch is merged, at a gate or outside one, free its build directory with `python3 scripts/plan/clean_targets.py <lane>...` (dry run; `--yes` deletes; no lane name lists every lane's state). It deletes `.worktrees/<lane>/target` and nothing else, and refuses, with the reason, a lane whose HEAD is not an ancestor of `--into` (default: the branch of the main checkout), whose worktree is not clean, that a process works in (`lsof -d cwd`, or its path in a command line), that was written to in the last `--idle` minutes (default 30; `--idle 0` at a gate, where no lane runs), or whose path or `target` is a link. It never removes a worktree or a branch. sccache (`~/.cargo/config.toml` `rustc-wrapper`) keeps compiled dependencies, so the next build in that lane is cheap. Check disk use with `du -sh target .worktrees/*/target`.
- `scripts/update-goldens.py` rewrites the fingerprint arrays of `golden_determinism.rs` from the test's failure output (`--check` only reports). The proof that a change moved them runs the old code only after `git log -1` shows the slice's commit, and in another worktree: a refused commit followed by a checkout of the old base put L3's 56 changed files at risk (2026-12-22).
- `engine_map.py` (and so every skeleton) ends with the C definitions of the macros and `u.`/`gy.`/`svc.` fields a function uses; `engine_map.py --size --card S3,S4` prints C lines per card, to balance batches.
- API and frontend batches start from `scripts/plan/api_map.py --flow <Command>` (key, `Command`, plan arm, `PromptKind`s, `Answer`s, `ActionAst`, sim handler); `--variant` and `--grep` list any of the four enums.
- A plan that splits a port between lanes has a table `| Stub | Card |`. `python3 scripts/plan/stubs.py --plan <plan>` compares it with the code: what is missing, which stubs still stand and whose they are. It fails on a stub the table does not name; at a gate `--gone <cards>` fails if a finished card left one.
- A milestone in parts (`2026-12-13-m5a-monsters.md`, `-m5b-`, `-m5c-`) needs no tool edit: `brief.py` keeps a cache folder per part and reads the handoffs of the other parts; `call_clusters.py` reads every plan from M2 on. It stops, naming the line, at a lane that names C functions and is in neither `ENGINE_LANES` nor `OTHER_LANES`, and at a new plan with an X-task that names functions and is not in `NOT_A_SLICE` (a seam is not a slice).
- The orchestrator dispatches every batch with the output of `python3 scripts/plan/brief.py --plan <plan> --card <ids> --lane <lane> --model <model>` (`--main` instead of `--lane` for a task of the main checkout: F1, F2, Cw; no worktree, the base is the main checkout's `HEAD`): map, cards, handoffs, findings and rules in one prompt, so no brief is written by hand. The brief names the agent type to launch: `porter` (Opus), `worker` (Sonnet) or `chore` (Haiku), defined in `.claude/agents/` (a session reads them when it starts). A type carries the model, six tools (Bash, Read, Edit, Write, Monitor, TaskStop) and the auto-compact window (250,000 tokens; 100,000 for Haiku, whose price is five times higher above that), and leaves out the skills, MCP servers and instruction files of the session: such an agent starts at about 7,500 tokens, a `general-purpose` one at 30,000 or more (measured 2026-12-18). Launch no batch as `general-purpose`.
- The orchestrator's own context costs the same way: `.claude/settings.json` sets the auto-compact window of the session to 250,000 tokens. Start a new session at each gate (the handover file and `docs/status.md` carry the state), and do not switch the model in the middle of a session: a switch re-writes the whole context (2026-12-14: 261,000 tokens, 4.18 dollars at list price).
- Worker: its targeted tests, `cargo fmt`, and `cargo clippy -p <crate>
  --all-targets -- -D warnings` for each crate it touched. At the end of the batch the orchestrator runs `scripts/check-lane.sh` in the lane's worktree on the batch's last commit and sends the agent what fails (the brief says so).
- Full gate: `scripts/check-all.sh` on the merged tree, and CI, once per wave, on the milestone branch.
- The last gate of a milestone: `python3 scripts/plan/exit_rows.py --spec <design>` reads the design's `## Exit` table and judges each row by the call tree: `ok`, `later` (all that is left belongs to later milestones; the earlier ports' calls go to the next plan's wave 0), or `gap`. It also lists every findings.md row still open on a card of the plan. It exits 1 on either; the gate closes when it passes, or with the owner's word for a row.
- Models (design Part 2, owner's rule): porting C into the engine on Opus; frontends, tools and mechanical work (moving readers, fixture values, compile fixes) on Sonnet; wave chores on Haiku. Fable only for planning, or a review when the owner asks for it.
- Free OpenCode models (owner, 2026-12-13): a small repair that a check accepts (a test, dead code, a small table) may run on a free OpenCode model through `scripts/plan/opencode_repair.sh <worktree> <brief> [model] [minutes]`: its own HOME, edits only inside the worktree, shell only cargo and read-only git, a time limit, no commit. The orchestrator reads the diff, runs the checks and commits, naming the model in the message. Default `opencode/hy4-flash-free`; `opencode/muse-ember-1.1-free` when exactness matters (daily cap). Engine ports stay on Opus.
- Frontend and test cards stage state with the `stage` text action (dev mode: `AgentSession::set_dev`, terminal `--dev` or `NETHACKED_DEV=1`, web `?dev=1`): `{"items":[{"name":"dagger","qty":3,"buc":"uncursed","spe":0,"worn":"wield|quiver|armor|ring_left|ring_right|amulet"}],"intrinsics":[{"prop":"Strangled","timeout":N}],"monsters":[{"name":"jackal","dx":3,"dy":0,"peaceful":false}],"skills":{"dagger":"Basic","slots":3},"hp":N,"level":N,"room":{"shop":{"type":"delicatessen","unpaid":"dagger"}},"question":{"kind":"lift|identify|wish|call","prompt":"text","items":[carried indices]}}`, every field optional (`room` is a `shop`, a `temple` or a `vault` on its own level, and takes no `monsters`; the full format, with the hero's state, is in the headers of `stage.rs`, `stage_rooms.rs` and `stage_hero.rs` in `crates/nethacked-agent/src/`). A staged `question` sets the pending question (`lift`: yes/no/quit about a dagger put under the hero, `identify`: menu of the `items`, `wish` and `call`: a line); answer it with the `answer` action (`text`: y/n/q, the line, or `row[:count]` words) or `answer_quit`.
- Review: after each gate's merge, a find-then-refute Workflow reviews only that gate's diff (`git diff <milestone>-gate-<n-1>..<milestone>-gate-<n>`); confirmed findings become work at once, a step in a next-wave task or a repair task (owner, 2026-12-11). The milestone's final pass is a short whole-branch review. Reviewers wrote none of the code. Reviews run on Opus until 2026-12-18, then on Fable (owner, 2026-12-12); while the Fable limit is out, a review runs on Opus and does not wait for it (owner, 2026-12-18).

## Guards

Gate 2 showed what an agent outside the plan does to a red tree (F98): it deleted tests, ignored tests, commented out an assert, pushed `feat/m5` with CI red and pushed a gate tag. A brief binds only the agents we start; these checks bind every commit. Hooks run after `scripts/setup-hooks.sh` (once per clone) and `git commit --no-verify` / `git push --no-verify` skip them; the CI step does not.

- **Test weakening.** `python3 scripts/check-test-weakening.py --base <rev> [--head <rev>]` looks, commit by commit, in `*.rs` files for: a `#[test]` function that is gone (by name, per file; a test that appears in another file of the same commit is moved, not gone), a new `#[ignore`, an `assert*!` or `prop_assert*!` of a test function that is removed or turned into a comment, and an `assert_eq!`/`assert_ne!` whose expected side (second argument) changed. Reformatting is not a change. Each one must be named in a trailer of the commit that made it, one per test: `Test-change: <test name>: <reason>`. Without it the script exits 1 with `<commit> <file>:<line> <test>: <what>` for each. A merge commit is checked against its first parent, and the trailers of the commits it brings in count for it.
- **`commit-msg`** runs it on the staged diff and the message being written (`--staged --message-file <path>`) and refuses the commit with those lines. A fault of the hook itself (no `python3`, no script) only warns.
- **`pre-push`** refuses a push of any `refs/tags/m<n>[<letter>]-gate-*` (`m5-gate-1`, `m5b-gate-1`) or `refs/tags/v*` (tags are the owner's and the orchestrator's, made by hand: `NETHACKED_TAG_PUSH=1 git push <remote> <tag>`), and a push to `refs/heads/feat/*` or `main` whose new head has no stamp of a passed `check-all.sh` (`NETHACKED_PUSH_UNCHECKED=1 git push ...` passes it). Deleting a ref is not refused.
- **Claude hooks.** `.claude/settings.json` registers two `PreToolUse` guards for every session in the repository (`scripts/hooks/claude/`): `agent_model_guard.py` (`Agent`: the model is the call's or the `model:` line of `.claude/agents/<type>.md`; `general-purpose` is refused; a description `M<n>[<letter>] batch|repair` runs on Opus only; Opus otherwise needs a port description, or a review until 2026-12-25; Fable needs review or plan) and `no_kill_by_name.py` (`Bash`: refuses `pkill`, `killall`, `pgrep | kill`). They replace the owner's profile hooks `nethacked-agent-model-guard.py` and `nethacked-no-kill-by-name.py`.
- **The stamp.** `scripts/check-all.sh` writes `<git common dir>/nethacked-checked/<sha>` (the date and the steps) when every step passed on a clean tree. `--fast` and `--from` write none. A new commit needs a new run.
- **CI.** The test step runs `cargo test --no-fail-fast`, so CI and `check-all.sh` show every failing test in one run. The job `test weakening` runs the script with `--base "$(bash scripts/weakening-base.sh)" --since-file scripts/test-weakening-since` (`weakening-base.sh`: the push's before-sha on a push, the merge base with `origin/main` otherwise; a pull request checks out its head, not GitHub's merge commit) (the later of the two; the file holds the full SHA where the rule started, gate 2 of M5a) on every push and pull request; the same step is in `check-all.sh`.

## Following upstream

A branch follows exactly one C: a NetHack release plus, when we took any, single upstream fixes (owner, 2026-12-22; before that no fix was taken ahead of its release). `upstream/pin.toml` names the release and its commit; `upstream/patches/` holds each fix as one patch, in order, with its upstream commit and our reason. `scripts/nhversion.py` applies them to a read-only copy of the release's tree in `~/.cache/nethacked-upstream/trees`, and every tool, the oracle and CI read that copy. So the C never differs between two tools of one branch, and `NetHack-5.0.0/` itself is never edited.

| | Fixes | Version |
|---|---|---|
| What | single upstream commits that repair C we ported | a NetHack release, `NetHack-<x.y.z>_Released` |
| When | between two milestones; during one only for a hang, a crash or a lost save | the first gap between two milestones after the release |
| Branch, from `main` | `up/fixes-<n>` | `up/<x.y.z>` |
| Our release | a patch: v0.10.0 -> v0.10.1 | a minor: v0.10.1 -> v0.11.0, nothing else in it |
| Steps | below | *A new version of NetHack* |

**The pin never moves under running lanes.** A `feat/` branch gets a new C only by a merge of `main` at a gate, followed by `scripts/regen-generated.sh`: the C lines its plan cites move with it.

**Watching.** The workflow `Upstream` runs every Monday and keeps one issue, "Upstream watch": a new release if there is one, and the new commits that touch C we ported or data we generate. The same by hand: `python3 scripts/upstream.py sync`, then `new`. `show <sha>` gives one commit with our files, our tests and the later commits to the same functions. After reading, `triaged <sha>` moves the mark, so the next list starts there. A commit we do not take needs no entry: the version move brings it. `skip <sha> --why` is for one that would be proposed again.

**What is worth taking.** A crash, a hang, lost data, or a wrong result a player meets, in a function we ported; first of all the fixes of our own reports (marked `our F..`). Not: features, balance, a fix of something that came after our base, functions not ported yet. NetHack often repairs a fix within days (`a follow-up`, `a revert`, `look at ... too`): take the whole chain or wait. **The owner says which ones are taken.**

**Taking fixes.**

1. `git worktree add -b up/fixes-<n> .worktrees/up main`, and link `NetHack-5.0.0` in it.
2. `python3 scripts/upstream.py take <sha>... --why "<what it repairs>"` writes the patches. On a conflict it lists the earlier commits it may need, and leaves a folder to resolve in.
3. `python3 scripts/upstream.py work` prints the work list, as for a new version: functions, our files, tests, traces, parity rows. Port each change; a finding it closes becomes `fixed`, and a place where our port was already right against C loses its exception.
4. The generators and `scripts/regen-generated.sh` (step 4 below), then the oracle in a folder of its own, `NETHACKED_ORACLE=~/.cache/nethacked-oracle-up`: `build.sh`, and record again the traces the work list names. Goldens as in step 7 below.
5. `scripts/check-all.sh`, the pull request to `main`, the tag. The release notes begin with the output of `python3 scripts/upstream.py notes`.

In a commit message, a pull request or an issue of ours write "upstream issue 1787", not NetHack's `owner/repo#number`: GitHub posts a link into their issue for each one.

## A new version of NetHack

**The port moves to a new NetHack version only by the owner's decision, and in one release** (owner, 2026-12-13): no lane follows upstream on its own, and no release mixes two versions of C. This section only makes the move cheap: the work comes as a list, not as a search. `python3 scripts/upstream.py move <tag>` does step 1 and says which of our patches the release already holds; with the branch name instead of a tag (`move NetHack-5.0`) it is a rehearsal that shows the cost early.

One place names the C version: `scripts/nhversion.py`. Every tool takes the C tree from it (`$NETHACK_SRC`, else the link `NetHack-5.0.0` in the repository root) and the data folder from the version in the tree's `include/patchlevel.h` (`data/nethack-<major>.<minor>`). `python3 scripts/nhversion.py tree|data|data-name|tag` prints them for a shell script.

The steps, once the owner decides:

1. **The new tree.** Put it beside the old one (read-only, `cp -RL` to copy) and point `NETHACK_SRC` at it for the steps below. The old tree stays the default until step 7.
2. **The list.** `python3 scripts/plan/upstream_diff.py <old tree> <new tree>` prints a Markdown work list and edits nothing: the C functions changed, added and removed (found by name, with each tree's own line ranges, so a function that only moved is no change), grouped by the cards that ported them, each with the Rust files that cite it, its tests, the oracle traces that call it and whether `coverage.tsv` says the changed lines are reached, and the parity rows whose evidence names them; then the changed texts, the changed data tables (`c_tables.py` run on both trees) and the changed macros of `include/` with the functions that use them. Read it before anything else: its size is the cost of the move.
3. **The kit.** `scripts/oracle/build.sh` on the new tree. A hunk of `rnglog.patch` that does not apply is named with its C function (`patch_report.py`), and the build stops there; fix the hunks (`scripts/oracle/mkpatch.sh` makes the patch from two trees) until it builds.
4. **The generators.** `scripts/extract/c_tables.py`, `gen_rust.py`, `gen_mondata.py`, `c_logic.py --build` and `c_logic.py --messages` (two runs: the flags exclude each other) on the new tree, then `scripts/regen-generated.sh`. The diff of `data/` and the generated Rust files is the second list: a counted table (`EXPECT_*` in `c_tables.py`) that no longer matches stops there on purpose.
5. **The repair cards.** One wave of cards from the list of step 2, written as any plan is (`## Writing a plan`), a card for each group of functions that one card ported, with the changed lines in its brief. A function the list names and no card ported goes to the card of its area.
6. **The traces.** Record the scenarios again (`scripts/oracle/record.py`) and run `scripts/oracle/coverage.sh`. A trace that moved is read, not accepted: it is the new C's answer or a bug of ours.
7. **The goldens.** `scripts/update-goldens.py`, with the new NetHack version named as the cause in the commit message, and only after steps 5 and 6 explain every move. Then `nhversion.py`'s default tree, `base` and `base_sha` of `upstream/pin.toml`, the `ref` of the NetHack checkout in CI and the data folder change, and the patches the release holds are deleted, in the same release.

## Report

Reply with this and nothing else, at most 15 lines plus the handoff:

```
slice: <id>    result: done | blocked | stopped
branch: <branch>
commits: <sha> <subject>            (one per line)
tests: <command> -> <passed>/<failed>
rows: (one line per row, never wrapped; or `rows: none`)
  - <table file> "<row's first cell>" -> done | 🟡 | lower: 🟡 | <note> | <evidence>
findings: <ids this batch closes, or none>
gaps: <what stays 🟡, one line each>
map: <one line per C name found by search: - <C name> -> <Rust expression> (<file> <symbol>); or none>
strings: <user-visible text a frontend still needs from the engine>
blocked: <what and why, or none>
handoff: <at most 20 lines for the next worker in this lane>
```

The orchestrator keeps each report verbatim under `~/.cache/nethacked-<milestone>/reports/`,
passes the handoff to the next slice of the lane, and sends `strings:` lines to
the next engine slice. Long lists (route differences, golden fingerprints) go in
the report, not in `docs/status.md`.

## Where things are

- State of the run: [status.md](status.md), at most 60 lines.
- Distance to the goal: [parity rows](parity/README.md) and the C function
  coverage page, `docs/parity/logic-coverage.md` (generated by `c_logic.py`).
- Owner directives: [`USER.md`](../USER.md).
