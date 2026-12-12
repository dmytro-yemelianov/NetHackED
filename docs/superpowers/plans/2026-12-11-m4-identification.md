# M4 Identification and Items Implementation Plan

> **For agentic workers:** this plan is run by the *Run protocol* below. One
> orchestrator dispatches batch agents, and a review runs after every gate. Do not
> wrap tasks in a per-task review loop. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Deliver roadmap milestone M4 (identification and items): C's shuffled
appearances and object knowledge, one naming implementation, C's object
generation, stacks, wishing and the discoveries list. Every ported mechanic is
checked against the C source and, where C can be recorded, against oracle traces
and tables.

**Architecture:**
- **Seams first (Sonnet).** X0 extracts every C table M4 reads. X1 adds the per-object and per-game state with defaults that change nothing, one accessor per C field, the new `ActionAst` variants as stubs, and an empty module with a stub for each wave-1 task, so the lanes of wave 1 edit disjoint files. A0 wires the new commands.
- **Wave 1, four engine lanes (Opus):** `ident` (shuffle, discoveries, identification by use), `names` (`xname`, `doname`), `grammar` (articles and plurals, then the other name forms), `mkobj` (generation and the kit).
- **Wave 2, four engine lanes (Opus):** stacks and pickup, the wish parser, the discoveries list with naming and the identify scroll, the inventory display.
- **Wave 3.** An Opus pair ports what C decides in each command (filters, prompts, texts, refusals) in the agent crate. Sonnet wires it, and the frontends draw.
- **A review after every gate**, on that gate's diff only.

**Tech stack:** Rust workspace (cargo), Python 3 standard library, the C oracle kit (`scripts/oracle/`, local only), wasm-pack, browser ES modules.

**Spec:** [`docs/superpowers/specs/2026-12-11-m4-identification-design.md`](../specs/2026-12-11-m4-identification-design.md). Its *Owner decisions on execution* are applied here. Its *Owner answers (2026-12-12)* settle five choices, and its *Open owner questions* lists four more; this plan applies each recommendation until the owner answers (see the end of this plan).
**Worker rules:** [`docs/workflow.md`](../../workflow.md).

## Global Constraints

**Branches and C source:**
- The milestone branch is `feat/m4`, cut from `main` at the v0.6.0 release commit.
- Lanes work in `.worktrees/<lane>` on `lane/<lane>`.
- `$NETHACK_SRC` is the absolute path of `NetHack-5.0.0/` in the main checkout. It is read-only, not in the repo and never committed. Every worktree has a symlink `NetHack-5.0.0` to it.
- Only the oracle kit builds or runs C. Product code and CI never do.

**Models** (a hook checks the `Agent` description):
- **Opus ports C:** I1–I3, N1–N3, E1–E3, G1–G3, K1–K3, Q1–Q2, D1–D3, V1–V2, A1–A2. The description starts `M4 batch <name>`; a repair's starts `M4 repair <lane>`.
- **Sonnet does tools, wiring, frontends and mechanical work:** T-P, X0, X1, X2, X3, A0, A3, O4, F1, T1, W1, Y1, Z1, the golden agent and merge conflicts. X0 and X1 port no C (owner, 2026-12-12: they stay on Sonnet by this rule).
- **Haiku:** Cw.
- **Reviews:** the plan review, every gate review (finders and refuters) and the final pass. The description contains `review`. **They run on Opus until 2026-12-18 and on Fable from 2026-12-18 on** (owner, 2026-12-12: the Fable limit is spent until then). The orchestrator reads the date at dispatch and passes the model. A review that is already running keeps its model. This is the one use of an Opus agent that is not a C port, and it ends on 2026-12-18.
- **Plan writing** (P2, P3): the orchestrator writes the later waves' tasks in its own session. The owner's exception of 2026-12-12 covers reviews only, and the model hook denies an Opus agent for a `plan` description; do not reword a description to pass it.
- A repair agent uses the model of the task it repairs.

**Reading C:**
- Read C through the logic map: `python3 scripts/extract/c_logic.py --card <function>` (only functions with a draw, message or prompt have one), then `--sheet <function>` for every function on your task's **Ports** line, and `sed` on the C file only for what a sheet leaves out. Most naming functions have a sheet and no card.
- Never write a C message, prompt or menu row from memory. Copy messages from `data/nethack-5.0/logic-messages.tsv` (`grep -P '\t<function>\t'`); it squeezes double spaces, so confirm each with `sed -n` on the C line. Copy prompts and menu rows from the C line the sheet's `ASK` row names, or from a trace (traces are recorded in wizard mode; do not copy wizard-only text).
- Where a trace or table in `tests/oracle/` covers your code, replay it.
- The report's `tools:` line lists the functions carded and sheeted, the TSV lookups and the traces replayed.

**Lane ownership** (wave 1; wave 2's is written with its tasks):
- `oracle`: `scripts/oracle/`, `tests/oracle/`.
- `sim` (X0, X1, X2, Z1 only): the files those tasks list.
- `ident`: the new `crates/nethacked-sim/src/o_init.rs`, `src/u_init/knows.rs`, `src/identify.rs` and `src/identify/`; the new `crates/nethacked-i18n/src/discoveries.rs`; for I3, the marker files its task lists.
- `names`: the new `crates/nethacked-sim/src/objnam.rs` and `src/objnam/{view,xname,doname}.rs`; `crates/nethacked-sim/src/wear/names.rs` and `crates/nethacked-sim/src/wield/names.rs`; the new `crates/nethacked-i18n/src/objnam/{mod,view,xname,doname}.rs`; `crates/nethacked-i18n/src/weapons/{objnam,throw,wield,skip}.rs`, `crates/nethacked-i18n/src/weapons.rs`, `crates/nethacked-i18n/src/worn_menus.rs` and the `ObjName` line of `crates/nethacked-i18n/src/lib.rs` (the six places that build names; N2 deletes the private `doname2`, `mshot_xname` and `the` of `weapons/throw.rs`).
- `grammar`: the new `crates/nethacked-i18n/src/grammar/`, and the bodies of `an` and `makeplural` in `crates/nethacked-i18n/src/lib.rs`; for N3 and E3, the new `crates/nethacked-i18n/src/objnam/{corpse,forms}.rs` and `crates/nethacked-sim/src/objnam/{corpse,forms}.rs`.
- `mkobj`: the new `crates/nethacked-sim/src/mkobj.rs` and `src/mkobj/`; `crates/nethacked-sim/src/u_init.rs`, `crates/nethacked-sim/src/actions/stairs.rs` and `crates/nethacked-sim/src/object_timers.rs`; `crates/nethacked-data/src/{item_init,containers,generation,artifacts,ruleset}.rs`.
- `agent`: `crates/nethacked-agent`, and the action-name tables in `crates/nethacked-wasm/src/command.rs`.
- `terminal`: `crates/nethacked-tui`. `browser`: `crates/nethacked-wasm`, `web/play`, `web/js`.
- Tests: each task adds its own new files under `crates/<crate>/tests/`. No lane edits another lane's test file before F1, with one exception: a task whose own change breaks an existing test may edit that test, only to follow the change (its expected text or its tape filter), and lists it in its report. I3 and N2 have named cases below.
- `crates/nethacked-agent/tests/golden_determinism.rs`: any engine lane may update the expected values. See *Goldens*.

**One-time grants.** A task edits another lane's file only here:
- X0, X1 and A0, which run before or beside wave 1: the files they list.
- G1: the one `next_ident` draw in `crates/nethacked-sim/src/wield/split.rs`. The revival record's id draw stays as it is (M5, with the monsters' ids).
- I3: a comment-only re-label in the marker files it does not own; the call sites of `learnwand`, `learnscroll` and `dopotion`'s discovery lines in `crates/nethacked-sim/src/actions/{items,engrave,wand}.rs` and `src/actions/wand/` (each only where the engine already has the C function that contains the call); and `crates/nethacked-sim/tests/accessory_tests.rs` (its ring and amulet replays).
- N2: the `ObjName` literals in `crates/nethacked-agent/src/{messages,naming}.rs` and `crates/nethacked-agent/tests/weapons_commands.rs` (A0 does not list these files).
- F1, at gate 1: any lane's test files, and `crates/nethacked-i18n/src/weapons/objnam.rs`.

**API rules:**
- After X1, no engine task adds an `ActionAst` variant, an object field (X1 includes C's `corpsenm`), a per-game field or a C extraction. A task that needs one stops and reports; the orchestrator runs a Sonnet task for it on lane `sim`.
- A task fills the stubs X1 made for it and keeps their signatures. A signature that does not fit: stop and report.
- Engine lanes only add public API.
- New `Command`, `PromptKind` and `Reply` variants are added in A0 and A3 only.
- MCP, JSON-RPC, GraphQL and wasm `step` keep working and take the new action names.

**Knowledge rules** (new in M4):
- Product code reads a type's known-name flag, description, color, material, toughness, probability and user-given name only through X1's per-game accessors, never from `ItemDef` or the generated row.
- Only `mksobj` makes an object as C does. The direct constructors (`create_item_record`, `create_item_record_by_id`) make *staged* objects, with every knowledge bit set; they stay for tests and staging. Product code that creates an object in play calls `mksobj` or `mkobj`: G3 routes the sites in `actions/stairs.rs`, X3 the others (*Later waves*); the objects the first level makes before the world exists stay staged until M6 builds that level as C does.
- X1's world starts with every type known, and I1's `init_objects` turns C's knowledge on. After gate 1, a test of a mechanic may call `discover_all()`. A test of naming, identification or generation, and every trace replay, never does.
- No name is built outside the one naming implementation (N1–N3, E3).

**Goldens** (`golden_determinism.rs`):
- They may move in every engine task of waves 1 and 2: the shuffle and the id draw shift later draws, and names change messages.
- A lane updates the expected values in its own worktree with `python3 scripts/update-goldens.py`. Its report lists each family's old value, new value and cause, proven by reverting the task's change locally and seeing the old value return.
- X0, X1, X2, A0, A3, Y1, Z1 and the frontends must not move a golden. There, a changed fingerprint is a bug to report.

**Game text:**
- All game text comes from the engine, in English and Ukrainian, as `impl Messages` functions or the naming functions. Frontends hold no game text and no rules.
- English names and grammar are exactly C's. Ukrainian is built from the same facts; a look with no Ukrainian word shows the English one until Y1.
- Each lane writes its lines in its own i18n file (see *Lane ownership*). `mkobj` prints nothing.

**Code rules:**
- Tables are never typed by hand (`scripts/check-no-static-tables.sh`).
- Code shape: a new or changed function is at most 60 lines, and a new or changed product file at most 500. A touched file over the cap ends no longer than it started; pay for added lines with a `split:` commit that moves a whole function or type out. Run `python3 scripts/check-code-shape.py --base origin/main` before committing.
- Saves need no backward compatibility (owner, 2026-12-11). No task writes save migrations or old-save tests.
- New code cites C at function level: `// C: objnam.c xname_flags`.
- Python scripts use the standard library only.

**Skeletons.** Before porting a C function, generate its skeleton with `python3 scripts/plan/sheet_skeleton.py <function>` and start the Rust from it. Every draw, branch and message in the skeleton either stays, in C's order, or becomes a `// not modelled: <what> (<milestone>)` comment. The report lists the not-modelled lines.

**Checks:**
- A task ends with `cargo fmt --all --check`, `cargo clippy -p <crate> --all-targets --locked -- -D warnings` and the tests of each crate it touched, then its commit.
- A batch ends with `bash scripts/check-all.sh` (every CI step, in CI's order), run with `run_in_background`.
- The orchestrator runs `bash scripts/check-all.sh` at every gate.

**Commits:** the subject is `feat: <task id> <what>` (or `fix:`, `split:`, `test:`, `docs:` with the id), so a task's commit can be found on its lane branch. It ends with the attribution lines your harness gives you.

## Batching

One agent runs a batch: two or three tasks in a row, a commit after each. Sizes are C lines (`end - line + 1`) of the functions on each **Ports** line.

| Wave | Batch | Lane | Tasks (C lines) | C lines | Model | Starts |
|---|---|---|---|---:|---|---|
| 0 | Seams | `sim` | X0 → X1 | – | Sonnet | after Prep |
| 0 | Oracle | `oracle` | O4 | – | Sonnet | after Prep |
| 1 | Wiring | `agent` | A0 | – | Sonnet | after gate 0 |
| 1 | Ident | `ident` | I1 (236) → I2 (317) → I3 (107) | 660 | Opus | after gate 0 |
| 1 | Names | `names` | N1 (667) → N2 (780) | 1,447 | Opus | after gate 0 |
| 1 | Grammar | `grammar` | E1 (259) → E2 (489) | 748 | Opus | after gate 0 |
| 1 | Forms | `grammar` | N3 (375) → E3 (248) | 623 | Opus | after Grammar's report and N1's commit |
| 1 | Mkobj | `mkobj` | G1 (822) → G2 (401) → G3 (197) | 1,420 | Opus | after gate 0 |
| 1 | Callers | `names` | F2 | – | Sonnet | right after gate 1, beside X2 |
| 2 | Stacks | `stacks` | K1 (939) → K2 (403) → K3 (239) | 1,581 | Opus | after X2 and F2 |
| 2 | Wish | `wish` | Q1 (1,389) | 1,389 | Opus | after X2 |
| 2 | Wish 2 | `wish` | Q2 (654) | 654 | Opus | after Wish's report and K1's commit; merge K1's commit into `.worktrees/wish` first |
| 2 | Lists | `ident` | D1 (518) → D2 (400) → D3 (183) | 1,101 | Opus | after X2 |
| 2 | Creation sites | `sim` | X3 | – | Sonnet | after X2's commit (same lane) |
| 2 | Invent | `invent` | V1 (481) → V2 (301) | 782 | Opus | after K1's commit |
| 2 | Questions | `agent` | A4 | wiring | Sonnet | after X2's commit |
| 2 | Pile order | `sim` | X4 | – | Sonnet | after X3 and K3 (finding F72) |
| 3 | Commands | `agent` | A2 (645) → A1 (390) | 1,035 | Opus | A2 after X4; A1 after D2's commit |
| 3 | Rows | `names` | A3 | – | Sonnet | after V1; its last step after D1 |
| 3 | Looks | `stacks` | Y1 | – | Sonnet | after N2 |
| 3 | Purse | `agent` | A5 | `getobj`, `query_category`, `query_objlist`, `look_at_object` | Opus | after the repairs of GR2 |
| 3 | Frontends | `terminal`, `browser` | T1 · W1 | – | Sonnet | after A1 and A3 |
| 3 | Hangup | `terminal` | T21 | – | Sonnet | after T1 (finding F76) |
| 3 | Cleanup | `sim` | Z1 → T19 | – | Sonnet | after gate 2 and D3's merge |
| 3 | Names | `tools` | T22 | – | Sonnet | after T19's merge (finding F80) |
| – | Guards | `tools` | T16 → T17 → T18 | – | Sonnet | now; T18 before gate 2 |

- **Totals:** wave 1 is 4,898 C lines, wave 2 is 5,309, wave 3 is 1,035; M4 is about 11,240 (M3: 11,164).
- **Longest path of wave 1:** `names`, 1,447 lines in one batch; the `grammar` lane is 1,371 in two; `mkobj` is 1,420. No batch is over 1,800 lines (wave 2's longest is Stacks, 1,652). M3's lesson: a batch of about 4,300 lines took four times as long as one of about 2,000.
- **Ident is small** (660 lines, plus 47 call lines and about 55 marker sites). Its files allow nothing more in wave 1.
- **How sizes were measured.** `python3 scripts/plan/engine_map.py --size --card <ids>` reads every backticked index function of a task's section, and the index holds only functions with a draw, message or prompt. On this plan it prints 2,316 lines for wave 1, with 0 for N1, N3 and the three grammar tasks. The figures above come from the same resolver over each **Ports** list, read from the C source (`EngineMap.size` in `scripts/plan/engine_map.py`); after the 2026-12-12 revision moved functions between cards, each was re-measured that way. T-P fixes the tool.

### Briefs (owner, 2026-12-11)

The orchestrator builds every agent's prompt with the new `scripts/plan/brief.py`:

`python3 scripts/plan/brief.py --plan docs/superpowers/plans/2026-12-11-m4-identification.md --card <ids> --lane <lane>`

Its output is the prompt, used verbatim. It holds, in this order:
1. the header: batch, worktree, branch, C source, what to read first;
2. the map: for an engine batch, the engine map of the batch's C functions (`engine_map.py --card`); for a command or frontend batch, the API flow (`api_map.py --flow`);
3. the handoffs of earlier reports this batch depends on;
4. the batch rules: tasks in order; after each one, its crates' tests, fmt, clippy and a commit; after the last, `bash scripts/check-all.sh`;
5. the report format of `docs/workflow.md`, one report per task, plus the `tools:` line.

The agent edits at the places the map names and searches only for what the map lacks. If the script is not on `main` at Prep, assemble the same five parts by hand, in this order.

## Review Focus

Inputs the spec implies and a person will hit. Each has a test in the task in brackets, and every gate review reads this list.

1. **A name never tells what the hero does not know.** An unidentified ring shows its per-game look in every line that names it: inventory, pickup, drop, wear and throw. A type called by the player shows that name. The death text is the exception: `killer_xname` (objnam.c:1942) names the object as identified and drops the user's type name. [N1, N2, N3, E3, F1]
2. **One seed, one shuffle.** The same seed gives the same looks; two seeds differ; a save and restore keeps looks, discoveries and type names; no type whose name C knows from the start moves. [I1, X1]
3. **Discovery happens once.** Putting on an unknown ring that shows itself discovers the type, exercises Wisdom once (o_init.c:483, `discover_object`) and renames every other ring of that type. A second ring of the type draws nothing. [I2, I3]
4. **Every creation takes the id draw first.** `mksobj` draws the id before any roll (`mksobj`, mkobj.c:1187). A container's contents, a stack split and a wished object take theirs too. No object leaves creation with a field C cannot produce. [G1, G2, K1]
5. **The kit is C's.** A Valkyrie sometimes starts with two food rations (`mksobj_init`, mkobj.c:970-972). A Wizard's class-only items are drawn with C's retries, and the kit's types are known as C knows them. [G3, I2]
6. **Stacks never lose or duplicate.** Picking up, splitting, throwing and merging keep the total quantity. Objects merge only when `mergable` says so, and a merge that reveals something prints "You learn more about your items by comparing them." (`merged`, invent.c:941). Inventory letters stay put. [K1, K2, V2]
7. **Odd plurals and articles.** "knives", "pair of" boots (F58), a scroll labeled with two words, a name containing "of", a stack of one. The grammar table from C passes with no row skipped. [E1, E2, N1]
8. **Wishing edges.** A count and an enchantment over C's caps; a text that fits nothing prints "Nothing fitting that description exists in the game." (`makewish`, zap.c:6362) and asks again; the Amulet of Yendor gives the fake; the wished object lands in the pack and merges. [Q1, Q2]
9. **Gem probabilities follow the level.** `oinit` runs on every arrival, on a new level and on a return to a visited one (mklev.c:1264, sp_lev.c:6007, do.c:1713). [X1, G2]

---

## Run protocol (orchestrator)

You read this plan, `docs/status.md`, worker reports and CI results. You never read code or diffs.

**Tick.** Each time you wake (start, an agent's completion notice, a CI result, a restart), make one pass, then end the turn:
1. Read `docs/status.md`. If a gate is in progress, continue it from its first unfinished step and do nothing else this tick.
2. For each agent that finished, save its reply verbatim to `~/.cache/nethacked-m4/reports/<batch>.md`. Then set each task's row: state, commit, a one-line note. A reply of `stopped` is `blocked`. Add each `gaps:` line to `docs/findings.md`.
3. **Tooling check.** If a report has no `tools:` line for the C it ported, send the agent one message asking for it and for whatever that changes. This counts as its one failure retry.
4. Dispatch every `todo` batch whose *Starts* condition holds. Mark it `running` first.
5. When every batch of the wave is `done`, run the gate.

**Cross-lane edge.** A task inside a running batch counts as done for another batch's *Starts* condition when its commit (`feat: <task id> ...`) is on its lane branch. Before dispatching the dependent batch, merge that commit into its worktree: `git -C .worktrees/<lane> merge --no-edit <commit>`. A conflict outside `golden_determinism.rs`: stop and ask. The edge only ever sits in a batch's *Starts* column: no task waits for another lane's commit inside its own batch (a running agent is not told to wait or to merge), so a task that needs one starts a batch of its own.

**Concurrency.** At most five batch agents at once. A gate review's Workflow runs beside them, with at most four finders and four refuters at a time.

**Dispatch.** One `Agent` call per batch, `subagent_type: general-purpose`, with the model the *Batching* table names and the prompt from *Briefs*. The description follows the *Models* rule.

**Strings.** A report's `strings:` lines go into the brief of the next agent-lane batch.

**Failure.**
- On `blocked`, do not design a fix.
- If the report names one small concrete cause, send the agent one instruction of at most five lines.
- Otherwise dispatch a fresh agent of the same model with the report as the handoff, once per batch.
- After that the batch stays `blocked`. Write the question under *Waiting on the owner* in `docs/status.md`.

**Gate.** In the main checkout, on `feat/m4`:
1. **Merge** each lane with work in the wave: `git merge --no-ff lane/<lane>`. A conflict in `golden_determinism.rs` or in a generated file: take either side; steps 2 and 4 rebuild them. A conflict where both sides only add lines (`mod` lines, text blocks): a Sonnet agent resolves it. Any other conflict: stop and ask.
2. **Regenerate:** `bash scripts/regen-generated.sh`; commit.
3. **Gate 1 only:** run F1.
4. **Goldens:** `python3 scripts/update-goldens.py`. Then the golden agent (Sonnet) checks that every moved family is explained by a cause in the wave's reports. A family no cause explains is `blocked`.
5. **Check:** `bash scripts/check-all.sh`. Red: a fresh agent of the owning lane and model gets the failing output. Red twice on the same step: stop and ask.
6. **Rows:** dispatch Cw with the wave's `rows:` lines.
7. **Push** `feat/m4` and wait for CI with one background command:
   `until id=$(gh run list -b feat/m4 -c "$(git rev-parse HEAD)" -w CI --json databaseId --jq '.[0].databaseId') && [ -n "$id" ]; do sleep 10; done; gh run watch "$id" --exit-status >/dev/null; echo "ci=$? id=$id"`.
   Red: as step 5, with `gh run view <id> --log-failed | tail -40`.
8. **Green:** tag the commit `m4-gate-<n>` (a local tag). Record the gate in `docs/status.md` and post a progress note to the hub. Fast-forward every lane worktree, then free the merged lanes' build directories with `python3 scripts/plan/clean_targets.py --idle 0 <lane>...` (a dry run first, then `--yes`; it refuses a lane that is not merged into the branch you stand on, not clean or in use, and never touches a worktree or a branch; with no lane name it lists every lane's state). Add the batch times from `python3 scripts/plan/pipeline_metrics.py <subagents dir> --match "M4 batch"` to `docs/pipeline-metrics.md`; targets: first edit under 5 minutes, finding the way under 20% of the time.
9. **Review and go on.** Start the *Gate review*. Without waiting for it, correct the next wave's tasks against the merged code and this wave's handoffs (*Plan edits*), then dispatch the next wave.

**Gate review** (owner, 2026-12-11). After each gate's merge, a find-then-refute Workflow reviews only that gate's diff, `git diff m4-gate-<n-1>..m4-gate-<n>` (for gate 0, `main..m4-gate-0`):
- **Finders:** on the review model (*Models*: Opus until 2026-12-18, Fable from then on), one per touched area. The areas are the batches merged at the gate. Each finder gets its area's files, the logic map, the message table, the traces and the *Review Focus*.
- **Refuters:** each finding gets a refuter, on the same review model, in its own worktree at the gate's commit. It reruns the finding's input and tries to refute it. A finding is confirmed when the refuter cannot, and it has a failing test or a C citation.
- Save the result to `~/.cache/nethacked-m4/reports/GR<n>.json` and add confirmed findings to `docs/findings.md`.
- **A confirmed finding becomes work at once:** a step in a next-wave task that edits the same file, if that batch is not dispatched yet; otherwise a repair task (`M4 repair <lane>`, the model of the task it repairs) in its own worktree, run beside the wave and merged at the next gate. A repair that needs a file a running batch owns waits for that batch's report.
- The final Task R keeps only a short whole-branch pass.

**Plan edits.** Wave 2's tasks are written by P2 while wave 1 runs, and wave 3's by P3 while wave 2 runs. After any change to this plan or the spec, `python3 scripts/check-plan-refs.py` on both must print `plan references ok` before a batch is dispatched from the changed text.

**GitHub.** Push only `feat/m4`. Write through `gh` as the owner: `GH_TOKEN="$(gh auth token --user "$(gh repo view --json owner --jq .owner.login)")" gh ...`. Never print a token.

**Restart.** Resume from `docs/status.md` and the saved reports. A batch marked `running` with no live agent is dispatched again with this handoff: "an earlier worker may have left work in the worktree; run `git status` and `git log --oneline feat/m4..HEAD` first".

| Wave | `sim`, `oracle` | `ident` | `names` | `grammar` | `mkobj` | `agent` |
|---|---|---|---|---|---|---|
| Prep | P, T-P | | | | | |
| 0 | X0 → X1 · O4 | | | | | |
| 1 | | I1 → I2 → I3 | N1 → N2 | E1 → E2, then N3 → E3 | G1 → G2 → G3 | A0 |
| Gate 1 | F1, review, P2's tasks, X2 → X3 | | | | | |
| 2 | Stacks · Wish · Invent | Lists | | | | |
| 3 | Y1 · Z1 | | | | | A1 → A2 → A3, then T1 · W1 |
| Close | R, PR, V | | | | | |

---

### Task P: Prep (orchestrator)

- [ ] Cut `feat/m4` from `main` at the v0.6.0 release commit, with this plan and the spec on it; push it.
- [ ] Create the worktrees `sim`, `oracle`, `ident`, `names`, `grammar`, `mkobj`, `agent` and `tools` on `lane/<lane>`, each with the `NetHack-5.0.0` symlink. `mkdir -p ~/.cache/nethacked-m4/reports`.
- [ ] Check that the new `scripts/plan/brief.py` and the agent's `stage` text action are on `main`. Without the script, assemble briefs by hand (*Briefs*). Without `stage`, wave 3's live checks wait for it; waves 0 to 2 do not need it.
- [ ] Plan review: a find-then-refute Workflow on the review model over this plan and the spec (description `M4 plan review`). Fix what it confirms (its first run's 50 findings are applied in `docs: M4 spec and plan revised after review`); `python3 scripts/check-plan-refs.py` on both prints `plan references ok`.
- [ ] Add the per-gate review to the Checks section of `docs/workflow.md` (owner, 2026-12-11). Set the board in `docs/status.md`, one row per task. Commit and push.

### Task T-P: Planning tools for M4 (Sonnet, lane `tools`)

**Files:** `scripts/plan/call_clusters.py`, `scripts/plan/engine_map.py`, `scripts/tests/test_call_clusters.py`, `scripts/tests/test_engine_map.py`.

- [ ] `call_clusters.py`: add this plan to `PLANS`; `ENGINE_LANES` gains `ident`, `names`, `grammar`, `mkobj`, `stacks`, `wish` and `invent`; `NOT_A_SLICE` gains `X1`, `X2` and `X3`. `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m4-identification.md --milestone M4` then sets wave 1's engine tasks against the clusters. Wave 2's clusters appear once P2 writes its tasks.
- [ ] `engine_map.py`: when a task has a line that starts `**Ports**`, `--card` and `--size --card` read exactly the functions on it, and resolve them from the C source as well as from the logic index. `call_clusters.py` already reads that line.
- [ ] Tests: one fixture plan with a **Ports** line naming a function that is not in the index; `--size` counts its lines.
- [ ] Merged into `feat/m4` before gate 0. It blocks nothing.

### Task X0: Extraction (Sonnet, lane `sim`)

X0 extracts and generates. It ports no logic and moves no golden.

**Files:**
- `scripts/extract/c_tables.py` and `scripts/extract/gen_rust.py`;
- `data/nethack-5.0/objects.toml` (regenerated) and new TOML files beside it for the tables below;
- `crates/nethacked-data/src/generated/` and `crates/nethacked-types/src/generated/` (generated), with the `mod` and `pub use` lines in `crates/nethacked-data/src/lib.rs`, `crates/nethacked-data/src/items.rs` and `crates/nethacked-types/src/lib.rs`;
- `crates/nethacked-data/tests/m4_tables.rs`.

**Interfaces produced:**
- `nethacked_data::ObjIdx`: C's `objects[]` index (0 to 462, the order of `objects.toml`), and `ItemKindId::obj_index(self) -> ObjIdx`, from a generated table. `ItemKindId` is not C's index: it holds the 440 named objects and then 33 `ART_*` kinds (`scripts/extract/gen_rust.py:287-288`, `c_id!(ItemKindId, 473)`), so the 23 unnamed objects (scroll labels SC01 to SC20 at C indices 326-345, wand looks WAN1 to WAN3) have no kind, and C still shuffles them (`obj_shuffle_range`, o_init.c:293-309). An `ART_*` kind maps to its base object's index.
- `nethacked_data::objclass(ObjIdx) -> &'static ObjClass`: one generated row per C object (463), with `descr` (C `OBJ_DESCR`), `name_known`, `merge`, `uses_known`, `charged`, `nowish`, `tough`, `unique`, `magic`, `color`, `material`, `prob`, `dir` and `level`; `objclass_of(ItemKindId)` goes through `obj_index`. A pack item with no C id has no generated row: X1's per-game state gives it one (Open owner question B).
- `nethacked_types::generated::grammar`: C's word lists, each a slice named after its C array, and `CAPITAL_MONS`: the `mons[]` half of `init_CapMons`' list (rumors.c:836, pass 1: a capitalized `pmnames` entry, skipping a unique that `the_unique_pm` rejects). Its bogusmon half is not modelled (rumors, M8).
- `nethacked_data::object_tables`: the other tables below, each named after its C array.

- [ ] Rename the flag `no_name_known` to `name_known` in `BIT_NAMES` (`scripts/extract/c_tables.py`) and regenerate. It is C's `nmkn` bit (objects.h:42, `BITS`): it is set on exactly the 139 objects that have no description.
- [ ] Extract with `c_array`, never by hand, the tables the spec's Part 1 lists, and also `compounds` (objnam.c:2786), `def_inv_order` (options.c:118), `sir_Terry_novels` (do_name.c:1591), `candy_wrappers` (read.c:283) and `tintxts` (eat.c:143). The word lists that `nethacked-i18n` reads go to `crates/nethacked-types/src/generated/`, because that crate depends only on `nethacked-types`.
- [ ] `python3 scripts/extract/c_tables.py --check` and `python3 scripts/extract/gen_rust.py --check` pass. `ItemInitProfile` and its generator stay as they are (Z1 removes them).
- [ ] Tests (`m4_tables.rs`), each fact read from C:
  - 463 rows by C index; 324 have a description and 139 have `name_known`; no row has both or neither; `obj_index` is in range for all 473 kinds, reaches 440 distinct rows, and the 23 unnamed rows are reached by no kind;
  - `CAPITAL_MONS` holds "Elvenking", "Kop Sergeant" and "Green-elf" and no lower-case name;
  - `one_off` maps `knife` to `knives` (objnam.c:2662), and `as_is` holds `boots`;
  - the first `spellings` entry maps `pickax` to `PICK_AXE` (objnam.c:3377);
  - `shuffle_classes` has seven classes and `shuffle_types` four types (`shuffle_all`, o_init.c:325).
- [ ] Goldens must not move.
- **Report handoff:** each generated name and where it lives, for X1 and wave 1.

### Task X1: State, accessors, actions and seams (Sonnet, lane `sim`, after X0)

X1 adds state and seams. Every default keeps today's behaviour, so no golden moves. It ports no C logic: where a stub needs logic, it stays empty.

**Files:**
- `crates/nethacked-arena/src/` (the object state, in a new file), and every `ItemRecord {` literal in the tree (56, half of them in `crates/nethacked-sim/tests/simulation_tests.rs`);
- `crates/nethacked-sim/src/world.rs` (the two fields and the `init_objects()` call), `src/lib.rs` (`mod` lines), `src/u_init.rs` (stub calls, and the private `fn mksobj` renamed `kit_mksobj` so G1 can add the public one) and `src/actions/stairs.rs` (stub calls only), `src/weapon.rs` (the material and erosion readers), `src/wear/names.rs` (the material reader only), `src/worn/ac.rs` (the erosion reader), `src/memory.rs` (the color reader), `src/actions/mod.rs` (the new arms);
- every new module of wave 1, empty or with stubs: in `crates/nethacked-sim/src/`, `o_init.rs`, `u_init/knows.rs`, `identify.rs`, `objnam.rs`, `objnam/{view,xname,doname,corpse,forms}.rs`, `mkobj.rs`, `mkobj/probs.rs`; in `crates/nethacked-i18n/src/`, `objnam/{mod,view,xname,doname,corpse,forms}.rs`, `grammar/mod.rs`, `discoveries.rs`, with their `mod` lines in `lib.rs`;
- `crates/nethacked-core/src/ast.rs`, and any exhaustive `ActionAst` match in the agent, terminal and wasm crates (a minimal arm);
- `scripts/plan/c_rust_map.toml`;
- `crates/nethacked-sim/tests/m4_seams.rs`.

**Interfaces produced:**
- `ItemRecord.obj: ObjState`, with C's `o_id`, `known`, `dknown`, `bknown`, `rknown`, `cknown`, `lknown`, `oeroded2`, `greased`, `nomerge`, `age`, `oeaten`, `odiluted`, `obroken`, `invlet`, `oname` and `corpsenm` (an optional species for an egg, tin, statue or figurine; a corpse keeps `corpse_species`, and `ItemRecord::is_corpse()` does not change, so no reader of corpses sees an egg). Today's `erosion` is C's `oeroded`, but the engine's readers use it as `greatest_erosion` (`WeaponObj.erosion`, `weapon.rs:24`; `arm_bonus` in `worn/ac.rs:23`), so X1 adds `SimulationWorld::greatest_erosion(ItemId)`: the larger of `erosion` and `obj.oeroded2`. `ObjState::default()` is the staged state: every knowledge bit set.
- `SimulationWorld.objects: ObjClasses`, C's mutable `objects[]` and `disco[]`, indexed by X0's `ObjIdx` (463 rows, then one row per pack item with no C id: Open owner question B). Each accessor takes an `ItemKindId` and maps it through `obj_index`; I1 and the probe use the `_at(ObjIdx)` form, because the 23 unnamed objects have no kind. One accessor per C field: `oc_name_known(kind)`, `oc_encountered(kind)`, `oc_uname(kind)`, `oc_descr(kind)`, `oc_color(kind)`, `oc_material(kind)`, `oc_tough(kind)`, `oc_prob(kind)`, `oclass_prob_total(class)`, `wan_nothing_dir()`, `disco(class)`, and a public setter for each, for the lanes and their tests.
- `SimulationWorld::discover_all()`: every type known and encountered. For tests of mechanics only.
- `SimulationWorld::set_bknown(id, on)`: C `set_bknown` (mkobj.c:1864); its `update_inventory` is display only.
- `SimulationWorld.ident: u32`: C's `svc.context.ident`, which starts at 2 (`newgame`, allmain.c:773). X1 adds the counter only; G1 adds `next_ident()` and is its one owner.
- `ActionAst::{DropCount, PickUpSome, CallType, NameItem, CallFloor, RenameDiscovery, Adjust}`, each reaching the engine's not-yet line and spending no time.
- Stubs with call sites: `init_objects()` in `o_init.rs`, called just before `u_init_inventory()` in `world.rs`; `oinit()` in `mkobj/probs.rs`, called on every level arrival in `unpack_or_generate_level` (`actions/stairs.rs`): where a new level is filled and where a cached level is restored (C `makelevel` mklev.c:1264, `sp_lev.c:6007`, and `goto_level` do.c:1713); `knows_role(role)` and `knows_race()` in `u_init/knows.rs`, called at the end of `u_init_role` and `u_init_race`; `discover_kit_object(id)` at the marker in `ini_inv_use_obj`.
- Stubs without call sites: `observe_object(id)`, `discover_object(kind, mark_as_known, mark_as_encountered, credit_hero)` and `makeknown(kind)` in `o_init.rs`; `setgemprobs(level)` and `init_oclass_probs()` in `mkobj/probs.rs`.

- [ ] The object state and the per-game state, both serialized with the world. A new world's per-game state changes nothing: no look moved, every type's name known, nothing encountered, no user names, the generated probabilities. I1 turns C's values on.
- [ ] **Readers move to the per-game accessors, in this step.** The two places that build an object's material (the weapon view in `src/weapon.rs` and `material` in `src/wear/names.rs`) read `oc_material`; `object_glyph` (`src/memory.rs:50-57`, today `nethacked_data::item_color`) reads `oc_color`, because C's `shuffle` swaps the color with the look (o_init.c:113); the erosion readers (`weapon.rs:140`, `worn/ac.rs:23`) read `greatest_erosion`. Nothing moves while no type is shuffled and `oeroded2` is 0.
- [ ] `init_objects()` sits where the world can first draw. C runs it before `mklev()` (`newgame`, allmain.c:783 and allmain.c:807); the engine's first level is made before the world exists. Say so in a comment; M6 moves the call.
- [ ] `scripts/plan/c_rust_map.toml`: add an atom for each new object field and each `objects[]` accessor, so wave 1's skeletons arrive mapped; `python3 scripts/tests/test_c_rust_map.py` passes.
- [ ] `world.rs`, `actions/stairs.rs` and the arena's `lib.rs` are over the file cap: see *Code rules*.
- [ ] Tests (`m4_seams.rs`):
  - `staged_object_is_fully_known`;
  - `greatest_erosion_is_the_larger_kind`;
  - `new_world_looks_are_generated_descriptions`: `oc_descr` of every type equals its generated description;
  - `discover_all_leaves_nothing_unknown`;
  - `new_actions_say_not_yet_and_take_no_time`;
  - `state_round_trips_through_save`;
  - `oinit_runs_on_a_new_level_and_on_a_return`: the stub's call counter goes up once on arriving at a new level and once on returning to a cached one (G2 replaces the counter).
- [ ] Goldens must not move.
- **Report handoff:** every accessor, setter and stub with its file and signature. The briefs of wave 1 carry it.

### Task O4: Oracle kit and traces (Sonnet, lane `oracle`)

**Files:** `scripts/oracle/{rnglog.patch,driver.c,record.py,probe.lua}`, `scripts/oracle/scenarios/*.{lua,script}`, `tests/oracle/traces/*.trace`, `tests/oracle/grammar/cases.jsonl`, `tests/oracle/README.md`, and the step-mark parser in `crates/nethacked-sim/src/oracle.rs`.

- [ ] **Record from process start.** Today logging starts off and a script turns it on. Add an environment switch read before the first draw, and a scenario key that sets it.
- [ ] **Step marks.** One `step <name> ident=<n>` line before each step of `newgame`: `init_objects` (allmain.c:783), `role_init`, `init_dungeons`, `init_artifacts`, `u_init_misc`, `mklev` (allmain.c:807), `makedog`, `u_init_inventory_attrs` (allmain.c:816) and `u_init_skills_discoveries` (allmain.c:824). The stored trace keeps the draws of `init_objects`, `u_init_inventory_attrs` and `u_init_skills_discoveries`. For any other step it keeps one line with the draw count, so a trace stays under the 200 KB cap.
- [ ] **Probe lines.** After startup: one line per object type from C's Lua `obj.class` (`descr`, `color`, `material`, `name_known`, `encountered`, `uname`, `tough`, `prob`; nhlobj.c:171-235), and one per pack object from `totable` (`o_id`, `otyp`, `quan`, `spe`, BUC, erosion and every knowledge bit). No Lua call exposes `disco[]`, so the trace also keeps the `\` menu as C prints it after startup: the order of discovery.
- [ ] **Record every trace in the spec's Part 8 table.** For `mksobj-all`, make each type with `obj.new` and an id, which calls `mksobj(id, TRUE, FALSE)` (`l_obj_new_readobjnam`, nhlobj.c:370), then print its fields. Number the `startup-valkyrie` runs until one has two food rations.
- [ ] **Not on the first move.** Scenarios run through `#wizloadlua` after `des.finalize_level()`, which clears `in_mklev` (mklev.c:1551), and `moves` is 1. Then `may_generate_eroded` is false (mkobj.c:180) and `mkbox_cnts` empties every sack and oilskin sack (mkobj.c:324), so a trace recorded the usual way proves nothing about erosion, proofing, grease or a sack's contents. `mksobj-all`, `mkobj-random` and `mkbox-contents` pass at least one turn before `log on`, so their header reads `moves` >= 2. One extra run, `mksobj-all-move1`, stays at move 1 to pin the first-move rule the kit depends on. The README states both.
- [ ] **Grammar table.** The new table `tests/oracle/grammar/cases.jsonl`, in the dice table's format, from C's Lua `nh.makeplural`, `nh.makesingular` and `nh.an` over every object name and description, every monster name, and every entry of C's word lists, which the recorder reads from the C source itself with `c_array` (`scripts/extract/c_tables.py`), not from X0's output: the Oracle batch and the Seams batch run at the same time and X0's lists reach `feat/m4` at gate 0.
- [ ] If C cannot stage a scenario in wizard mode, say so in the report and the README, and record nothing for it. Wizard mode takes the other side of every `wizard` test in `readobjnam`: `wish-forms` records the wizard path only. Its wishes must not reach those branches (the Amulet of Yendor and the other unique items, a magic lamp, a wand of wishing, an artifact, gold over 5000, a figurine or statue of a unique monster, "trapped"); the README lists the branches (objnam.c:4040, 4537, 4550, 5002-5026, 5064, 5073-5077, 5097-5102, 5181-5182, 5209-5216, 5262-5265, 5287, 5293, 5343, 5373-5374). Q2 tests them from the sheet.
- [ ] `cargo test -p nethacked-sim --locked` still passes.
- **Report handoff:** each trace and table with what it covers and its step marks, for the tasks that replay them.

### Task A0: Command wiring (Sonnet, lane `agent`, after X1)

A0 is wiring only (spec, *Owner decisions on execution* 2). It writes no filter, prompt, text or refusal: those are A1 and A2. Its brief starts from `python3 scripts/plan/api_map.py --flow Inventory,Pickup,Drop`.

**Files:** `crates/nethacked-agent/src/{command,keymap,commands,mcp,graphql}.rs`, `crates/nethacked-agent/src/commands/m4.rs`, the step-name lists under `crates/nethacked-agent/src/bin/`, the `stage` action's file, `crates/nethacked-wasm/src/command.rs`, minimal arms and `crates/nethacked-tui/src/keys.rs` in `crates/nethacked-tui`, `crates/nethacked-agent/tests/m4_commands.rs`.

**Interfaces produced:**
- `Command::{Discoveries, ClassDiscoveries, Call, Name, Adjust, InventType}`.
- `MenuItem.heading: bool`, for class headings in a menu.
- `M4_STEP_ACTIONS` beside `M3_STEP_ACTIONS`, with the text names `drop_count`, `pickup_some`, `call_type`, `name_item`, `call_floor`, `rename_discovery` and `adjust`.
- `stage` keys for an item's `known`, `dknown` and `bknown`, and `type_known` for its type.

- [ ] Map C's keys from the generated commands table. In `cmd.c` they are: `known` (cmd.c:1750), `knownclass` (cmd.c:1752), `call` (cmd.c:1687), `name` (cmd.c:1773), `adjust` (cmd.c:1673) and `inventtype` (cmd.c:1742).
- [ ] Each new command and action reaches the engine's not-yet line until its engine task lands.
- [ ] If `stage` is not on `main` yet, leave its keys out and say so in the report; A3 adds them.
- [ ] **The terminal's keys** (Owner answer 3). `default_keymap()` is built from the commands table, so A0's `known` and `knownclass` rows bind `\` and the backtick, and the terminal answers both itself (`keys.rs:24-26`; its test `local_keys_never_take_a_bound_key`, `keys.rs:176-186`, would fail). In `keys.rs` the language switch answers `L` only, its `\` help row goes (the Ukrainian layout's `ґ` still maps to `\`), and the turn counter's `LocalKey::ToggleTime` leaves the backtick for `O`, C's options key (Owner answer D: until the options menu of M8, `O` toggles C's `time` option, optlist.h:762). The test lists `?`, `L`, `#`, `~` and `O`. `cargo test -p nethacked-tui` passes at A0's commit.
- [ ] Tests (`m4_commands.rs`): each key resolves to its command; each text name reaches its `ActionAst`; MCP, JSON-RPC, GraphQL and wasm accept every name in `M4_STEP_ACTIONS`; `stage` sets each new key; `\` and the backtick are no local keys of the terminal.
- [ ] Goldens must not move.

### Task I1: Shuffled appearances (Opus, lane `ident`)

**Ports** (card and sheet each): `init_objects`, `shuffle`, `shuffle_all`, `obj_shuffle_range`, `randomize_gem_colors`, `objdescr_is`.

**Files:** `crates/nethacked-sim/src/o_init.rs`, `crates/nethacked-sim/tests/o_init_tests.rs`.

- [ ] `init_objects` fills X1's per-game state over C's 463 object indices, the 23 unnamed objects included: their looks take part in the shuffle although they have no `ItemKindId`. First each type's known-name flag takes C's starting value: known exactly when the type has no description (the repair loop of `init_objects`, o_init.c:210-224). Then the draws, in C's order: `randomize_gem_colors` (o_init.c:89-95), then `shuffle_all` — the seven classes with their material (o_init.c:339), then the four armor ranges without (o_init.c:344) — then the wand of nothing's direction (`init_objects`, o_init.c:234).
- [ ] `shuffle` (o_init.c:113) swaps the description, toughness and color of two types, and the material when asked. A type whose name is known keeps its look: the pick is drawn again until it lands on an unknown type (o_init.c:129).
- [ ] `obj_shuffle_range` (o_init.c:269): potions stop before water (o_init.c:292); amulets, scrolls and spellbooks stop at the first unique or non-magic type (o_init.c:300); rings, wands and venom take the whole class.
- [ ] `init_objects` calls `setgemprobs` and `init_oclass_probs` where C does (o_init.c:187, o_init.c:227). They are X1's stubs; G2 fills them. They draw nothing.
- [ ] `objdescr_is` (o_init.c:352) compares a per-game look with a word. Nothing in the engine calls it yet; later milestones do.
- [ ] A pack item with no C id takes no part in the shuffle.
- [ ] Tests (`o_init_tests.rs`):
  - replay the `init_objects` step of `startup-valkyrie-01` and `startup-wizard-01`: the tape is used up exactly, and every type's description, color and material equal the probe lines;
  - `same_seed_same_looks` and `two_seeds_differ`;
  - `known_names_keep_their_look`;
  - `looks_survive_save_and_restore`;
  - `floor_color_follows_the_look`: an unknown potion or spellbook on the map is drawn in its look's color, not its type's (X1 pointed `object_glyph` at `oc_color`).
- [ ] Goldens: may move (the shuffle's draws come before every other draw). Report the causes.
- **Report handoff:** any reader of a type's fact that still reads the static table (`git grep -n 'item_color\|ITEM_COLORS'`), for wave 2.

### Task I2: Discoveries, starting knowledge, identify (Opus, lane `ident`, after I1)

**Ports** (card and sheet each): `discover_object`, `observe_object`, `undiscover_object`, `interesting_to_discover`, `knows_object`, `knows_class`, `fully_identify_obj`, `identify`, `set_cknown_lknown`, `count_unidentified`, `identify_pack`, `learn_unseen_invent`, `not_fully_identified`, `skill_based_spellbook_id`. Also the 47 `knows_object` and `knows_class` call lines of `u_init_role` (18) and `u_init_race` (29), and the two `discover_object` lines of `ini_inv_use_obj`.

**Files:** `crates/nethacked-sim/src/o_init.rs`, `src/u_init/knows.rs`, `src/identify.rs`, `src/skills/mod.rs` (its two `skill_based_spellbook_id` markers), `crates/nethacked-i18n/src/discoveries.rs`, `crates/nethacked-sim/tests/discover_tests.rs`.

- [ ] `discover_object` (o_init.c:454) keeps C's four arguments. It adds the type to its class's discoveries once. It exercises Wisdom only when the name becomes known and the hero is credited (o_init.c:483): this is F56's missing draw. `makeknown` is `discover_object` with all three flags set (hack.h:1530). The Samurai clause uses X0's `Japanese_items`. `gem_learned` is shop prices: not modelled (M5).
- [ ] `observe_object` (o_init.c:442): nothing while hallucinating; it sets `dknown` and marks the type encountered without making it known.
- [ ] Starting knowledge fills `knows_role` and `knows_race`. `knows_object` (u_init.c:575) discovers without encounter or credit; its pauper test has no engine counterpart: not modelled. `knows_class` (u_init.c:586) keeps its exclusions. Port every call line of `u_init_role` (u_init.c:637) and `u_init_race` (u_init.c:792) in C's order. The engine has nine roles (`RoleId`, `crates/nethacked-data/src/roles.rs:10-20`): port the lines of those nine and all of `u_init_race`; the lines of Caveman, Priest, Ranger and Samurai become `// not modelled: role not in the engine (M7)` (Open owner question A). A Wizard's case (`ini_inv(Wizard)`, u_init.c:774-778) has no `knows_object` call: its starting knowledge is the kit's discoveries plus `skill_based_spellbook_id` (spell.c:864, called by `skill_init`, weapon.c:1810), which is why that function is on this task, not I3.
- [ ] Kit discoveries fill `discover_kit_object`: the type of a kit object that has a description and is `known` (`ini_inv_use_obj`, u_init.c:1258), and the potion of oil for an oil lamp (u_init.c:1260).
- [ ] `fully_identify_obj` (invent.c:2637) and `identify` (invent.c:2651), which prints the object with the existing `prinv`.
- [ ] `identify_pack` (invent.c:2711): the count of unidentified objects; "You have already identified %s of your possessions." (invent.c:2719); the identify-everything branch. The branch that identifies a limited number asks through a menu inside the action: return the limit and leave a `// not modelled: menu_identify (D3)` comment (Owner answer 1). Its traditional-style loop (`ggetobj`) is not modelled: the engine has one menu style.
- [ ] `learn_unseen_invent` (invent.c:2750) and `not_fully_identified` (objnam.c:1787). C's `learn_unseen_invent` works through `xname`, whose observing is N1's (another lane): I2 inlines its side effects (`observe_object` unless blind, the Cleric's `bknown`, objnam.c:627-630) and marks `addinv_core2` (invent.c:2766) `// not modelled: addinv_core2 (K1)`.
- [ ] **End of game** (C `really_done`, end.c:1257-1262, and the artifact lines of `artifact_score`, end.c:925-927). The disclosure identifies the pack as C does: `discover_object(otyp, TRUE, TRUE, FALSE)` and `known`, `bknown`, `dknown` and `rknown` set on each object, with `set_cknown_lknown`. This changes `disco[]` and the dumped discoveries. I2 ports it as one function that A3's disclosure wiring calls. It is not `override_ID` (that is `^I` and `stage`, N1).
- [ ] Tests (`discover_tests.rs`):
  - `makeknown_exercises_wisdom_once`: the first discovery of a type takes the exercise draw, the second draws nothing;
  - `observe_marks_encountered_not_known`;
  - `valkyrie_start_knowledge` and `wizard_start_knowledge`: the known types equal the probe lines of `startup-valkyrie-01` and `startup-wizard-01`, and the discovery order equals the `\` menu recorded after startup (no Lua call exposes `disco[]`);
  - `end_of_game_identifies_the_pack`;
  - `identify_pack_all`, and C's line when nothing is left to identify.
- [ ] Goldens: may move. Report the causes.

### Task I3: Identification by use (Opus, lane `ident`, after I2)

M3 left a `(M4)` marker wherever C learns something about an object. This task ports the call at each marker.

**Ports** (card and sheet each): `learnring`, `learnwand`, `learnscroll`, `learnscrolltyp`, `speed_up`; the discovery lines of `dopotion` (potion.c:631-637); and, at each marker, the one C call it names.

**Files:**
- in `crates/nethacked-sim/src/`: `wear/{accessory,amulet,body,limbs,off,on,ring}.rs`, `wield.rs`, `wield/{quiver,swap}.rs`, `worn.rs`, `throw.rs`, `throw/{thit,breaks}.rs`, `props/timeout.rs`, and `actions/items.rs` (the `speed_up` stub and the discovery lines of `handle_quaff` and `handle_read`), `actions/wand.rs`, `actions/wand/` and `actions/engrave.rs` (the call sites of `learnwand`, by the one-time grant);
- `crates/nethacked-sim/tests/accessory_tests.rs` (by the one-time grant);
- `crates/nethacked-sim/src/identify/by_use.rs`, `crates/nethacked-sim/tests/by_use_tests.rs`;
- comment-only re-labels in `uhitm.rs` and `props/effects/tele.rs`.

- [ ] List the markers with `git grep -n 'M4)' crates/nethacked-sim/src`. For each one in your files, read the C function its `// C:` line cites, port the call and delete the marker:
  - `makeknown` (16 sites) and `learnring` (8 sites; do_wear.c:1193);
  - `set_bknown` (7 sites) and the `known` flag C sets on a worn armor (7 sites);
  - the `bknown` tests: a curse the hero knows of refuses without spending the move (the markers in `wear/on.rs`, `wear/off.rs`, `wield/quiver.rs` and `throw.rs`);
  - `learn_unseen_invent` in `wear/accessory.rs`, `dknown` in `props/timeout.rs`, `oc_tough` in `throw/thit.rs`, and the mirror's and the egg's luck in `throw/breaks.rs` (`breakobj`, dothrow.c:2480);
  - the two `skill_based_spellbook_id` markers in `skills/mod.rs` are I2's.
- [ ] `speed_up` (potion.c:2919) replaces the stub in `actions/items.rs` (F33).
- [ ] **Quaffing.** `handle_quaff` (`actions/items.rs`) is a stub that tests `item.name.contains(..)`, not C's `dodrink`, and no marker names it. Port `dopotion`'s discovery lines: a potion whose `dknown` is set and whose name is unknown becomes known with `more_experienced(0, 10)` when nothing was left unnoticed (`potion_unkn` is 0), else `trycall` (D2's; leave a marker). Only the three potions the engine ports (`quaff_attribute_potion`, `crates/nethacked-sim/src/attributes.rs:335`) have `potion_unkn`: read each one's count from its sheet. The potions of `discover-by-use` are those three. The rest of `dodrink` is not modelled (M7).
- [ ] **Wands and scrolls.** C calls `learnwand` from zap.c, engrave.c:1055 and worn.c:562, and `learnscroll` from read.c and teleport.c. List the C call sites with `git grep -n 'learnwand(\|learnscroll(\|learnscrolltyp(' NetHack-5.0.0/src`; wire each one that lies in a function the engine already has (`engine_map.py --functions` says which), and mark the others `// not modelled: <function> (<milestone>)`. The report lists both. If more than ten sites need the grant, wire the wand calls in `actions/wand.rs` and report the rest as a repair task.
- [ ] Re-label, do not port: `erode_obj` in `throw/breaks.rs` (M6); `weaphit` and `hmon_hitmon_misc_obj` in `uhitm.rs` and `throw/thit.rs` (M5); the wand of stasis in `props/effects/tele.rs` (M7).
- [ ] Leave for wave 2: `trycall` in `wear/amulet.rs` (D2), `gem_accept` in `throw/thit.rs` (D3), and every marker in `throw/flight.rs`, `throw/up.rs`, `wield/swap.rs` (its `doaltarobj`) and `actions/burden.rs`. The markers in `wear/names.rs` belong to N2.
- [ ] Tests (`by_use_tests.rs`):
  - replay `discover-by-use`, after `accessory_tests.rs` is updated: delete `draws_but_discoveries` and `c_lines` (`accessory_tests.rs:348-363`), attach the full tape, and set the ring's look to the trace's ("granite") through X1's setter, so the ring and amulet replays expect C's `exercise(A_WIS)` draw (F56 closes here);
  - `ring_shows_itself_and_is_discovered`, and `ring_with_no_visible_effect_stays_unknown` (`learnring`'s `observed`);
  - `known_curse_refuses_without_a_move`, and the unknown curse spends the move and becomes known;
  - `speed_up_lasts`.
- [ ] Goldens: may move (the exercise draw of a first discovery). Report the causes.
- **Report handoff:** every marker left, with its file, line and owner. Two test comments name M4 and belong to F1: `throw_tests.rs:439` and `worn_tests.rs:167`.

### Task N1: `xname` (Opus, lane `names`)

**Ports** (card and sheet each): `xname_flags`, `xname`, `obj_typename`, `simple_typename`, `safe_typename`, `obj_is_pname`, `xcalled`, `the_unique_obj`, `the_unique_pm`, `Japanese_item_name`, `fruitname`, `fruit_from_indx`.

**Files:** `crates/nethacked-sim/src/objnam.rs`, `src/objnam/{view,xname}.rs`, `crates/nethacked-i18n/src/objnam/{mod,view,xname}.rs`, `crates/nethacked-sim/tests/objnam_tests.rs`, `crates/nethacked-i18n/tests/objnam.rs`.

**Interfaces produced:**
- `nethacked_i18n::objnam::ObjView`: plain data, everything `xname_flags` and `doname_base` read of an object, its type and the hero. Its `cleric` and `samurai` flags are false for every engine role (the engine has no Priest, Samurai, Ranger or Caveman: Open owner question A).
- `nethacked_i18n::objnam::xname(&ObjView, Locale) -> String`.
- `SimulationWorld::obj_view(&self, ItemId) -> ObjView`, and `ObjView::plain(name, quan)`: a view of a named object with every flag at its staged default, for the weapon texts, the agent's literals and tests.
- `SimulationWorld::xname_observe(&mut self, ItemId) -> String`: observes, then names, as C.
- The existing `SimulationWorld::xname(&self, ItemId)`, `an_xname` and `the_xname` (`crates/nethacked-sim/src/wear/names.rs:190-218`) keep their names and signatures and store nothing: a second inherent method of the same name would be error E0592, and their 8 callers all sit in `wear/` and hold `&self`. N2 repoints their bodies at the one implementation; a caller that C observes through moves to `xname_observe` where it holds `&mut self`.

- [ ] **The split.** The sim collects the view; `nethacked-i18n` renders it. English follows `xname_flags` (objnam.c:581) branch by branch. Ukrainian reads the same view.
- [ ] **Naming changes knowledge, as C.** Unless blind or naming from a distance, `xname_flags` calls `observe_object` (objnam.c:628), and a Cleric learns the BUC (objnam.c:630). `xname_observe` does both through X1's stub; the `&self` forms compute the text C would give after observing and store nothing.
- [ ] `iflags.override_ID` (`xname_flags`, objnam.c:632) is a flag of the view, set by `stage` and by the `^I` menu (C: `display_pickinv`, invent.c:3080; the reroll menu, invent.c:2580). The end-of-game disclosure does not use it: it identifies the pack (I2). It is not a player option.
- [ ] Every class case of the switch (`xname_flags`, objnam.c:671). The look comes from `oc_descr`, the user's type name from `oc_uname`. "pair of" for lenses (objnam.c:695) and for boots and gloves (objnam.c:725) closes F58; "set of" for dragon scales (objnam.c:722); "labeled" (objnam.c:864); "named" (objnam.c:999).
- [ ] **Plural.** `xname_flags` pluralizes with `makeplural` when the quantity is not 1. Call today's `nethacked_i18n::makeplural`; E2 replaces its body behind the same signature. Mark a test that needs an irregular plural as ignored with the reason `grammar` and list it in the report; F1 turns it on.
- [ ] `obj_typename` (objnam.c:201) and `simple_typename` (objnam.c:298) for the discoveries list and the type-name prompts of wave 2.
- [ ] The engine has no fruit option: `fruitname` gives C's default fruit.
- [ ] Tests:
  - `objnam.rs` (i18n), a table with one row per class case and knowledge state: unseen, seen and unknown, called, known; a unique; a Samurai's names and a Cleric's learned BUC (both by the view's flags);
  - `objnam_tests.rs`: `unknown_ring_shows_its_look` after a shuffle set through X1's setters; `pair_of_boots`; `called_type_shows_the_users_name`. The Cleric's rule (`Role_if(PM_CLERIC)`, objnam.c:629-630) has no sim test: `// not modelled: the Priest role (M7)`.
- [ ] Goldens: may move. Report the causes.
- **Report handoff:** the fields of `ObjView`, for N2, N3 and E3. The Forms batch starts from this task's commit.

### Task N2: `doname`, garment names, the old copies (Opus, lane `names`, after N1)

**Ports** (card and sheet each): `doname_base`, `doname`, `doname_with_price`, `doname_vague_quan`, `Doname2`, `add_erosion_words`, `erosion_matters`, `armor_simple_name`, `suit_simple_name`, `cloak_simple_name`, `helm_simple_name`, `gloves_simple_name`, `boots_simple_name`, `shield_simple_name`, `shirt_simple_name`.

**Files:** `crates/nethacked-sim/src/objnam/doname.rs`, `src/wear/names.rs`, `src/wield/names.rs`, `crates/nethacked-i18n/src/objnam/doname.rs`, `crates/nethacked-i18n/src/weapons/{objnam,throw,wield,skip}.rs`, `crates/nethacked-i18n/src/weapons.rs`, `crates/nethacked-i18n/src/worn_menus.rs`, the `ObjName` line of `crates/nethacked-i18n/src/lib.rs`, the `ObjName` literals in `crates/nethacked-agent/src/{messages,naming}.rs` and `crates/nethacked-agent/tests/weapons_commands.rs` (one-time grant), and N1's two test files.

**Interfaces produced:**
- `nethacked_i18n::objnam::doname(&ObjView, Locale) -> String`.
- `SimulationWorld::doname_observe(&mut self, ItemId) -> String`. The existing `doname(&self, ItemId)` (`wear/names.rs:227`) keeps its name and signature and stores nothing; its body calls the one implementation.

- [ ] The prefix order is `doname_base`'s (objnam.c:1223): the quantity, "some" or the article (objnam.c:1287); "empty" (objnam.c:1316); the BUC word (objnam.c:1325-1348); "trapped" (objnam.c:1357); the lock state (objnam.c:1363-1367); "greased" (objnam.c:1371); then, by class, "poisoned", the erosion words (objnam.c:1421), the enchantment when `known` (objnam.c:1423) and a wand's charges (objnam.c:1486); a container's item count (objnam.c:1379).
- [ ] `flags.implicit_uncursed` (`doname_base`, objnam.c:1328) is on, C's default. The engine has no option for it.
- [ ] `add_erosion_words` (objnam.c:1143): both erosion kinds and the proof word, each only when C shows it.
- [ ] The worn and wielded phrases M3 wrote in `worn_phrase_en` and `worn_phrase_uk` move in unchanged.
- [ ] Articles use today's `nethacked_i18n::an`; E1 replaces its body. The same `grammar` rule as N1 for tests.
- [ ] Not modelled: the price and unpaid marks (`doname_base`, objnam.c:1654; M5); lit and leash marks (M7); a partly eaten mark is rendered from `oeaten`, which a wish and a meal set (GR-R20).
- [ ] The garment names test `dknown`, then read the known name or the per-game look, as C (`gloves_simple_name`, objnam.c:5532). This removes the two look markers in `wear/names.rs`.
- [ ] **The old copies become calls, and the sixth place goes.** The names are built in six places (spec, Part 1). `xname`, `an_xname`, `the_xname` and `doname` in `wear/names.rs` and `obj_name` and `prinv` in `wield/names.rs` keep their signatures and call the one implementation (T13's duplicate `prinv_worn` is already gone, M3 commit 9a55eef). The weapon texts in `nethacked-i18n` do not: their `ObjName { name, quan, spe }` (`weapons/objnam.rs:13-20`) holds the true name only, so it cannot carry a look, a user's name, BUC or erosion, and `xname`, `doname` and the private `doname2`, `mshot_xname` and `the` of `weapons/throw.rs` build names from it. N2 replaces `ObjName` by `ObjView` (a copy with `quan: 1` is how `you_volley` names one of a stack), makes `Named` in `wield/names.rs` hold an `ObjView` from `obj_view`, points `weapons/{objnam,throw,wield,skip}.rs` and `worn_menus.rs` at `objnam::xname` and `doname`, and deletes the private copies. The two `ObjName` literals in the agent crate and its test become `ObjView::plain(name, quan)` (N1 adds that constructor). `otense`, `yname2` and `yobjnam2` stay as they are (F1).
- [ ] Tests:
  - a table row per prefix and per class tail in `objnam.rs`;
  - replay `names-pack`: every line of the `i` menu and, with `override_ID`, of the `^I` menu;
  - `uncursed_only_where_c_shows_it`: the cases of the `implicit_uncursed` test;
  - `enchantment_hidden_until_known`, `wand_charges_when_known`, `rusty_and_very_corroded`;
  - `wield_and_throw_lines_show_the_look`: an unknown ring-shaped or wand-shaped object that is wielded or thrown is named by its look in the line (a staged world with a shuffle set through X1's setters).
- [ ] Goldens: may move. Report the causes.
- **Report handoff:** every caller of a `&self` form that C observes through, with file and line, for wave 2.

### Task E1: Articles and verbs (Opus, lane `grammar`)

**Ports** (card and sheet each): `just_an`, `an`, `An`, `the`, `The`, `CapitalMon`, `otense`, `vtense`.

**Files:** `crates/nethacked-i18n/src/grammar/`, the body of `an` in `crates/nethacked-i18n/src/lib.rs`, `crates/nethacked-i18n/tests/grammar.rs`.

- [ ] Pure text functions over X0's word lists, English only. `an` in `lib.rs` keeps its signature and calls the port.
- [ ] `just_an` (objnam.c:2109) with every exception C lists. The definite article likewise: C's `the` (objnam.c:2171, whose comment names `type_is_pname`) tests `CapitalMon` (rumors.c:791, objnam.c:2187) over X0's `CAPITAL_MONS`, so `the("Elvenking")` and `the("Kop Sergeant")` keep their "the". Its fruit test (`fruit_from_name`, objnam.c:2191, with `artifact_name`) is `// not modelled: the fruit option (M8)`; the bogusmon half of C's list is not modelled either (rumors, M8).
- [ ] `vtense` (objnam.c:2563) with `special_subjs`; `otense` (objnam.c:2531) takes the plural flag instead of the object.
- [ ] Tests (`grammar.rs`): every `an` row of `tests/oracle/grammar/cases.jsonl`, none skipped; a `the` and a `vtense` case for each branch of their sheets, including the two `CapitalMon` names above.
- [ ] Goldens: may move (an article in a message). Report the causes.

### Task E2: Plurals and singulars (Opus, lane `grammar`, after E1)

**Ports** (card and sheet each): `singplur_lookup`, `singplur_compound`, `makeplural`, `makesingular`, `ch_ksound`, `badman`.

**Files:** `crates/nethacked-i18n/src/grammar/`, the body of `makeplural` in `crates/nethacked-i18n/src/lib.rs`, `crates/nethacked-i18n/tests/grammar.rs`.

- [ ] `makeplural` (objnam.c:2836) and `makesingular` (objnam.c:3037), each rule in C's order, with `singplur_lookup` (objnam.c:2708), `singplur_compound` (objnam.c:2783), `ch_ksound` (objnam.c:3168) and `badman` (objnam.c:3194) over X0's lists.
- [ ] `makeplural` in `lib.rs` keeps its signature and calls the port.
- [ ] Tests: every `makeplural` and `makesingular` row of the table passes, none skipped.
- [ ] Goldens: may move. Report the causes.

### Task N3: Other name forms (Opus, lane `grammar`, after E2 and N1; merge N1's commit first)

**Ports** (card and sheet each): `corpse_xname`, `cxname`, `cxname_singular`, `minimal_xname`, `mshot_xname`, `distant_name`, `killer_xname`, `short_oname`.

**Files:** `crates/nethacked-i18n/src/objnam/corpse.rs`, `crates/nethacked-sim/src/objnam/corpse.rs`, `crates/nethacked-sim/tests/objnam_forms_tests.rs`.

- [ ] Each form is built on N1's view and `xname`. `corpse_xname` (objnam.c:1824) with its flags; `cxname` (objnam.c:1924) is `xname` that also names a corpse's monster.
- [ ] `distant_name` (objnam.c:347) has two branches. When the object is in sight and within `neardist` (or is an artifact) it calls the naming function directly (objnam.c:387-393), so `xname` observes and sets `dknown`; otherwise it raises `gd.distantname` and the naming function does not observe (objnam.c:401-403). It also zeroes `o_id` during game over (objnam.c:382-384).
- [ ] `killer_xname` (objnam.c:1942) is not `override_ID`. For the death text it sets `known` and `dknown` and the type's `oc_name_known`; it clears `bknown`, `rknown`, `greased`, `opoisoned`, the BUC (except holy and unholy water), the object's own name (an artifact keeps its) and the type's user name; it returns `bare_artifactname` for an artifact and "deadly slime mold" for the fruit; it applies an article when the quantity is 1; then it restores everything. `xname`'s observe still marks the type encountered.
- [ ] `minimal_xname` (objnam.c:1038) and `short_oname` (objnam.c:2009) for prompts.
- [ ] Not ported: `mimic_obj_name` (M5); `fruit_from_name` and `reorder_fruit` (the fruit option, M8).
- [ ] Tests: `corpse_names_its_monster`; `distant_name_observes_a_near_visible_object_and_not_a_far_one`; `killer_name_for_a_poisoned_named_cursed_and_called_object` (what C reveals and hides, as listed above); `short_name_fits_the_limit`.
- [ ] Goldens: may move. Report the causes.

### Task E3: Object forms (Opus, lane `grammar`, after N3)

**Ports** (card and sheet each): `aobjnam`, `yobjnam`, `Yobjnam2`, `Tobjnam`, `yname`, `Yname2`, `ysimple_name`, `Ysimple_name2`, `simpleonames`, `ansimpleoname`, `thesimpleoname`, `actualoname`, `bare_artifactname`, `singular`, `safe_qbuf`.

**Files:** `crates/nethacked-i18n/src/objnam/forms.rs`, `crates/nethacked-sim/src/objnam/forms.rs`, `crates/nethacked-sim/tests/objnam_forms_tests.rs`.

- [ ] Each wraps N1's and N3's names with E1's and E2's grammar, as C: `aobjnam` (objnam.c:2244), `yname` (objnam.c:2359), `simpleonames` (objnam.c:2428), `safe_qbuf` (objnam.c:5624).
- [ ] `yname` says "your" for what the hero carries. The shopkeeper's and a monster's possessive are not modelled (M5).
- [ ] Do not edit `i18n/src/weapons/objnam.rs`: F1 points its `yname2` and `yobjnam2` here.
- [ ] Tests: `aobjnam_counts_and_agrees`, `yname_of_a_carried_stack`, `simple_names_use_no_hidden_knowledge`, `safe_qbuf_shortens_in_cs_order`. The `names-events` replay is F1's (it needs `doname`, which is N2's, and the Forms batch starts from N1's commit only).
- [ ] Goldens: may move. Report the causes.

### Task G1: `mksobj` and what it calls (Opus, lane `mkobj`)

**Ports** (card and sheet each): `mksobj`, `mksobj_init`, `next_ident`, `nextoid`, `mkobj_erosions`, `may_generate_eroded`, `unknow_object`, `clear_dknown`, and the callees whose draws `mksobj` reaches: `blessorcurse`, `bless`, `curse`, `rndmonnum`, `rndmonnum_adj`, `can_be_hatched`, `set_tin_variety`, `assign_candy_wrapper`, `set_corpsenm`, `attach_egg_hatch_timeout`, `weight`, `noveltitle`.

**Files:** `crates/nethacked-sim/src/mkobj.rs`, `src/mkobj/`, `src/object_timers.rs`, the id draw in `src/wield/split.rs`, `crates/nethacked-sim/tests/mksobj_tests.rs`.

**Interfaces produced:**
- `SimulationWorld::mksobj(&mut self, otyp: ItemKindId, init: bool, artif: bool) -> ItemId`: C's free object. It is spawned at `ItemLocation::Limbo` and the caller places it. It is not an `ItemRecord`: a container's contents are separate arena items located by `ItemLocation::InContainer(id)`, and a corpse's timer hangs on `ObjectTimerTarget::Active(id)`, and a free record has no id for either. A pack item (no C id, Open owner question B) is made by `SimulationWorld::mksobj_pack(&mut self, &ItemDef, init, artif) -> ItemId`, which runs its class's handler.
- `SimulationWorld::next_ident(&mut self) -> u32`: G1 is its one owner (X1 adds only the counter).
- `SimulationWorld::weight(&self, ItemId) -> u32`: C's `weight()`. `ItemRecord.weight` stays the object's own weight, and a container's whole weight comes through `EntityArena::calculate_total_weight` (`crates/nethacked-arena/src/lib.rs:315`), which adds its contents. C's `owt` of a container is not written into that field (it would count the contents twice).

- [ ] **Order is C's** (`mksobj`, mkobj.c:1179): the id from `next_ident` (mkobj.c:1187) before any roll; `unknow_object` (mkobj.c:1192); `mksobj_init` when `init`; the tail for corpses, statues, figurines and eggs; a unique type becomes its artifact (mkobj.c:1255); the weight last (mkobj.c:1257).
- [ ] `next_ident` (mkobj.c:509) returns the counter, then adds `rnd(2)` (mkobj.c:521). The bare draw in `wield/split.rs` now calls it. The revival record's draw (`create_revival_record_from_def`, `crates/nethacked-data/src/ruleset.rs:829-838`) is a monster's `m_id`, like the draw at `ruleset.rs:800`: it stays as it is with the monsters' ids (M5). It lives in the data crate, which cannot call a `SimulationWorld` method, and its caller `revival_law.rs:182` is outside this task. C shares one counter between objects and monsters (mkobj.c:521), so until M5 an object's `o_id` differs from C's by the monster draws the engine does not count; G3 compares against the trace from the step mark's `ident` and the report names the offset.
- [ ] `mksobj_init` (mkobj.c:869) is a dispatcher with one handler per class, each from its skeleton: weapons (mkobj.c:876), food (mkobj.c:895) with the second-item roll (mkobj.c:970-972; F25), gems, tools, amulets, potions, scrolls, spellbooks (`noveltitle`, do_name.c:1611, for the novel), armor, wands, rings and rocks. It ends with `mkobj_erosions` (mkobj.c:1172). A container calls `mkbox_cnts` (mkobj.c:1021), which is G2's: leave a stub until then.
- [ ] `mkobj_erosions` (mkobj.c:196) with `may_generate_eroded` (mkobj.c:177): both erosion kinds, proofing and grease. On the first move outside level creation C makes none of its draws (mkobj.c:180).
- [ ] The tail of `mksobj` stores an egg's, tin's, statue's or figurine's species in X1's `corpsenm`, not in `corpse_species` (which would make ten readers treat an egg as a corpse); `set_corpsenm` (mkobj.c:1226-1228) reaches `attach_egg_hatch_timeout` (mkobj.c:1361, timeout.c:981), which draws `rnd(i)` for i from 151 up to 200 until one is over 150 (timeout.c:995-996). Port it as its draws with `// not modelled: the HATCH_EGG timer (M5, with the monster it hatches)`: without them the EGG row of the `mksobj-all` tape is not used up. The figurine's timer needs a carried object and does not fire in `mksobj`.
- [ ] `unknow_object` (mkobj.c:854) and `clear_dknown` (mkobj.c:835), with X0's `dknowns`.
- [ ] **What stays in the data crate.** The monster choice (`rndmonst_adj`) and artifact creation (`make_existing_artifact`) are kept and called. Of the corpse timers, `attach_generated_item` (`object_timers.rs:446`) installs the old generator's `GeneratedItem` tree and stays for it; G1 factors its timer loop into `install_corpse_timers(id, operations)` and calls that for an object `mksobj` made. Only corpse rot and revive timers exist (`ObjectTimerKind`, `object_timers.rs:16-19`). `initialize_supported_fields` and `ItemInitProfile` are not on the new path. Compare each kept piece with its sheet; the report lists kept and replaced.
- [ ] Not modelled: globs (M7).
- [ ] Tests (`mksobj_tests.rs`):
  - replay `mksobj-all-01` to `-03` (recorded at `moves` >= 2, so `mkobj_erosions` draws): for each type the tape is used up exactly, and quantity, enchantment, BUC, erosion, proofing, poison, grease, `known` and `dknown` equal the probe line. The containers (chest, large box, ice box, sack, oilskin sack, bag of holding) wait for G2's `mkbox_cnts`, and G2 replays them. A type that needs a system the engine lacks is listed in the report, never skipped silently;
  - replay `mksobj-all-move1`: no erosion, proofing or grease draw on the first move;
  - `id_is_drawn_before_init`; `a_stack_split_takes_its_id_from_next_ident`;
  - `food_pair_one_time_in_six`.
- [ ] Goldens: may move. Report the causes.

### Task G2: `mkobj`, containers, the rest of the callees (Opus, lane `mkobj`, after G1)

**Ports** (card and sheet each): `mkobj`, `mkbox_cnts`, `rnd_class`, `mkobj_at`, `mksobj_at`, `unbless`, `uncurse`, `bcsign`, `container_weight`, `add_to_container`, `mkgold`, `fixup_oil`, `mkcorpstat`, `mk_named_object`, `tin_variety`, `setgemprobs`, `init_oclass_probs`, `oinit`.

**Files:** `crates/nethacked-sim/src/mkobj/`, `crates/nethacked-sim/tests/mkobj_tests.rs`.

**Interfaces produced:**
- `SimulationWorld::mkobj(&mut self, oclass: Option<ItemClass>, artif: bool) -> ItemId`: spawned at `ItemLocation::Limbo`, as G1's `mksobj`.

- [ ] `mkobj` (mkobj.c:270): the class by `rnd(100)` over `mkobjprobs`, or the Gehennom and Rogue tables (mkobj.c:280); the type by a draw on the class total, walking `oc_prob` (mkobj.c:289) through X1's accessors, over the C rows and then the pack rows (Open owner question B).
- [ ] `setgemprobs` (o_init.c:54), `init_oclass_probs` (o_init.c:240) and `oinit` (o_init.c:369) fill X1's stubs. They are here because `mkobj` is their reader. `oinit` is called on every level arrival, at X1's call sites (new level and return to a cached level).
- [ ] `mkbox_cnts` (mkobj.c:304): the count by box type and `rn2(n + 1)` (mkobj.c:338); `boxiprobs` (mkobj.c:354); gold (mkobj.c:362); the empty sack of the first move (mkobj.c:324); the ice box's corpses; the bag of holding's exclusions. The contents are arena items located by `InContainer`.
- [ ] `unbless`, `uncurse`, `bcsign` with the side effects their sheets list; `blessorcurse`, `bless` and `curse` are G1's.
- [ ] Tests (`mkobj_tests.rs`):
  - replay `mkobj-random-01` to `-03` (recorded at `moves` >= 2), with the gem probabilities of the trace's level: the class and type of every object;
  - replay `mkbox-contents` (at `moves` >= 2: the sacks are not empty): counts and contents, recursively; and the containers of `mksobj-all-01` to `-03` that G1 left;
  - `gem_probabilities_follow_depth`; `gem_probabilities_follow_the_level_on_a_return`: go down, come back up, and the probabilities are the upper level's (C do.c:1713);
  - `weight_of_a_stack_and_a_full_box` (G1's `weight` with G2's contents).
- [ ] Goldens: may move. Report the causes.

### Task G3: The kit and room loot (Opus, lane `mkobj`, after G2)

**Ports** (card and sheet each): `ini_inv`, `ini_inv_mkobj_filter`, `ini_inv_obj_substitution`, `ini_inv_adjust_obj`, `trquan`.

**Closes** findings F25 (the kit's food quantity, a `mksobj_init` draw) and F26 (the kit is made before the level's objects, so its ids come first, as in C's `newgame`). The M3 parity rows "Starting inventory" moved both here.

**Files:** `crates/nethacked-sim/src/u_init.rs` (split it if it passes the cap; it is 481 lines now), `crates/nethacked-sim/src/actions/stairs.rs`, `crates/nethacked-sim/src/object_timers.rs`, `crates/nethacked-sim/tests/kit_tests.rs` (extend the existing file: 184 lines, 5 tests of M3's kit).

- [ ] `ini_inv` (u_init.c:1301) makes a named kit item with `mksobj` and a class-only one with `mkobj`, under C's retry filter (`ini_inv_mkobj_filter`, u_init.c:1118). The `Wizard` kit has such entries (u_init.c:167). The kit's private wrapper is X1's `kit_mksobj`: delete it and point `ini_inv_with` and the pancake case at the new `mksobj`.
- [ ] `ini_inv_adjust_obj` (u_init.c:1208) sets what C sets: `known` for types that use it; `dknown`, `bknown` and `rknown`; for containers `cknown` and `lknown`, and no trap; not cursed; the quantity; a ring's enchantment; the weight.
- [ ] **Kit ids and F26.** C makes the kit after the level (`newgame`, allmain.c:807 and allmain.c:816), which contradicts F26 as written. Compare each kit object's `o_id` with the trace, starting the counter from the step mark's `ident`. Report whether F26 is closed or a real difference remains (the monsters' draws, G1, are one known source).
- [ ] Room loot: the product path is `roll_room_object_with_artifacts` (`actions/stairs.rs:38`, called at `stairs.rs:843`); `roll_room_object` is `#[cfg(test)]` (`stairs.rs:21`). The product path and its callers call `mkobj`. The data crate's `mkobj_kind` and `initialize_supported_fields` lose their sim callers (Z1 deletes them).
- [ ] **Other creation sites in `actions/stairs.rs`** (boulders, prizes, the Bell, the Amulet; `git grep -n create_item_record crates/nethacked-sim/src/actions/stairs.rs`) go through `mksobj` with `init` true, as C's level code makes them, so they have C's knowledge bits, take the id draw and have their random state: `create_object` (sp_lev.c:2212, `mksobj_at(o->id, x, y, TRUE, !named)`: an artifact is allowed when the script gives no name) for what a level script places, and `mongets` (makemon.c:2187, `mksobj(otyp, TRUE, FALSE)`) for the Bell, the Candelabrum and the Amulet, which C gives to a monster. X3 does the other files.
- [ ] Leave X1's stub calls in `u_init.rs` as they are.
- [ ] Tests (`kit_tests.rs`):
  - replay the kit steps of every `startup-valkyrie` and `startup-wizard` trace: the kit, the money, then `init_attr`, `vary_init_attr` and `u_init_carry_attr_boost` (u_init.c:1390-1392; the engine runs them in `u_init`, `experience.rs:46`) in C's order; the tape is used up exactly (a draw order that differs from C's is reported as a finding), and each pack object's fields equal the probe lines;
  - `valkyrie_with_two_food_rations`, on the run that has them (F25);
  - `room_loot_goes_through_mkobj`.
- [ ] Goldens: may move. Report the causes.

### Task F1: Gate 1 fixtures and cross-lane tests (Sonnet, main checkout, at gate 1)

F1 runs after gate 1's merges. It ports nothing.

**Files:** test files of any crate, `crates/nethacked-i18n/src/weapons/objnam.rs`, `crates/nethacked-sim/tests/m4_gate1.rs`.

- [ ] Point the old `otense`, `yname2` and `yobjnam2` in `i18n/src/weapons/objnam.rs` at E1's and E3's functions.
- [ ] Turn on every test ignored with the reason `grammar`. Each must pass.
- [ ] Join the seams that two lanes left open:
  - the name view's `lit` reads X1c's `obj.lamplit`, and the `names-pack` test no longer sets it by hand;
  - one copy of `not_fully_identified` stays (I2's), and N1's private copy goes;
  - I1's `init_objects` calls G2's `setgemprobs(None)` in the gem class's turn (o_init.c:188) and `init_oclass_probs` near its end (o_init.c:227);
  - I2's `discover_kit_object` runs for each kit object that G3 makes;
  - the zap of a wand of nothing reads X1b's `wand_oc_dir`, and one of the two `wand_is_nodir` stays.
- [ ] Fix the tests that fail only because a name changed. A test of a mechanic gets `discover_all()`. A test of naming, identification or generation, and a trace replay, is never given it: report it as failing.
- [ ] Cross-lane tests (`m4_gate1.rs`):
  - `xname_observe_of_an_unseen_object_marks_it_seen`, and the `&self` `xname` stores nothing;
  - the steps of `startup-valkyrie-01` replay in one world, in order;
  - `names-pack` and `names-events` replay with nothing ignored (pick up, drop, wield and wear lines: they need N2's `doname` and `prinv`, so they cannot pass before gate 1; K1 replays `names-events` again for stacks);
  - the two test comments that name M4, `throw_tests.rs:439` and `worn_tests.rs:167`, are brought up to date.
- [ ] Expected size: about 30 test files (today 94 lines in 26 sim test files and 8 lines in 4 agent test files name a magic item kind). If more than twice that need a change, stop and report: the staging rule is reviewed before the gate goes on.
- **Report:** every test changed and by which rule; every test still failing. Each failing test becomes a repair task.

## Later waves

Scope, size and dependencies only. The orchestrator creates the worktrees `stacks`, `wish` and `invent` at gate 1. P2 writes wave 2's full tasks while wave 1 runs, against X1's merged code, and folds in wave 1's handoffs and gate 1's review at the gate. P3 does the same for wave 3. The orchestrator writes both (*Models*), and `scripts/check-plan-refs.py` must pass on what they write.

**X2: seams for wave 2** (Sonnet, lane `sim`, right after gate 1). It adds the pending-question state and its reply action (Owner answer 1), moves `handle_wish` and `handle_rub` (the djinni) out of `actions/items.rs` into the wish lane's own file `actions/wish.rs`, so that Q2 never opens a file D3 edits (Open owner question C), and creates the empty modules of wave 2. No golden moves.

**X3: creation sites** (Sonnet, lane `sim`, after X2's commit): its task is in *Wave 2 tasks*.

**Wave 2 (Opus).** Shared files to keep apart: `throw/flight.rs` (K1 only), `actions/inventory.rs` and `actions/burden.rs` (Stacks only), `wield/names.rs` (K1 only, for `prinv`), `actions/items.rs` (Lists only), `actions/wish.rs` (Wish only; X2 moved the wish and the djinni there).

The full tasks are in *Wave 2 tasks* below: X2, X3, F2, A4, K1 to K3, Q1, Q2, D1 to D3, V1, V2 (72 C functions, 5,507 lines).

**Wave 3's** full tasks are in *Wave 3 tasks* below (P3); the table here is their first outline.

**Wave 3.**

| Task | Model | Scope | Needs |
|---|---|---|---|
| A1 | Opus | What C decides in `I`, `C` and `#name`: `dotypeinv`, `this_type_only`, `docallcmd`, `name_ok`, `call_ok`, `name_from_player` (390 C lines); the class question of the `` ` `` list. C's `C` menu (`docallcmd`, do_name.c:499-548) has six rows: `m` a monster (M5), `i` and `o` an object in the pack or its type (only with a non-empty pack), `f` a floor object's type, `d` a type on the discoveries list, `a` a level annotation (it runs `donamelevel`, dungeon.c:2571; M8, with `#overview`). The engine's menu omits `m` and `a` with `// not modelled` notes | D1, D2, V1 |
| A2 | Opus | What C decides in pickup, drop by count, `#adjust`, the wish prompt and the identify menu: `query_objlist`, `query_category` and their class helpers, `adjust_ok` (645 C lines); `bknown` in the existing filters | K3, V2, Q2, D3 |
| A3 | Sonnet | Wiring: `inventory()` and the GraphQL fields built from the engine's lines; the end-of-game disclosure calls I2's pack identification; menu headings; fixtures; the old naming copy in `crates/nethacked-agent/src/naming.rs` becomes calls. These rows still print the true name (GR1): `item_line` in `command.rs`, the disclosure in `ending.rs`, the item rows in `graphql.rs` and in `crates/nethacked-wasm/src/lib.rs` (`name`, `display_name`). The discoveries rows reach every client with their number (not the `ObjIdx`), and wasm's `step` takes a position for `call_floor` | A2 |
| T1 · W1 | Sonnet | Draw the lists, menus and prompts; page a long menu; the terminal's help rows for `\` and the backtick (A0 rebound the keys: Owner answer 3, and Open owner question D for the turn counter's key). Live checks stage each identification state with `stage` (an unknown look, a known BUC, known charges, a stack), never a scratch save | A3 |
| Y1 | Sonnet | Ukrainian words for the 255 looks and the kit names of F30 (Owner answer 2) | gate 2 |
| Z1 | Sonnet | Delete what nothing calls: the data crate's generator and `ItemInitProfile`, the pack key `initialization` (from `ItemDef`, the wire format, the schema and the docs; the pack parser rejects unknown keys, and there is no backward compatibility: owner answer 5), the old `parse_wish`, the unused knowledge lattice of `nethacked-core` (`identification`) | A3 |

**Exit rows by task** (`docs/parity/objects-dungeon.md`; the spec's *Exit* has the 13 rows and their moved-on notes):

| Row | Tasks |
|---|---|
| Randomized appearances | I1, N1 |
| Per-object knowledge flags | X1, I2, I3, G1 |
| Object naming: doname | N1, N2, N3, E3 |
| Pluralization, articles, quantities | E1, E2 |
| Random object generation on levels; BUC at creation; Initial enchantment/charges; Container contents at creation | G1, G2, G3 |
| Object stacking/merging | K1, K2 |
| Wishing parser; Wish restrictions | Q1, Q2 |
| Discoveries list | D1, A1 |
| #name / #call | D2, A1 |

## Wave 2 tasks

P2 writes these from the C source and the code of wave 1's lanes (2026-12-12). At gate 1 the orchestrator checks each signature against the merged tree and adds wave 1's handoffs and the gate review's findings.

From gate 1's review (GR1), for every task below:

- No text shows the true name (`item.name`) of an object whose type the hero does not know. A line takes its name from the form its C call uses (`doname`, `yname`, `simpleonames`, ...), in the observing variant where C's call observes. The tests `no_true_names_tests.rs` (engine) and `look_unknown_names.rs` (agent) walk every unknown type; a task that adds an action on an object adds it to the first one.
- An effect learns its type only inside C's own branch. Read the condition around `makeknown`, `learnscroll` and `exercise`, not only the call.
- `init` and `artif` of each `mksobj` call come from that C call, site by site.
- A replay compares C's lines as they are. A filter, a skipped `ask` or an ignored draw stands in one visible list in the test, with the card that removes it.

### Task X2: Seams for wave 2 (Sonnet, lane `sim`, right after gate 1)

X2 adds state, one action and one ordering rule. It ports no C logic and moves no golden.

**Files:** `crates/nethacked-arena/src/obj_state.rs`; `crates/nethacked-core/src/ast.rs`; in `crates/nethacked-sim/src/`: `world.rs`, `lib.rs`, `actions/mod.rs`, `actions/items.rs` and the new `actions/wish.rs`, `question.rs`, `invent.rs`, `invent/{merge,letters,hold,show,adjust}.rs`, `pickup.rs`, `wish.rs`, `wish/{parse,names,make}.rs`, `discoveries.rs`, `naming.rs`, `altar.rs`; `wear/on.rs` (F59 only); every reader of the hero's carried list in the sim, agent, wasm and python crates; `crates/nethacked-sim/tests/m4_seams_wave2.rs`.

**Interfaces produced:**
- `SimulationWorld::invent(&self) -> Vec<ItemId>`: the hero's objects in C's order, a stable sort by the letter's code with bit 040 flipped (`reorder_invent`, invent.c:739). An object with no letter (`'\0'`) keeps its arena order.
- `SimulationWorld::inv_letter(&self, id: ItemId) -> char`: `obj.invlet`, or today's letter of the position while the object has none.
- `ObjState.how_lost: HowLost` (`None`, `Thrown`, `Dropped`, `Stolen`, `Exploding`: C's `LOST_NONE` to `LOST_EXPLODING`, obj.h:481).
- `ObjState.pickup_prev: bool` (obj.h:145).
- `ObjState.wishedfor: bool` (obj.h:170).
- `SimulationWorld.lastinvnr: u8` (starts at 51, as u_init.c:1375 leaves it) and `pickup_encumbrance: u8`.
- `SimulationWorld.pending: Option<PendingQuestion>`, serialized, with `PendingQuestion::{Lift, Identify, Wish, Call}`; each variant holds what its C loop still needs. `SimulationWorld::pending_question(&self) -> Option<QuestionView>`: the text, the kind (yes/no/quit, text line, menu of objects) and, for a menu, the rows.
- `SimulationWorld.discosort: char`, `'o'` at the start (for D1).
- Stubs at the seams between lanes, each empty: `doaltarobj(id, events)` in `altar.rs` (K1 calls it when an object lands on an altar, D3 fills it); `trycall(id)` in `naming.rs` (K2 calls it, D2 fills it).
- `ActionAst::Answer(Reply)`, `Reply::{Yes, No, Quit, Text(String), Picks(Vec<(usize, u32)>)}`.

- [ ] List the readers first: `git grep -n 'items_carried_by(' crates`. Every reader of the hero's list in product code moves to `invent()`; a monster's list stays. An action's item index is an index into `invent()`. Tests keep their calls: with no letters both lists are equal.
- [ ] The letter readers use `inv_letter`: `wield/names.rs:33`, and in the agent `command.rs:198`, `naming.rs:177` and `getobj.rs:244`, `:256`.
- [ ] While `pending` is set, an action other than `Answer` is refused with no time, and the monsters do not move. `Answer` with nothing pending does the same. The arms of the four variants return the not-yet line until K2, D3, Q2 and D2 fill them.
- [ ] Move `handle_wish` (`actions/items.rs:874`) and the djinni part of `handle_rub` (`:157`) into `actions/wish.rs` without a change.
- [ ] F59: the weld check of `select_off` (do_wear.c:2302) reads the weapon's `obj.bknown` and calls `set_bknown`.
- [ ] Extraction, as X0 did it: the alternate monster names of `name_to_monplus` (mondata.c:893, its `names[]`, with the gender hint), for Q1.
- [ ] Add an atom to `scripts/plan/c_rust_map.toml` for each new field.
- [ ] Tests (`m4_seams_wave2.rs`): `invent_without_letters_is_the_arena_order`; `invent_sorts_lowercase_before_uppercase_and_gold_first`; `a_pending_question_stops_other_actions_and_time`; `an_answer_with_no_question_takes_no_time`; `pending_question_round_trips_through_save`; `taking_off_gloves_under_a_welded_weapon_learns_the_curse`.

### Task X3: Creation sites (Sonnet, lane `sim`, after X2's commit)

A staged record has every knowledge bit set (`ObjState::default`), so a corpse that a kill leaves is "an uncursed newt corpse" to the hero. The product sites that still make an object in play without `mksobj` go through it. X3 ports no C: G1's functions do the work.

**Files:** in `crates/nethacked-sim/src/`: `combat.rs`, `actions/wand/effects.rs`, `actions/wand/ports.rs`, `actions/wand_legacy.rs`, `actions/religion.rs`, `bones.rs`; the new `crates/nethacked-sim/tests/creation_sites_tests.rs`.

**Interfaces consumed:** `mksobj(otyp, init, artif)`, `mkcorpstat(objtype, mtmp, ptr, at, flags)`, `unknow_object(id)`, `next_ident()`.

- [ ] A kill's corpse (`combat.rs`, `create_initialized_corpse_for_actor`): `mkcorpstat(CORPSE, ..)` with `init` set and the gender flag, as mon.c:896 does; the monster goes in only when the old code keeps its traits (`KEEPTRAITS`, mon.c:898). A species with `G_NOCORPSE` (mon.c:893; the pack flag is nocorpse) makes nothing and draws nothing. A blind hero who does not sense the monster does not see the corpse (mon.c:931): `dknown` is false. The special corpses of `make_corpse` (dragon scales, horns, golems) and `stackobj` (mon.c:934) stay with M5 and K1.
- [ ] The same corpse from a wand (`actions/wand/effects.rs`, `try_create_initialized_corpse_for_actor`): the hero's world takes the same path. The disabled owner runtime shares the port and only has to compile.
- [ ] The quest artifact of a dead nemesis (`combat.rs`, `actions/wand/effects.rs`): C's nemesis carries it from its level (M7), so it takes no draw here; call `unknow_object` on it.
- [ ] The gift of a sacrifice (`actions/religion.rs`): the base type by `mksobj(otyp, true, false)` (artifact.c:267), then the artifact's name and id; `spe` not below 0, not cursed, erodeproof; a hero who sees learns the object and its type (pray.c:1827). The choice of the artifact, the place and the prayer timeout stay as they are (M7).
- [ ] A bones level's objects, in the sim's bones module: `known` (bones.c:104), `dknown` and `bknown` (bones.c:105) and the rest go off, and each takes a new id from `next_ident` (restore.c:255).
- [ ] Left alone: tests, `stage`, the disabled `owner_persistence`, the wish and the djinni (Q2), the first level's goods in `world.rs` (M6). `git grep -n 'create_item_record\|ItemRecord {' crates/nethacked-sim/src` shows no other product site; name any new one in the report.
- [ ] Tests: `a_kills_corpse_is_not_fully_known`; `a_kills_corpse_takes_the_id_draw`; `a_blind_kill_leaves_an_unseen_corpse`; `a_gift_is_known_to_a_hero_who_sees`; `bones_objects_are_unknown_and_renumbered`.
- [ ] Goldens move: the id draw of each corpse. Show it as I1 did: the first changed draw of each family is `next_ident` in `mksobj`.

### Task F2: Callers that observe (Sonnet, lane `names`, right after gate 1, beside X2)

C's `xname` and `doname` mark the object as seen. Wave 1 built the observing forms; the callers still use the `&self` forms. F2 moves them. It ports no C logic. K1 edits some of the same files, so K1 starts after F2 and X2 are both merged.

**Files:** the files of the wave 2 caller list in `~/.cache/nethacked-m4/reports/N1N2.md` (in `crates/nethacked-sim/src/`: `wield.rs`, `wield/`, `throw/`, `wear/`, `uhitm/weapon_hit.rs`), `actions/inventory.rs` (one line), `eat.rs`, `crates/nethacked-agent/src/naming.rs`, and the tests beside them.

- [ ] Each caller on the list whose C function calls `xname`, `doname` or a form built on them goes through `xname_observe` or `doname_observe`, or calls N1's observe_for_name first (the report names it). Find the C call with `c_logic.py --card` before each change.
- [ ] `minimal_xname` (objnam.c:1060), which `simpleonames` ends in, never observes: those callers stay. `killer_xname` (objnam.c:1942) puts the object back, but its inner `xname` leaves the type encountered: its callers use N3's `killer_xname_observe`, which does that.
- [ ] Six places still make up a name. Give each the form that C calls:
  - `throw/flight.rs`, the missed catch: `killer_xname_observe` with `KILLED_BY` (dothrow.c:1747), not `Killer::an` of the catalog name.
  - `wear/delay.rs`, the interrupted donning: `thesimpleoname` (do_wear.c:1713), not `the_xname`.
  - `wear/limbs.rs` `wielding_corpse`: the corpse by `corpse_xname` with `CXN_ARTICLE` (do_wear.c:625), not `Messages::corpse_an`; what came off by `simpleonames` without "set of " (do_wear.c:632); the death text by `killer_xname_observe` (do_wear.c:636).
  - `eat.rs` `food_name`: C's `food_xname` (eat.c:216): a corpse by `corpse_xname` with `CXN_SINGULAR`, any other food by `singular(xname)`. Delete `food_name`, and `Messages::corpse_an` when nothing calls it.
  - agent `naming.rs` `obj_name`: `simpleonames` (objnam.c:2428).
- [ ] The agent's menus hold `&SimulationWorld`: leave them to A3.
- [ ] The three commands that still ask the pure `welded` (`actions/inventory.rs`, `throw/volley.rs`, `wield/tool.rs`) use I3's `welded_learn`, because C's `welded` sets `bknown` (wield.c:1054). The agent's filters keep the pure form.
- [ ] `ring_levitation_replays_the_trace` drops its own `observe_object` line and still passes.
- [ ] Tests (`crates/nethacked-sim/tests/observe_tests.rs`): `wielding_an_unseen_object_marks_it_seen`; `a_blind_hero_marks_nothing`; `a_killer_name_leaves_the_object_and_marks_its_type_encountered`; `a_missed_aklys_kills_by_its_own_article`; `food_is_named_by_food_xname`; `a_failed_unwield_learns_the_curse`.
- [ ] A golden that moves needs its cause: a line whose name changed, never a draw.

### Task A4: Pending-question wiring (Sonnet, lane `agent`, after X2's commit)

Wiring only, beside wave 2. Every frontend shows `pending_question()` and sends `ActionAst::Answer`. It writes no question text: the engine gives it.

**Files:** `crates/nethacked-agent/src/` (session, commands, MCP, JSON-RPC, GraphQL), `crates/nethacked-tui/src/`, `crates/nethacked-wasm/src/`, the web page's prompt code, and the tests beside them.

- [ ] After each action the session reads `pending_question()`. The terminal and the browser open their existing yes/no prompt, text prompt or object menu; the API transports return the question and take an `answer` action.
- [ ] Escape sends `Quit`.
- [ ] Tests, with a question staged through the `stage` action: one for each kind in the terminal, the browser and MCP; `a_saved_game_reopens_its_question`.

### Task K1: Merging and letters (Opus, lane `stacks`, after X2 and F2)

**Ports** (card and sheet each): `mergable`, `merged`, `stackobj`, `assigninvlet`, `reorder_invent`, `merge_choice`, `addinv_core0`, `addinv_core1`, `addinv_core2`, `addinv`, `addinv_nomerge`, `hold_another_object`, `splitobj`, `unsplitobj`, `freeinv`, `useup`, `prinv`, `xprname`, `dodrop`, `drop`.

**Files:** `crates/nethacked-sim/src/invent.rs`, `invent/{merge,letters,hold}.rs`, `wield/split.rs`, `wield/names.rs`, `throw/flight.rs`, `actions/inventory.rs` (the drop handlers), `u_init.rs` (`kit_addinv` only), `eat.rs` (`useup` only); `crates/nethacked-sim/tests/stacks_tests.rs`.

**Interfaces produced:**
- `mergable(&self, otmp: ItemId, obj: ItemId) -> bool`; `merged(&mut self, otmp: ItemId, obj: ItemId, events) -> bool`: on true `obj` is gone and `otmp` holds both.
- `addinv(&mut self, obj: ItemId, events) -> ItemId` and `addinv_nomerge`: the object it ended up in.
- `merge_choice(&self, obj: ItemId) -> Option<ItemId>` over the hero's pack.
- `hold_another_object(&mut self, obj: ItemId, drop_line: Option<String>, hold_msg: Option<&str>, events) -> Option<ItemId>`: `None` when it was dropped.
- `stackobj(&mut self, obj: ItemId, events)`.
- `prinv(&self, prefix: Option<&str>, id: ItemId, phrase: Option<WornPhrase>, quan: u32) -> String`: 0 is the whole stack.

- [ ] `mergable` (invent.c:4379) test by test, in C's order. The engine has no options and no mail: say so at those tests. Unpaid compares `get_unpaid_cost`. A hatching egg and a reviver's corpse never merge.
- [ ] `merged` (invent.c:814): the age is the weighted mean, the weight comes from G1's `weight`, a name moves to the unnamed stack, and each of `known`, `rknown` and `bknown` becomes set when the two differ. "You learn more about your items by comparing them." follows C's three conditions (invent.c:941): something was discovered, the stack is in the pack, and neither part was thrown. The worn slots merge as C's `wmask` (weapon, then alternate weapon, then quiver).
- [ ] `assigninvlet` (invent.c:703): an object keeps its old letter while nobody else has it; else the next free letter after `lastinvnr`; gold is `$`; a 53rd object is `#`.
- [ ] `addinv_core0` (invent.c:1056): the quiver is tried first, then the pack in order. A thrown weapon refills an empty quiver, except an aklys. `addinv_core2`: an Archeologist deciphers a scroll's label; the engine has no Archeologist (Open owner question A), so mark it `// not modelled`. I2's `learn_unseen_invent` (`identify.rs`) has a marked seam for it: fill it.
- [ ] `kit_addinv` becomes a call of `addinv`. Its own merge rule goes away.
- [ ] `splitobj` takes its id from G1's `next_ident` and its weights from `weight`; `unsplitobj` ends in `merged`.
- [ ] `drop` (do.c:714): the line is "You drop <doname>." with no line on an altar; `how_lost` becomes `Dropped`; the object lands through `stackobj` (do.c:837), and on an altar through X2's `doaltarobj` stub. `DropCount` splits first, then drops the part. The sink keeps its present behaviour.
- [ ] A missile that lands calls `stackobj` (dothrow.c:1838), with `how_lost` `Thrown`.
- [ ] Tests (`stacks_tests.rs`):
  - replay `stack-merge` up to its `#adjust`: every line, the letters and the counts (V2 replays the rest);
  - `merging_keeps_the_total`: a generated sequence of pickups, splits, throws and drops never changes the total;
  - `comparing_two_stacks_teaches`, and `a_thrown_dagger_merges_without_the_line`;
  - `a_letter_returns_to_its_object` and `the_53rd_object_is_a_hash`;
  - `quiver_takes_the_merge_before_the_wielded_stack`;
  - `different_buc_age_or_name_does_not_merge`, one case for each `return FALSE` of `mergable` the engine can reach.
- [ ] Goldens move: letters, drop lines and the kit's order. Report each cause.

### Task K2: Pickup by count (Opus, lane `stacks`, after K1)

**Ports** (card and sheet each): `carry_count`, `lift_object`, `pickup_object`, `pick_obj`, `pickup_prinv`, `delta_cwt`.

**Files:** `crates/nethacked-sim/src/pickup.rs`, `actions/burden.rs`, `actions/inventory.rs` (the pickup handlers), `crates/nethacked-i18n/src/equipment.rs` (the lift lines), `crates/nethacked-sim/tests/pickup_tests.rs`.

**Interfaces produced:** `pickup_object(&mut self, obj: ItemId, count: u32, events) -> Pickup`, with `Pickup::{Stop, Nothing, Taken, Asked}` for C's -1, 0 and 1 and for a question now pending.

- [ ] `carry_count` (pickup.c:1570): how many of the stack can be lifted, with "You can only lift some of the 300 daggers lying here." and the two refusals. Gold's rounding with the purse is C's `GOLD_WT`.
- [ ] `lift_object` (pickup.c:1705): the loadstone's exception, the full pack ("Your knapsack cannot accommodate any more items.", with " (except gold)" when gold lies here), and the burden question. The question is asked after `carry_count`'s line, so the engine asks it through `PendingQuestion::Lift`. `pickup_question` and its call in the agent's `arms.rs:164` go away.
- [ ] `pickup_object` (pickup.c:1803): the hero sees the object first (`observe_object`); the scroll of scare monster's states, with X2's `trycall` stub; then split, `pick_obj` and `pickup_prinv`.
- [ ] `pickup_prinv` (pickup.c:1948): the encumbrance prefix appears once per change of load, and the line ends in K1's `prinv` with the count. This closes F52.
- [ ] Answering no to the question leaves the stack whole on the floor and takes C's time.
- [ ] Tests (`pickup_tests.rs`): replay `pickup-partial` (each line in order, 281 of 300 lifted, 282 in total); `a_refused_lift_leaves_the_stack_whole`; `a_full_pack_takes_only_what_merges`; `scare_monster_turns_to_dust_the_second_time`; `the_prefix_shows_once_per_load_change`.
- [ ] Goldens move: the pickup lines. Report each cause.

### Task K3: Pickup of several objects (Opus, lane `stacks`, after K2)

**Ports** (card and sheet): `pickup`.

**Files:** `crates/nethacked-sim/src/pickup.rs`, `crates/nethacked-sim/tests/pickup_tests.rs`.

- [ ] `PickUpSome` runs the loop at C's label `menu_pickup` in `pickup` (pickup.c:672). Each pick goes through K2's port, in the order given; a count of 0 is the whole stack; a stop ends the loop. The picks are resolved to objects before the first one moves, because each pickup changes the floor's indices.
- [ ] A question in the middle keeps the rest of the picks in `PendingQuestion::Lift`; the answer goes on with them, and quit ends the loop.
- [ ] `PickUp` with no list keeps `next_pickup`'s choice until A2 gives the frontends C's menu. The class questions of the old style interface and autopickup are `// not modelled`.
- [ ] The whole list is one turn, as in C.
- [ ] "Pick up what?" leaves the list `NOT_ASKED_YET` in `crates/nethacked-agent/tests/names_events_asks.rs` when a frontend asks it (A2); until then the entry names A2, not K3.
- [ ] Tests: `picks_survive_the_index_shift`; `quit_in_the_middle_keeps_the_rest_on_the_floor`; `a_list_takes_one_turn`; `an_index_out_of_range_takes_no_time`.

### Task Q1: The wish parser (Opus, lane `wish`, after X2)

**Ports** (card and sheet each): `readobjnam_init`, `readobjnam_preparse`, `readobjnam_parse_charges`, `readobjnam_postparse1`, `readobjnam_postparse2`, `readobjnam_postparse3`, `wishymatch`, `rnd_otyp_by_wpnskill`, `rnd_otyp_by_namedesc`, `shiny_obj`, `name_to_mon`, `name_to_monplus`, `fuzzymatch`, `tin_variety_txt`.

**Files:** `crates/nethacked-sim/src/wish.rs`, `wish/{parse,names}.rs`, `crates/nethacked-sim/tests/wish_parse_tests.rs`.

**Interfaces produced:**
- `WishData`: C's `struct _readobjnam_data`, field by field, with the text as an owned `String` and C's pointers into it as byte offsets.
- `parse_wish_text(&mut self, text: &str, wizard: bool) -> Parsed`, with `Parsed::{Nothing, Type(WishData), Any(WishData), Gold(WishData), NoMatch}`. It runs C's phases and its `goto`s up to the label `typfnd`, and draws what they draw.
- `rnd_otyp_by_namedesc(&mut self, name: &str, class: Option<ItemClass>, xtra_prob: i32) -> Option<ObjIdx>`.

`wizard` is `false` in the product and `true` only in the replay of `wish-forms`: the kit plays C in wizard mode, where C skips some draws. Wishes for traps and terrain (`wizterrainwish`) are `// not modelled`.

- [ ] The prefix loop (objnam.c:3966) in C's order. "small" and "large" are glob sizes only before a glob. "wet" draws `rn2(3)` and "moist" draws `rnd(2)`. "trapped" counts only with `wizard`.
- [ ] Charges and caps (`readobjnam_parse_charges`): "(1:3)", "(lit)", a missing bracket; the cap `SPE_LIM`; a recharge count over 7 is 7.
- [ ] `readobjnam_postparse1`: " named ", " called ", " labeled "; the two Amulets; "pair of" and "set of"; globs; tins with a variety; a monster's name before or after the object; the singular (E2's `makesingular`, which keeps a word it does not know and the plural words "boots", "gloves", "lenses"), where a changed word turns a count of 1 into 2; C's `spellings`; dragon scales; holy water; gold with its cap of 5000; a class symbol; the class words of `wrp`.
- [ ] `readobjnam_postparse2` and `readobjnam_postparse3`: X0's `o_ranges`, gems and glass, the four lookups in C's order, Japanese names, the "mail" retry, fruit. The engine has one fruit and no bones; an artifact by name alone is `// not modelled` (M7).
- [ ] `rnd_otyp_by_namedesc` (objnam.c:3455) reads the real name, this game's look and the player's type name through X1's accessors, and walks `oc_prob + xtra_prob`. The 23 unnamed scroll and wand looks match nothing.
- [ ] `name_to_monplus` (mondata.c:893) takes the longest match over the three names of each species (X1b's table) after X2's table of alternate names, and returns the rest of the text.
- [ ] Tests (`wish_parse_tests.rs`):
  - every `cmd line` of `wish-forms` parses to the type, count, charges, curse state and erosion its `probe` shows, with the trace's draws. `merged=N` in a `probe wish` line means that a stack grew and the fields are the whole stack's; `probe wish none` means that nothing came;
  - `a_class_word_before_or_after`, `an_inverted_of_name`, `detect_and_detection`, `helmet_and_helm`, one case for each branch of `wishymatch`;
  - `longest_monster_name_wins`: "ettin zombie corpse" is not an ettin's;
  - `a_look_and_a_called_name_match`;
  - `nothing_is_not_an_object`;
  - `any_text_is_safe`: generated text of up to 300 characters, with letters outside ASCII, never panics.
- [ ] No golden moves: nothing calls the parser until Q2.

### Task Q2: The wish (Opus, lane `wish`, after Q1; merge K1's commit first)

**Ports** (card and sheet each): `readobjnam`, `makewish`, `djinni_from_bottle`.

**Files:** `crates/nethacked-sim/src/actions/wish.rs`, `crates/nethacked-sim/src/wish/make.rs`, `crates/nethacked-i18n/src/` (the wish lines), `crates/nethacked-sim/tests/wish_tests.rs`.

**Interfaces produced:** `makewish(&mut self, events)` asks through `PendingQuestion::Wish`; `readobjnam(&mut self, text: Option<&str>, wizard: bool) -> Wished`, with `Wished::{Nothing, Refused, NoMatch, Object(ItemId)}`.

- [ ] `readobjnam` from the label `typfnd` on (objnam.c:4910), in C's order, because each test may draw:
  - the unique items' replacements (the Amulet's imitation, a candle, a bell, blank paper, an oil lamp) and `oc_nowish`;
  - `mksobj` or `mkobj`, then the count: at most 5 by `rnd(6)`, 7 candles, 20 missiles;
  - the enchantment: above `rnd(5)` it becomes 0; above 2 it turns negative with bad Luck;
  - the species of a corpse, tin, egg, figurine or statue, and dragon scale mail from a dragon;
  - the curse state with Luck, both erosions, the proofing, the poison, the box's lock, grease, dilution;
  - the wand of wishing gets no charges, or -1 nine times in ten, and counts as recharged.
- [ ] An artifact by its name, the quest artifact's refusal and "For a moment, you feel something in your hands, but it disappears!" need the artifact state: `// not modelled` (M7). The name still goes onto the object with D2's `oname` at gate 2; until then set `obj.oname`.
- [ ] `makewish` (zap.c:6314): "You may wish for an object.", "For what do you wish?", and on no match "Nothing fitting that description exists in the game." and the question again. After the fifth failure it prints `thats_enough_tries` and gives a random object. "nothing" ends the wish and gives nothing. "help" prints C's `wishcmdassist` text and does not count as a try. Escape is an empty wish, as in C.
- [ ] The object goes through K1's `hold_another_object` with C's "Oops!" line, so it merges or falls. The prayer timeout grows by `rn1(100, 50)`. The conduct counts after the object is made.
- [ ] **One entry** (Open owner question C): the wand, the djinni and the text action all call `makewish`. `ActionAst::Wish(text)` zaps the wand and answers the first question with `text`.
- [ ] `djinni_from_bottle` (potion.c:2815): the five outcomes by curse state with C's lines; the wish is a real wish, and the gift of a scroll goes away. Taming is `// not modelled` (M7), with the peaceful outcome in its place.
- [ ] Tests (`wish_tests.rs`):
  - replay `wish-forms` with `wizard` true: the line and the `probe` fields after each wish;
  - with `wizard` false, from the sheet: one test for each cap, replacement and Luck rule above;
  - `five_failures_give_a_random_object`; `a_failed_wish_asks_again_after_a_reload`;
  - `three_daggers_merge_into_the_pack`; `a_full_pack_drops_the_wish`;
  - `the_djinni_and_the_wand_ask_the_same_question`.
- [ ] Goldens move where a wish is played. Report each cause.

### Task D1: The discoveries lists (Opus, lane `ident`, after X2)

**Ports** (card and sheet each): `dodiscovered`, `doclassdisco`, `choose_disco_sort`, `disco_typename`, `disco_append_typename`, `disco_fmt_uniq`, `disco_output_sorted`, `sortloot_descr`, `oclass_to_name`.

**Files:** `crates/nethacked-sim/src/discoveries.rs`, `crates/nethacked-i18n/src/discoveries.rs`, `crates/nethacked-sim/tests/discoveries_tests.rs`.

**Interfaces produced:**
- `SimulationWorld::dodiscovered(&self) -> Vec<DiscoLine>`, with `DiscoLine::{Title, Heading, Blank, Row}`; a row carries its text, its `ObjIdx` (which stays in the engine) and its number (C's `disco[]` index: the class's base and the order of discovery; GR2-28). Empty when C prints "You haven't discovered anything yet...".
- `discovered_classes(&self) -> Vec<DiscoClass>` (the rows of C's class menu: relics, then the classes in pack order, then venom) and `doclassdisco(&self, class: DiscoClass) -> Vec<DiscoLine>`.
- `disco_orders(locale) -> [(char, String); 4]` and `SimulationWorld::set_discosort(&mut self, order: char)`. X2 adds the field `discosort`, `'o'` at the start.

- [ ] The order inside a class is the order of discovery, from X1's `disco(class)`; only what `interesting_to_discover` (I2) accepts is listed. `* ` marks a type known from the start but not met.
- [ ] The four orders of `choose_disco_sort` (o_init.c:611): by discovery, by subclass (`sortloot_descr`, with C's `loot_classify` keys), alphabetical in each class, alphabetical over all. In the last one the heading "Discovered items" appears only after relics.
- [ ] The relics come first under "Unique items or Relics", and stand in their class too. The Amulet appears only when its name is known.
- [ ] `disco_typename` (o_init.c:661) adds the Samurai's names. The artifact list and the price quotes are `// not modelled` (M7; shops).
- [ ] The lists take no time and draw nothing.
- [ ] Tests (`discoveries_tests.rs`):
  - replay each `\` list of `discover-by-use`, line by line;
  - `each_order_sorts_as_c`, one for each of the four;
  - `a_class_with_nothing_says_so`; `an_empty_list_says_so`;
  - `calling_a_type_puts_it_on_the_list_and_clearing_takes_it_off` (with X1's setters until D2).
- [ ] No golden moves.

### Task D2: Naming and calling (Opus, lane `ident`, after D1)

**Ports** (card and sheet each): `docall`, `docall_xname`, `do_oname`, `oname`, `objtyp_is_callable`, `namefloorobj`, `rename_disco`, `trycall`.

**Files:** `crates/nethacked-sim/src/naming.rs`, `crates/nethacked-i18n/src/` (the naming lines, a new file), `crates/nethacked-sim/tests/naming_tests.rs`.

**Interfaces produced:**
- `docall_prompt(&self, id: ItemId) -> Option<String>`: C's "Call <object>:"; `None` when C would not ask. `docall(&mut self, id: ItemId, name: &str, events)`.
- `do_oname_prompt(&self, id: ItemId) -> Result<String, String>`: the question, or C's refusal line. `oname(&mut self, id: ItemId, name: &str)`.
- `callable_discoveries(&self) -> Vec<DiscoLine>` for `rename_disco`'s menu.
- `trycall(&mut self, id: ItemId)` in place of X2's stub.

- [ ] `docall` (do_name.c:636): the name is trimmed and its inner spaces collapse; an empty name clears the type's name and calls `undiscover_object`; another name calls `discover_object(type, false, true, true)`.
- [ ] `docall_xname` hides what belongs to this object only: the count, holy or unholy water, poison, dilution, the kind of a tin or figurine.
- [ ] `objtyp_is_callable`: a type that has a name already, or a class with a look; never an Amulet of Yendor, real or imitation.
- [ ] `do_oname` (do_name.c:290): "What do you want to name this ...?", the novel's refusal. C's length cap is `PL_PSIZ`. The artifact rules (the slip of the hand, an artifact's refusal, an artifact made by its name) are `// not modelled` (M7). Until then a name on C's artifact list is not applied: the object keeps the name it had, and the report says so.
- [ ] `namefloorobj` (do_name.c:679): X1b's position, the hero's square when there is none; a remembered object elsewhere comes from the level memory; C's four answers in C's order, the hallucinated one first.
- [ ] `rename_disco` (o_init.c:1131): the callable part of D1's list under its class headings, without relics and venom.
- [ ] `trycall`: asks through `PendingQuestion`; X2's variant `Call` carries the type. I3 left three marked places for it: a scroll and a potion in `identify/by_use.rs`, and the amulet of change in `wear/amulet.rs`.
- [ ] The four actions `CallType`, `NameItem`, `CallFloor` and `RenameDiscovery` leave the not-yet line. They take no time. `RenameDiscovery` takes the number that D1's row carries (the type's place in C's `disco[]`, which tells no type); the engine turns it into the `ObjIdx` in one function (`disco_object`); A3 gives clients that number with the row.
- [ ] Tests (`naming_tests.rs`):
  - `a_called_type_shows_its_name_everywhere`: the pack, the floor and the discoveries list;
  - `an_empty_name_clears_it`; `a_known_type_cannot_be_called`; `yendor_cannot_be_called`;
  - `a_named_stack_keeps_its_name_after_a_split`;
  - `a_remembered_object_can_be_called_from_afar`; `an_empty_square_says_so`;
  - `a_name_with_quotes_and_cyrillic_is_kept`; `a_long_name_is_cut_at_c_s_length`, counted in characters.
- [ ] Goldens move only where a test names something.

### Task D3: The scroll of identify, the altar, the unicorn (Opus, lane `ident`, after D2)

**Ports** (card and sheet each): `seffect_identify`, `menu_identify`, `doaltarobj`, `gem_accept`.

**Files:** `crates/nethacked-sim/src/identify.rs`, `actions/items.rs` (the scroll's arm only), `altar.rs`, `throw/thit.rs` (the unicorn's arm only), `crates/nethacked-i18n/src/` (their lines), `crates/nethacked-sim/tests/identify_scroll_tests.rs`.

- [ ] `seffect_identify` (read.c:2055): the scroll is used up first; confused, or cursed and not known, it only identifies itself; then C's draws for the count, `rn2(5)` twice at most, with Luck's extra one; an empty pack has its own line.
- [ ] `menu_identify` (invent.c:2660) through `PendingQuestion::Identify`: "What would you like to identify first?", then "next"; more picks than the limit are cut to the limit; an empty choice asks again up to five times; escape ends it. The menu shows only objects that are not fully identified, by class.
- [ ] I2's `identify_pack` returns `Some(limit)` in the branch where C asks; that branch now asks.
- [ ] `doaltarobj` (do.c:363) in place of X2's stub: the flash with "amber" or "black", or the landing line, and `bknown`; coins lose their curse state; nothing while blind. The gnostic conduct counts.
- [ ] `gem_accept` (dothrow.c:2309): the three cases (identified, guessed, unknown), the Luck change of each, and the unicorn's departure.
- [ ] Tests (`identify_scroll_tests.rs`): replay `identify-scroll` (each line, each menu, each letter); `reload_in_the_middle_keeps_the_count_left`; `confused_reading_identifies_only_the_scroll`; `an_altar_shows_the_curse_state_and_names_follow`; `a_blind_hero_learns_nothing_at_an_altar`; one test for each case of `gem_accept`, with both alignments.
- [ ] Goldens move: the scroll and the altar. Report each cause.

### Task V1: The inventory list (Opus, lane `invent`, after K1's commit)

**Ports** (card and sheet each): `display_pickinv`, `display_inventory`, `let_to_name`, `display_used_invlets`.

**Files:** `crates/nethacked-sim/src/invent/show.rs`, `crates/nethacked-i18n/src/worn_menus.rs` (`class_name` only), `crates/nethacked-sim/tests/invent_show_tests.rs`.

**Interfaces produced:**
- `display_pickinv(&self, lets: Option<&str>, xtra_choice: Option<&str>) -> InvView`, with `InvView::{Empty(String), Line(String), Menu(Vec<InvRow>)}` and `InvRow::{Heading(String), Item { id, letter, text, color }}`.
- `display_used_invlets(&self, avoid: Option<char>) -> Vec<InvRow>`.

- [ ] The order is C's `flags.inv_order` by class, and the letter inside a class. Venom comes last.
- [ ] One candidate gives a line (`xprname` with its period), not a menu; a list of the whole pack with one object is a menu (invent.c:3057 and the count it adds to `n`).
- [ ] The text is N2's `doname`; the letter is the object's own. A gold stack shows `$`.
- [ ] The permanent inventory window, the wizard's identification and the loot order options are `// not modelled`. The in-use list stays M3's.
- [ ] `class_name` already has C's `names[]`; `let_to_name` adds "Unpaid " and "Bagged/Boxed items".
- [ ] Tests (`invent_show_tests.rs`): replay the `i` lists of `names-pack`, `names-events` and `stack-merge`, headings and rows; `one_candidate_is_a_line`; `an_empty_pack_says_not_carrying_anything`; `overflow_objects_show_a_hash`.
- [ ] No golden moves: the frontends read it in A3.

### Task V2: `#adjust` (Opus, lane `invent`, after V1)

**Ports** (card and sheet each): `doorganize`, `doorganize_core`, `adjust_split`.

**Files:** `crates/nethacked-sim/src/invent/adjust.rs`, `crates/nethacked-i18n/src/` (its lines), `crates/nethacked-sim/tests/adjust_tests.rs`.

**Interfaces produced:** `adjust_letters(&self, id: ItemId, split: bool) -> String`, the letters C offers, as `compactify` writes them; `ActionAst::Adjust` with X1b's count leaves the not-yet line.

- [ ] The six results of `doorganize_core` (invent.c:5068): "Moving:", "Swapping:", "Collecting:", "Merging:", "Splitting:" and "Splitting and merging:", each with K1's `prinv`; a split that bumps another object prints a second line, "Moving:".
- [ ] The rules for names: a named stack takes in unnamed ones; an unnamed one does not take in a named one when collecting; a split that merges keeps the destination's name.
- [ ] A full pack undoes the split: "Your pack is too full."
- [ ] Gold moves only to `$`, and only gold goes there.
- [ ] `adjust_split`: the amount is at least 1 and less than the stack, with C's two lines.
- [ ] It takes no time. The split takes an id (`next_ident`), as in C, also when it is undone.
- [ ] Tests (`adjust_tests.rs`): replay the two `#adjust` commands of `stack-merge`; one test for each of the six results; `an_undone_split_keeps_the_total`; `a_letter_set_by_hand_survives_drop_and_pickup`; `letters_survive_a_reload`.
- [ ] No golden moves.

## Wave 3 tasks

P3 writes these from the C source and the merged wave 2 (2026-12-12). A task starts when the code it needs is merged, not at the gate.

For every task below:

- The agent crate holds what C decides in a command: which objects are offered, in which order, with which letters and texts. The engine gives every name (`doname`, `xname`, `simpleonames` of `SimulationWorld`) and every rule.
- Texts are in `nethacked-i18n`, in both languages. The Ukrainian text of a C line is new work of the task that adds the line.
- A table, a limit or a symbol of C is read from `crates/nethacked-data/src/generated/` or from the one constant that has its C name. Search for it before you write one: `grep -rnwi <C name> crates/*/src`. If it exists but is private, widen its visibility; do not copy it. A bare number in a rule needs its C name.
- A command that only asks or shows takes no time and draws nothing.
- No client prints `item.name` of an object whose type the hero does not know. `look_unknown_names.rs` walks every unknown type; a task that adds a list adds it there.

### Task A2: The object menus, pick up, drop, adjust (Opus, lane `agent`, after X4)

**Ports** (card and sheet each where the index has them): `query_category`, `query_objlist` (pickup.c), `allow_category`, `is_worn_by_type`, `n_or_more`, `count_buc`, `count_justpicked`, `count_categories`, `adjust_ok`, `adjust_gold_ok`.

**Files:** `crates/nethacked-agent/src/menus.rs` (new), `crates/nethacked-agent/src/arms/remarm.rs`, `crates/nethacked-agent/src/arms/stacks.rs` (new), `crates/nethacked-agent/src/getobj.rs`, `crates/nethacked-agent/src/filters.rs`, `crates/nethacked-agent/src/command.rs` (the arms of its commands and `MenuItem`), `crates/nethacked-i18n/src/invent.rs`, `crates/nethacked-agent/tests/stack_commands.rs` (new).

**Interfaces produced:**
- `menus::query_category(w, ids, flags, how, title, answers)` and `menus::query_objlist(w, ids, flags, how, title, allow, answers)`: the two menus of `arms/remarm.rs`, made general, with C's flags as one small struct each. `remarm.rs` calls them and keeps only `doddoremarm`.
- `MenuItem` gets `auto: bool` (`#[serde(default)]`): C gave the row no letter, so the window gives one. The agent fills `keys` with `a` to `z`, then `A` to `Z`, from the first row on; a frontend that pages starts again from `a` on each page, as `tty_end_menu` in win/tty/wintty.c does.
- `Answer::MenuCounts(Vec<(usize, u32)>)`: menu picks with the count typed before each letter, 0 for all.

- [ ] `query_category` (pickup.c:1226): no menu when there is one category and at most one kind of curse state; "All types"; the classes with C's letters; the rows `u`, `B`, `C`, `U`, `X` and `P` behind a blank row, in that order. `X` is "Items of unknown Bless/Curse status"; `P` names the object when there is only one.
- [ ] `INV_ORDER` in `arms/remarm.rs` goes: it is a hand-written copy of the generated `DEF_INV_ORDER` (`nethacked_data::object_tables`), which the engine's lists already read. The menus take their class order from there, with venom added where C adds it.
- [ ] `bknown` decides: `B`, `C` and `U` count and let through only objects whose state the hero knows; `bucx` in `remarm.rs` ignores it today. Gold is uncursed (`flags.goldX` is off).
- [ ] `query_objlist` (pickup.c:1025): headings by `let_to_name`; rows in C's order (`sortloot` with its default `l`: by name for the floor, by letter for the pack); `doname_with_price`; a pile's gold gets `$` when it is the first row; a single object is taken without a menu when the caller asks for that; a count above the stack means all of it.
- [ ] `,` (pickup.c:750-776): a pile asks "Pick up what?" and sends `PickUpSome` with indexes into `items_at_floor`; one object goes at once. With a count typed before, "Pick %d of what?" lists only stacks of at least that many and takes one. `PickUp` with the engine's own choice stays for bots. Touching a cockatrice corpse by feel (`FEEL_COCKATRICE`) shows what is here instead of the menu.
- [ ] `d` takes a count (do.c:35, `GETOBJ_ALLOWCNT`) and sends `DropCount`.
- [ ] `#adjust`: the handoff of V2 in `V1V2.md` is the list of steps. Refuse with `nothing_to_adjust`; choose the filter by `check_invent_gold`; ask with the count allowed; ask the second letter up to five times; `?` and `*` show `display_used_invlets`. Send `Adjust` also when the player cancels.
- [ ] `getobj.rs` uses the engine's `compactify`; its own copy goes.
- [ ] Filters that read what the hero knows: `throw_ok` refuses a welded weapon only when `bknown` (dothrow.c:317), `apply_ok` downplays an unknown potion and tells a touchstone or a gem by `dknown` and the known type (apply.c:4151).
- [ ] The lift question of the engine after `,` and after a take-out needs nothing more: A4's `Command::Answer` shows it.
- [ ] Tests (`stack_commands.rs`): `a_pile_is_asked_about_and_one_object_is_not`; `a_count_before_comma_lists_big_enough_stacks`; `picks_with_counts_split_the_stacks`; `the_menu_order_is_c_s` against the pile menus of `stack-merge` and `pickup-partial`; `unknown_curse_states_have_their_own_row`; `a_dropped_count_splits`; `adjust_asks_five_times`; `adjust_lists_the_used_letters`; `a_welded_weapon_is_offered_until_its_curse_is_known`.
- [ ] No golden moves: bots send `PickUp`.

### Task A1: Naming, discoveries and the inventory by type (Opus, lane `agent`, after A2 and D2's commit)

**Ports** (card and sheet each where the index has them): `dotypeinv`, `this_type_only`, `docallcmd`, `name_ok`, `call_ok`, `name_from_player`, and the class question of `doclassdisco`.

**Files:** `crates/nethacked-agent/src/arms/naming.rs` (new), `crates/nethacked-agent/src/arms/typeinv.rs` (new), `crates/nethacked-agent/src/command.rs` (the arms of its commands), `crates/nethacked-i18n/src/` (their lines), `crates/nethacked-agent/tests/naming_commands.rs` (new).

**Interfaces used** (D1 and D2, merged; a prompt is `None` or `Err` when C does not ask, and the action then says C's line):
- `docall_prompt(id)`, `do_oname_prompt(id)`, `namefloorobj_prompt(at)`, `rename_disco_prompt(idx)`: they take `&mut self`, because C stores that the hero looked at the object.
- `callable_discoveries()`, `dodiscovered()`, `discovered_classes()`, `doclassdisco(class)`, `set_discosort(order)`, `Messages::disco_orders` and `Messages::ordering_of_discoveries` (the title of the order menu).

- [ ] `I` (`dotypeinv`, invent.c:3827), with C's default menu style: the category menu over the pack with the prompt "What type of object do you want an inventory of?", one pick; then `query_objlist` with `this_type_only`, titled "Items known to be blessed:" and so on for the `BUCXP` rows. An empty pack: "You aren't carrying anything.". Unpaid and billed rows follow `get_unpaid_cost`. C opens the item's action menu on a pick; `// not modelled: itemactions (M8)`.
- [ ] `C` and `#name` (do_name.c:499): the menu "What do you want to name?" with C's letters and its second keys (`i` or `y`, `o` or `n`, `f` or `,`, `d` or `\`). The rows `m` (monsters, M5) and `a` (a level's annotation, M8) are left out with `// not modelled` notes; `i` and `o` show only with a pack.
  - `i`: `getobj("name", name_ok)`, always asked, then `do_oname_prompt`'s question or refusal, then `NameItem`.
  - `o`: `getobj("call", call_ok)`, then `docall_prompt`'s question, then `CallType`. An object not seen yet: "You would never recognize another one.".
  - `f`: the map position ("object on map (or '.' for one under you)"), then D2's answer or question, then `CallFloor`.
  - `d`: D2's `callable_discoveries` as a menu, then the question, then `RenameDiscovery` with the row's number.
- [ ] `name_from_player` (do_name.c:105): an empty line or escape changes nothing and says nothing; a line of spaces clears the name.
- [ ] `\` shows D1's `dodiscovered` as a page; with a count or through the menu request C asks for the order first: `disco_orders`, `set_discosort`. The backtick asks the class when there is more than one, then shows `doclassdisco`.
- [ ] Tests (`naming_commands.rs`): `the_call_menu_has_c_s_rows_and_keys`; `an_empty_pack_hides_two_rows`; `a_type_called_from_the_pack_shows_its_name`; `a_space_clears_the_name_and_escape_keeps_it`; `a_discovery_is_renamed_by_its_row`; `the_floor_is_called_from_afar`; `the_inventory_by_type_filters_by_what_is_known`; the question texts of `discover-by-use` and `names-events`, whose `ask` lines leave their lists of skipped questions.
- [ ] No golden moves.

### Task A3: One source of rows for every client (Sonnet, lane `names`, after V1; the last step after D1)

**Files:** `crates/nethacked-agent/src/command.rs` (`inventory`, `item_line`), `crates/nethacked-agent/src/naming.rs`, `crates/nethacked-agent/src/ending.rs`, `crates/nethacked-agent/src/graphql.rs`, `crates/nethacked-agent/src/observation.rs`, `crates/nethacked-wasm/src/lib.rs`, their tests and fixtures. Not `arms/`, `getobj.rs` or `filters.rs`: A2 works there.

- [ ] `AgentSession::inventory()` builds its names with the engine's `doname` in the order of `invent()`; `item_line` goes. `ItemChoice` keeps its fields.
- [ ] `Command::Inventory` gives the rows of `display_inventory`, with class headings, as a menu prompt that takes no pick (C `PICK_NONE`), or its one line. It stores what the hero saw.
- [ ] The disclosure at the end (`ending.rs`) and the dump log call I2's pack identification first, as C's `done` does (end.c, `disclose`), and print the same rows.
- [ ] GraphQL's item rows and wasm's `name` and `display_name` (`crates/nethacked-wasm/src/lib.rs:154`) carry the engine's name. The true name of an unknown type reaches no client: not in a field, not in an id. Where a client needs the kind to draw a glyph, it gets the look (`object_glyph`), not the type.
- [ ] `naming.rs`: what only repeats the engine becomes a call; what nothing calls goes.
- [ ] wasm's `step` takes a position, so that `call_floor` reaches a square (finding in GR1's agent list).
- [ ] After D1: the discoveries rows reach MCP, JSON-RPC, GraphQL and wasm with their number (never the `ObjIdx`), so that `rename_discovery` can be called.
- [ ] Tests: `look_unknown_names.rs` also walks the GraphQL rows, the wasm rows, the disclosure and the dump log; a golden JSON fixture moves only in the name fields, and each change is listed.

### Task T21: The terminal goes away (Sonnet, lane `terminal`, after T1)

**Files:** `crates/nethacked-tui/src/app.rs`, `chargen.rs`, `modals.rs`, `endgame.rs`, `main.rs`, a new file for the input (`input.rs`), `Cargo.toml` of the crate.

**Why:** finding F76. A closed window or a lost ssh loses the game; C saves it (cmd.c `end_of_input`, end.c `done_hangup`, save.c `dosave0`). With SIGHUP ignored the client spins at full CPU.

- [ ] All reads of events go through one function. It knows two ends of the input: a hangup signal (SIGHUP, and SIGTERM as C's `hangup` takes it, read unixmain.c `sethanguphandler`) and a terminal that is gone. Both return the same error to every caller, and no loop of the client may swallow it.
- [ ] On that error the client saves as `S` does, without drawing and without a question, and ends. A pending question stays in the save. A hero who is dead is not saved: the end flow is written as C does it without input. Character creation and the menus before the game just end.
- [ ] A failed save says why on stderr and ends with a code other than 0.
- [ ] The idle client uses no CPU that can be measured: no short polling loop.
- [ ] Tests drive the real binary in a pseudo terminal (a start: `~/.cache/nethacked-m4/reports/F76-hup.py`): the window closes with SIGHUP at its default and ignored, on the map, in a menu, inside the wish's line, in character creation; each ends within two seconds, and the next start restores the game at the same turn. They run in `cargo test` and are skipped only where there is no pseudo terminal.

### Task T22: No rule goes by a name (Sonnet, lane `tools`, after T19)

**Files:** a new `scripts/find-name-tests.py` with its test and `scripts/name-tests-allowed.txt`; `scripts/check-all.sh`; in `crates/nethacked-{core,data,arena,sim,agent}/src` the lines it finds.

**Why:** finding F80. T17 looked for copies of C's tables and constants; code that decides by a name (`item.name.contains("acid")`, `a.name == "shopkeeper"`) is the same kind of copy, and it is wrong as soon as two names share a word.

- [ ] The script lists each place where a branch depends on the text of an object's, a monster's, an artifact's or a role's name: `contains`, `starts_with`, `ends_with`, `==`, `eq_ignore_ascii_case`, `match` on `name.as_str()` or on a lower-cased copy of it, and a list of words used with `any`. Tests, `owner_persistence/` and text that a player or a client typed (the wish, search, commands) are not findings. `--check` fails on a line that the allow list does not name.
- [ ] A test of the script has one case of each form and one of each exception.
- [ ] Each finding is replaced by what C asks at that place: the type (`ItemKindId`), the species (`MonsterSpeciesId`), a flag of `permonst` or `objclass`, the role's id. Read C's line first and cite it. What the name test got wrong gets a test and a line in the report.
- [ ] Objects and monsters of a rule pack have no C id: read docs/ and the packs' tests for what a name gives them today. If a pack needs it, it stays in one function, with that reason.
- [ ] Code that a later milestone replaces whole (shops and priests M5, the quest M6) may stay, with its milestone in the allow list. Nothing else may.
- [ ] `--check` is a step of `check-all.sh`. If goldens move, prove each cause.

### Task A5: The purse and the far look in the commands (Opus, lane `agent`, after the repairs of GR2)

**Files:** `crates/nethacked-agent/src/getobj.rs`, `menus/category.rs`, `menus/objlist.rs`, `arms/`, `look.rs`; `crates/nethacked-sim/src/pager.rs` only where a term is missing.

**Why:** since GR2-5 the hero's gold is only the number `player_gold` (the purse), as C's one `$` stack. The list of `i` has its row; the commands do not know it (report GR2-stacks-done.md, *handoff*; A2A1.md, *gaps*). Farlook (F74) names the real object where C describes what the map shows.

- [ ] `getobj` (invent.c): `$` answers with the purse, with a count (`d`, then `20$`), and each command's filter says what C says of it: drop, throw, `#adjust`, `C`, `#name`, wield, put in. The letters that a prompt offers have `$` where C's have it.
- [ ] The categories and lists (`query_category`, `query_objlist`, `D`, `A`, `I`, `,`): the class "Coins", the `$` row, the counts by curse state as C counts gold, and a pack with gold only is not empty.
- [ ] Dropping or throwing gold takes it from the purse, makes one object with C's draws, and an altar or a shop treats it as C does, as far as the engine has those; what is missing gets a `// not modelled:` note with its milestone.
- [ ] Farlook and `/` take the text from `look_at_object` (pager.c), with its draws for a generic or a hallucinated look; `top_object_name` goes. The quick look under the cursor that clients draw without a command must not draw from the game's stream.
- [ ] The traces `object-menus`, `naming` and `names-events` are replayed with their gold lines: no filter for gold is left in a test.
- [ ] Goldens: the bots' far looks may move the stream; prove each cause.

### Task T1: The lists in the terminal (Sonnet, lane `terminal`, after A1 and A3)

**Files:** `crates/nethacked-tui/src/`, `crates/nethacked-tui/tests/`.

- [ ] Draw `PromptKind::Menu` with headings, blank rows and plain lines. A row with `keys` empty and `heading` false is a plain line and cannot be picked. A row with `auto` gets its letter from the window (`a` to `z`, `A` to `Z`), and the letters start again on each page; any other row shows the first character of `keys`, and each character of `keys` picks it. `MenuMode::None` picks nothing: any key closes it.
- [ ] A menu or window longer than the screen has pages, with C's keys (`>`, `<`, `^`, `|`, space and Enter as in wintty.c `process_menu_window`) and its "(1 of 2)". Every key of that function that the engine's menus can use works; one that is left out is named in the report with its C line.
- [ ] A count typed before a row's letter goes into the pick: `Answer::MenuCounts(Vec<(row, count)>)`, 0 for the whole stack, in menu order. Closing a menu without a pick (`Answer::Menu(vec![])`) and escape (`Answer::Cancel`) are two answers: in the order menu the first goes on and the second ends the command.
- [ ] `YesNo` with empty `choices` (the letter of `#adjust`): any key answers, its case is kept, and no `[]` is drawn. A text prompt sends the line as typed, untrimmed: an empty line changes nothing, spaces take a name away. `Page` windows close on any key.
- [ ] `i`, `I`, `\`, the backtick, `C`, `#name`, `#adjust`, `,`, `d` with a count, the scroll of identify and the wish run to their end, in English and in Ukrainian. One test for each, at the client's own level, on a state made by `stage`.
- [ ] The help lists the keys as A0 bound them.
- [ ] Live check in tmux at 80x24 and at 120x40, with states made by `stage`: an unknown look, a known curse state, known charges, a stack, a pile of more than one page. The screens as text go to the report.

### Task W1: The lists in the browser (Sonnet, lane `browser`, after A1 and A3)

**Files:** `web/play/`, `web/js/`, `web/css/`, `crates/nethacked-wasm/src/` only where a prompt does not reach the page. A rule that both frontends need (the letters of a page, the count before a letter) has one home in Rust that wasm exposes, or the page's own tested module when it is drawing only.

- [ ] Draw `PromptKind::Menu` with headings, blank rows and plain lines. A row with `keys` empty and `heading` false is a plain line and cannot be picked. A row with `auto` gets its letter from the window (`a` to `z`, `A` to `Z`), and the letters start again on each page; any other row shows the first character of `keys`, and each character of `keys` picks it. `MenuMode::None` picks nothing: any key closes it.
- [ ] A menu or window longer than the screen has pages, with C's keys (`>`, `<`, `^`, `|`, space and Enter as in wintty.c `process_menu_window`) and its "(1 of 2)". Every key of that function that the engine's menus can use works; one that is left out is named in the report with its C line.
- [ ] A count typed before a row's letter goes into the pick: `Answer::MenuCounts(Vec<(row, count)>)`, 0 for the whole stack, in menu order. Closing a menu without a pick (`Answer::Menu(vec![])`) and escape (`Answer::Cancel`) are two answers: in the order menu the first goes on and the second ends the command.
- [ ] `YesNo` with empty `choices` (the letter of `#adjust`): any key answers, its case is kept, and no `[]` is drawn. A text prompt sends the line as typed, untrimmed: an empty line changes nothing, spaces take a name away. `Page` windows close on any key.
- [ ] `i`, `I`, `\`, the backtick, `C`, `#name`, `#adjust`, `,`, `d` with a count, the scroll of identify and the wish run to their end, in English and in Ukrainian. One test for each, at the client's own level, on a state made by `stage`.
- [ ] The help lists the keys as A0 bound them.
- [ ] On a phone a row is picked by a tap, a page is turned by a button, and a count can be typed without a keyboard.
- [ ] Live check in a browser at 390 and 1280 pixels with the states of T1. Screenshots go to the report's folder.

### Task Y1: Ukrainian words for the looks (Sonnet, lane `stacks`, after N2)

**Files:** `crates/nethacked-i18n/src/` (the word tables), `crates/nethacked-i18n/tests/`.

- [ ] Every look of the generated appearance table, the five kinds of class words that go with them, and the kit names of finding F30 have a Ukrainian form in the nominative and, where a line needs it, the accusative.
- [ ] A test walks the generated tables and fails on a look or an item name without a Ukrainian word, so that a later extraction cannot add one unnoticed.
- [ ] The gaps named in `GR1-ident-done.md`: no English verb behind a Ukrainian name (`with_verb`).
- [ ] No English text changes; no golden moves.

### Task Z1: Cleanup (Sonnet, lane `sim`, after gate 2)

- [ ] Delete what nothing calls: the data crate's generator and `ItemInitProfile`, the pack key `initialization` (from `ItemDef`, the wire format, the schema and the docs; the pack parser rejects unknown keys, and there is no backward compatibility: owner answer 5), the unused knowledge lattice of `nethacked-core` (`identification`).
- [ ] The leftovers of Q2 (its report, *gaps*): `nethacked_core::{parse_wish, rub_lamp, RubResult}`, the old wish and djinni texts, `normalize_wish_name` where only the stage still uses it, `UNWISHABLE`.
- [ ] `Messages::divine_crowning` when only the owner runtime still calls it; finding F68 (`deepest_level` in `end.rs` uses the branch number).
- [ ] The hand-written copies of C data that `python3 scripts/find-data-copies.py` lists (21 at a9be33a: 3 tables, 18 constants). A table goes: its reader takes the generated one (`DEF_INV_ORDER`, `WRP`). A constant gets one home: the generated data where the extractor has it or can have it, or else one named constant with its C line in the lowest crate that needs it (`nethacked-types`), and every other place takes it from there. `owner_persistence/` does not build: leave it, and put its line in `scripts/data-copies-allowed.txt` with the reason.
- [ ] When the list is empty, the script becomes a step of `check-all.sh`, right after the shape check.
- [ ] No golden moves; the pack schema's tests change only where the key goes.

## Tool tasks (owner, 2026-12-12)

They keep mistakes of the process from coming back: each turns a rule that agents forget into a check or a script. T16 to T18 run in order on lane `tools` beside the waves; T19 waits for the engine files to be free.

### Task T16: The shape check before every commit (Sonnet, lane `tools`)

**Why:** `check-code-shape.py` is the last of `check-all.sh`'s 28 steps. X3, V1 and Q2 each learned only there that a function was too long, after the whole run.

**Files:** `scripts/hooks/pre-commit` and `scripts/hooks/pre-merge-commit` (new), `scripts/setup-hooks.sh` (new), `scripts/check-all.sh` (the order), `scripts/tests/test_hooks.py` (new), `docs/workflow.md`.

- [ ] The hook runs `python3 scripts/check-code-shape.py --base origin/main --worktree` when the commit touches a `.rs` or `.js` file, and refuses the commit with the script's own lines. It takes under two seconds; measure it and write the time down.
- [ ] `setup-hooks.sh` sets `core.hooksPath` to the new folder by its relative path, so every worktree runs its own version and a branch without the folder runs nothing. Look first whether the repository already has hooks in `.git/hooks` and keep them working (`setup-merge-driver.sh` is the model for such a script). Run it once.
- [ ] `check-all.sh` runs the shape check right after `cargo fmt`, not last.
- [ ] Tests in a scratch repository: a function that is too long stops the commit; a commit of documents runs nothing; a merge commit is checked too.

### Task T17: Hand-written copies of data (Sonnet, lane `tools`, after T16)

**Why:** the rule is that tables come from C through the generators (`crates/nethacked-data/src/generated/`), but nothing finds a copy written by hand. Known today: `INV_ORDER` in `arms/remarm.rs` beside the generated `DEF_INV_ORDER`; `INVLET_BASIC` in `crates/nethacked-agent/src/arms/weapons.rs` and `crates/nethacked-sim/src/invent/letters.rs`; `BUFSZ` in `crates/nethacked-sim/src/discoveries.rs` and `crates/nethacked-sim/src/wish/text.rs`. `check-no-static-tables.sh` looks only for old table names.

**Files:** `scripts/find-data-copies.py` (new), `scripts/data-copies-allowed.txt` (new), `scripts/tests/test_find_data_copies.py` (new).

- [ ] It reports, in `crates/*/src` outside the generated files and tests: a `const`, `static`, array or `match` table of four or more entries whose entries are those of a generated table, or a run of them; two constants with one name; a constant with the name of a C `#define` whose value is not C's; a bare number beside a comment that names the C macro it stands for.
- [ ] Every line names the copy, the original and the place. Read each finding before you trust the rule: the report gives the count per rule, and how many were false. An entry of the allowed file needs a reason.
- [ ] The result is a list, not a repair: `~/.cache/nethacked-m4/reports/T17.md`, grouped by the lane that owns the file. Files of running batches are left alone.
- [ ] Z1 cleans the list. The commit that empties it also adds `find-data-copies.py --check` to `check-all.sh` and to CI.

### Task T18: Build directories of merged lanes (Sonnet, lane `tools`, before gate 2)

**Why:** a lane's `target/` is 11 to 26 GB, and the disk was down to 38 GB twice in M4.

**Files:** `scripts/plan/clean_targets.py` (new), `scripts/tests/test_clean_targets.py` (new), the gate procedure in this plan (step 8).

- [ ] `clean_targets.py <lane>...` deletes `.worktrees/<lane>/target` and nothing else. For each lane it checks, and refuses with the reason: the branch is an ancestor of the trunk named by `--into`, the worktree is clean, no process works inside it (`lsof -d cwd`), and the path is a real directory under `.worktrees/`, not a link.
- [ ] Without `--yes` it only prints what it would delete and how much that frees. Without a lane name it lists every lane with its state. It never removes a worktree or a branch.
- [ ] Tests for each refusal, in a scratch repository.
- [ ] The gate procedure calls it in place of the deletion by hand, and after each merge outside a gate.

### Task T19: Fewer conflicts in shared files (Sonnet, lane `sim`, after D3's merge, with Z1)

**Why:** `crates/nethacked-sim/src/question.rs` and `crates/nethacked-sim/src/actions/mod.rs` were in conflict in the merges of K2 with Q2 and of D2 with both: every task adds its arm in the same place.

**Files:** `crates/nethacked-sim/src/question.rs` and a new `question/` folder; `crates/nethacked-sim/src/actions/mod.rs`; `crates/nethacked-sim/src/lib.rs` where it must.

- [ ] Each question (lift, identify, wish, call) has its own file with its state, its prompt and its answer. `question.rs` keeps the enum and one line for each.
- [ ] `dispatch` in `actions/mod.rs` hands each family of actions (pack, names, worn things, magic, movement) to its own file, each with its own `match`. An action that no family takes is a compile error, not a silent arm.
- [ ] A move of code only: no rule changes, no golden moves, the JSON of the actions and of the saved question stays byte-identical (a test compares both before and after).
- [ ] `scripts/plan/lane_collisions.py` shows the effect: the report gives its count for these files on the wave 2 branches, and what it would be now.

**Metrics** (orchestrator, at gate 2): a section for gates 1 and 2 in `docs/pipeline-metrics.md`.

### Task Cw: Gate chore (Haiku, main checkout, at each gate)

The orchestrator gives you the wave's reports, earliest first.

- [ ] **Step 1.** Run `python3 scripts/plan/apply_rows.py <reports>` (first with `--check`). It applies the status, evidence and note of every `rows:` line and prints each change; do not edit a status cell by hand. If it refuses a line, report the line it names and stop; do not repair the report. By hand only what a `rows:` line cannot carry: a row's note a worker put in `gaps:` and the closed findings in `docs/findings.md`. A row is `✅ PRESENT` when the engine reports it done and, for a row a player sees, both frontends report it done.
- [ ] **Step 2.** Regenerate: `python3 scripts/extract/c_logic.py --join`, `python3 scripts/parity-summary.py`, `python3 scripts/behaviour-coverage.py`, `python3 scripts/plan/call_clusters.py`.
- [ ] **Step 3.** `git add docs/parity data/nethack-5.0/logic-index.json`.
- [ ] **Step 4.** Each of those four with `--check`, and `bash scripts/check-doc-links.sh`, pass.
- [ ] **Step 5.** If anything is staged, commit as `docs: parity rows after gate <n>`; otherwise report "nothing to commit". Report the new row totals in one line.

### Task R: Final pass and pull request (orchestrator)

1. One short find-then-refute pass on the review model (*Models*) over `git diff main...feat/m4`, for what no gate review could see: an interaction between two gates' code, and any `(M4)` marker left in `crates/`. Save it to `~/.cache/nethacked-m4/reports/R.json`. Repairs as in *Gate review*.
2. Merge, run `bash scripts/check-all.sh`, run Cw, push.
3. Open the PR into `main` as the owner. Its body lists:
   - the 13 exit rows and the rows that moved with them;
   - the moved-on parts with their milestones;
   - every golden change with its cause;
   - each gate review's results;
   - the spec's open questions and how each was applied.
   Merge it when CI is green.

### Task V: Release v0.7.0 (orchestrator)

1. Bump every workspace crate to 0.7.0 and run `cargo update -w`. Update the roadmap's Done table, restate the roadmap's M4 exit row by row as in the spec, and update the status board. Open the release PR and merge it when CI is green.
2. Create the annotated tag, then `gh release create --verify-tag` with notes in the v0.6.0 style.
3. Run `scripts/build-cf.sh` and a local Playwright smoke test of `deploy/cloudflare/dist`: pick a role, `i`, pick up a stack, the discoveries list, `#name`, `#quit`.
4. Run `cd deploy/cloudflare && npx wrangler deploy` and check the live `nethacked-build` meta.
5. Post a hub progress note, then remove the worktrees, the `lane/*` branches and the `m4-gate-*` tags.

## Owner answers (2026-12-12)

The spec's *Owner answers* give each in full. All six are applied.

1. **Questions asked inside an action** (the identify menu, the wish's second try): build one pending-question state in M4 (X2, D3, Q2).
2. **Ukrainian for the 255 looks:** translate in M4 (Y1).
3. **The terminal's keys:** `\` is C's discoveries list and the backtick its class list; the language switch keeps `L` (A0 rebinds the keys, T1 draws the lists).
4. **Naming monsters:** M5.
5. **The old generator and the pack key `initialization`:** delete both, with no backward compatibility (Z1).
6. **X0 and X1 on Sonnet,** by the model rule: they port no C.

## Owner answers A–D (2026-12-12)

The owner answered the spec's four open questions on 2026-12-12.

- **A. The nine roles.** The engine has nine roles; C's knowledge lists and names cover thirteen. *Answer:* port the nine, mark the other four `// not modelled: role not in the engine (M7)` (I2, N1).
- **B. Pack-added items in generation.** A pack item has no C id and no `oc_prob`. *Answer:* pack items get rows after the C rows, weighted by their `generation_weight`, and `mksobj_pack` runs their class's handler (X1, G1, G2).
- **C. The djinni's wish.** Today's djinni gives a scroll of identify. *Answer:* it gives C's wish through Q2's one entry (X2 moves `handle_rub`).
- **D. The turn counter's key in the terminal.** The backtick leaves it. *Answer:* `O`, C's options key; until the options menu (M8) it toggles the `time` option (A0).
