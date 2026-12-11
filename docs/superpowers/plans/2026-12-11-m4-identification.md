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

**Spec:** [`docs/superpowers/specs/2026-12-11-m4-identification-design.md`](../specs/2026-12-11-m4-identification-design.md). Its *Owner decisions on execution* are applied here. Its *Open questions for the owner* lists five choices; this plan applies each recommendation until the owner answers (see the end of this plan).
**Worker rules:** [`docs/workflow.md`](../../workflow.md).

## Global Constraints

**Branches and C source:**
- The milestone branch is `feat/m4`, cut from `main` at the v0.6.0 release commit.
- Lanes work in `.worktrees/<lane>` on `lane/<lane>`.
- `$NETHACK_SRC` is the absolute path of `NetHack-5.0.0/` in the main checkout. It is read-only, not in the repo and never committed. Every worktree has a symlink `NetHack-5.0.0` to it.
- Only the oracle kit builds or runs C. Product code and CI never do.

**Models** (a hook checks the `Agent` description):
- **Opus ports C:** I1–I3, N1–N3, E1–E3, G1–G3, K1–K3, Q1–Q2, D1–D3, V1–V2, A1–A2. The description starts `M4 batch <name>`; a repair's starts `M4 repair <lane>`.
- **Sonnet does tools, wiring, frontends and mechanical work:** T-P, X0, X1, X2, A0, A3, O4, F1, T1, W1, Y1, Z1, the golden agent and merge conflicts.
- **Haiku:** Cw.
- **Fable:** the plan review, every gate review (finders and refuters), the later waves' tasks (P2, P3) and the final pass. The description contains `review` or `plan`.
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
- `names`: the new `crates/nethacked-sim/src/objnam.rs` and `src/objnam/{view,xname,doname}.rs`; `crates/nethacked-sim/src/wear/names.rs` and `crates/nethacked-sim/src/wield/names.rs`; the new `crates/nethacked-i18n/src/objnam/{mod,view,xname,doname}.rs`; `crates/nethacked-i18n/src/weapons/objnam.rs`.
- `grammar`: the new `crates/nethacked-i18n/src/grammar/`, and the bodies of `an` and `makeplural` in `crates/nethacked-i18n/src/lib.rs`; for N3 and E3, the new `crates/nethacked-i18n/src/objnam/{corpse,forms}.rs` and `crates/nethacked-sim/src/objnam/{corpse,forms}.rs`.
- `mkobj`: the new `crates/nethacked-sim/src/mkobj.rs` and `src/mkobj/`; `crates/nethacked-sim/src/u_init.rs`, `crates/nethacked-sim/src/actions/stairs.rs` and `crates/nethacked-sim/src/object_timers.rs`; `crates/nethacked-data/src/{item_init,containers,generation,artifacts,ruleset}.rs`.
- `agent`: `crates/nethacked-agent`, and the action-name tables in `crates/nethacked-wasm/src/command.rs`.
- `terminal`: `crates/nethacked-tui`. `browser`: `crates/nethacked-wasm`, `web/play`, `web/js`.
- Tests: each task adds its own new files under `crates/<crate>/tests/`. No lane edits another lane's test file before F1.
- `crates/nethacked-agent/tests/golden_determinism.rs`: any engine lane may update the expected values. See *Goldens*.

**One-time grants.** A task edits another lane's file only here:
- X0, X1 and A0, which run before or beside wave 1: the files they list.
- G1: the one `next_ident` draw in `crates/nethacked-sim/src/wield/split.rs`.
- I3: a comment-only re-label in the marker files it does not own.
- F1, at gate 1: any lane's test files, and `crates/nethacked-i18n/src/weapons/objnam.rs`.

**API rules:**
- After X1, no engine task adds an `ActionAst` variant, an object field, a per-game field or a C extraction. A task that needs one stops and reports; the orchestrator runs a Sonnet task for it on lane `sim`.
- A task fills the stubs X1 made for it and keeps their signatures. A signature that does not fit: stop and report.
- Engine lanes only add public API.
- New `Command`, `PromptKind` and `Reply` variants are added in A0 and A3 only.
- MCP, JSON-RPC, GraphQL and wasm `step` keep working and take the new action names.

**Knowledge rules** (new in M4):
- Product code reads a type's known-name flag, description, color, material, toughness, probability and user-given name only through X1's per-game accessors, never from `ItemDef` or the generated row.
- Only `mksobj` makes an object as C does. The direct constructors (`create_item_record`, `create_item_record_by_id`) make *staged* objects, with every knowledge bit set; they stay for tests and staging. Product code that creates an object in play calls `mksobj` or `mkobj`.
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
| 1 | Ident | `ident` | I1 (236) → I2 (274) → I3 (126) | 636 | Opus | after gate 0 |
| 1 | Names | `names` | N1 (667) → N2 (780) | 1,447 | Opus | after gate 0 |
| 1 | Grammar | `grammar` | E1 (227) → E2 (489) | 716 | Opus | after gate 0 |
| 1 | Forms | `grammar` | N3 (375) → E3 (248) | 623 | Opus | after Grammar's report and N1's commit |
| 1 | Mkobj | `mkobj` | G1 (496) → G2 (689) → G3 (197) | 1,382 | Opus | after gate 0 |
| 2 | Stacks | `stacks` | K1 (852) → K2 (403) → K3 (239) | 1,494 | Opus | after X2 |
| 2 | Wish | `wish` | Q1 (1,151) → Q2 (600) | 1,751 | Opus | after X2; Q2 after K1's commit |
| 2 | Lists | `ident` | D1 (541) → D2 (400) → D3 (183) | 1,124 | Opus | after X2 |
| 2 | Invent | `invent` | V1 (557) → V2 (301) | 858 | Opus | after K1's commit |
| 3 | Commands | `agent` | A1 (390) → A2 (645) | 1,035 | Opus | after gate 2 |
| 3 | Wiring 2 | `agent` | A3 | – | Sonnet | after Commands |
| 3 | Frontends | `terminal`, `browser` | T1 · W1 | – | Sonnet | after A3 |
| 3 | Looks, cleanup | `i18n`, `sim` | Y1 · Z1 | – | Sonnet | after gate 2; Z1 after A3 |

- **Totals:** wave 1 is 4,804 C lines, wave 2 is 5,227, wave 3 is 1,035; M4 is about 11,100 (M3: 11,164).
- **Longest path of wave 1:** `names`, 1,447 lines in one batch; the `grammar` lane is 1,339 in two; `mkobj` is 1,382. No batch is over 1,800 lines. M3's lesson: a batch of about 4,300 lines took four times as long as one of about 2,000.
- **Ident is small** (636 lines, plus 54 call lines and about 55 marker sites). Its files allow nothing more in wave 1.
- **How sizes were measured.** `python3 scripts/plan/engine_map.py --size --card <ids>` reads every backticked index function of a task's section, and the index holds only functions with a draw, message or prompt. On this plan it prints 2,316 lines for wave 1, with 0 for N1, N3 and the three grammar tasks. The figures above come from the same resolver over each **Ports** list, read from the C source. T-P fixes the tool.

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

1. **A name never tells what the hero does not know.** An unidentified ring shows its per-game look in every line that names it: inventory, pickup, drop, wear, throw, the death text. A type called by the player shows that name. [N1, N2, N3, F1]
2. **One seed, one shuffle.** The same seed gives the same looks; two seeds differ; a save and restore keeps looks, discoveries and type names; no type whose name C knows from the start moves. [I1, X1]
3. **Discovery happens once.** Putting on an unknown ring that shows itself discovers the type, exercises Wisdom once (o_init.c:483, `discover_object`) and renames every other ring of that type. A second ring of the type draws nothing. [I2, I3]
4. **Every creation takes the id draw first.** `mksobj` draws the id before any roll (`mksobj`, mkobj.c:1187). A container's contents, a stack split and a wished object take theirs too. No object leaves creation with a field C cannot produce. [G1, G2, K1]
5. **The kit is C's.** A Valkyrie sometimes starts with two food rations (`mksobj_init`, mkobj.c:970-972). A Wizard's class-only items are drawn with C's retries, and the kit's types are known as C knows them. [G3, I2]
6. **Stacks never lose or duplicate.** Picking up, splitting, throwing and merging keep the total quantity. Objects merge only when `mergable` says so, and a merge that reveals something prints "You learn more about your items by comparing them." (`merged`, invent.c:941). Inventory letters stay put. [K1, K2, V2]
7. **Odd plurals and articles.** "knives", "pair of" boots (F58), a scroll labeled with two words, a name containing "of", a stack of one. The grammar table from C passes with no row skipped. [E1, E2, N1]
8. **Wishing edges.** A count and an enchantment over C's caps; a text that fits nothing prints "Nothing fitting that description exists in the game." (`makewish`, zap.c:6362) and asks again; the Amulet of Yendor gives the fake; the wished object lands in the pack and merges. [Q1, Q2]

---

## Run protocol (orchestrator)

You read this plan, `docs/status.md`, worker reports and CI results. You never read code or diffs.

**Tick.** Each time you wake (start, an agent's completion notice, a CI result, a restart), make one pass, then end the turn:
1. Read `docs/status.md`. If a gate is in progress, continue it from its first unfinished step and do nothing else this tick.
2. For each agent that finished, save its reply verbatim to `~/.cache/nethacked-m4/reports/<batch>.md`. Then set each task's row: state, commit, a one-line note. A reply of `stopped` is `blocked`. Add each `gaps:` line to `docs/findings.md`.
3. **Tooling check.** If a report has no `tools:` line for the C it ported, send the agent one message asking for it and for whatever that changes. This counts as its one failure retry.
4. Dispatch every `todo` batch whose *Starts* condition holds. Mark it `running` first.
5. When every batch of the wave is `done`, run the gate.

**Cross-lane edge.** A task inside a running batch counts as done for another batch's *Starts* condition when its commit (`feat: <task id> ...`) is on its lane branch. Before dispatching the dependent batch, merge that commit into its worktree: `git -C .worktrees/<lane> merge --no-edit <commit>`. A conflict outside `golden_determinism.rs`: stop and ask.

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
8. **Green:** tag the commit `m4-gate-<n>` (a local tag). Record the gate in `docs/status.md` and post a progress note to the hub. Fast-forward every lane worktree and delete the merged lanes' `target/`. Add the batch times from `python3 scripts/plan/pipeline_metrics.py <subagents dir> --match "M4 batch"` to `docs/pipeline-metrics.md`; targets: first edit under 5 minutes, finding the way under 20% of the time.
9. **Review and go on.** Start the *Gate review*. Without waiting for it, correct the next wave's tasks against the merged code and this wave's handoffs (*Plan edits*), then dispatch the next wave.

**Gate review** (owner, 2026-12-11). After each gate's merge, a find-then-refute Workflow reviews only that gate's diff, `git diff m4-gate-<n-1>..m4-gate-<n>` (for gate 0, `main..m4-gate-0`):
- **Finders:** Fable, one per touched area. The areas are the batches merged at the gate. Each finder gets its area's files, the logic map, the message table, the traces and the *Review Focus*.
- **Refuters:** each finding gets a Fable refuter in its own worktree at the gate's commit. It reruns the finding's input and tries to refute it. A finding is confirmed when the refuter cannot, and it has a failing test or a C citation.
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
| Gate 1 | F1, review, P2's tasks, X2 | | | | | |
| 2 | Stacks · Wish · Invent | Lists | | | | |
| 3 | Y1 · Z1 | | | | | A1 → A2 → A3, then T1 · W1 |
| Close | R, PR, V | | | | | |

---

### Task P: Prep (orchestrator)

- [ ] Cut `feat/m4` from `main` at the v0.6.0 release commit, with this plan and the spec on it; push it.
- [ ] Create the worktrees `sim`, `oracle`, `ident`, `names`, `grammar`, `mkobj`, `agent` and `tools` on `lane/<lane>`, each with the `NetHack-5.0.0` symlink. `mkdir -p ~/.cache/nethacked-m4/reports`.
- [ ] Check that the new `scripts/plan/brief.py` and the agent's `stage` text action are on `main`. Without the script, assemble briefs by hand (*Briefs*). Without `stage`, wave 3's live checks wait for it; waves 0 to 2 do not need it.
- [ ] Plan review: a find-then-refute Workflow on Fable over this plan and the spec (description `M4 plan review`). Fix what it confirms; `python3 scripts/check-plan-refs.py` on both prints `plan references ok`.
- [ ] Add the per-gate review to the Checks section of `docs/workflow.md` (owner, 2026-12-11). Set the board in `docs/status.md`, one row per task. Commit and push.

### Task T-P: Planning tools for M4 (Sonnet, lane `tools`)

**Files:** `scripts/plan/call_clusters.py`, `scripts/plan/engine_map.py`, `scripts/tests/test_call_clusters.py`, `scripts/tests/test_engine_map.py`.

- [ ] `call_clusters.py`: add this plan to `PLANS`; `ENGINE_LANES` gains `ident`, `names`, `grammar`, `mkobj`, `stacks`, `wish` and `invent`; `NOT_A_SLICE` gains `X1` and `X2`. `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m4-identification.md --milestone M4` then sets wave 1's engine tasks against the clusters. Wave 2's clusters appear once P2 writes its tasks.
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
- `nethacked_data::objclass(ItemKindId) -> &'static ObjClass`: one generated row per C object, with `descr` (C `OBJ_DESCR`), `name_known`, `merge`, `uses_known`, `charged`, `nowish`, `tough`, `unique`, `magic`, `color`, `material`, `prob`, `dir` and `level`. A pack item with no C id has no row: no description, a known name, its class's defaults.
- `nethacked_types::generated::grammar`: C's word lists, each a slice named after its C array.
- `nethacked_data::object_tables`: the other tables below, each named after its C array.

- [ ] Rename the flag `no_name_known` to `name_known` in `BIT_NAMES` (`scripts/extract/c_tables.py`) and regenerate. It is C's `nmkn` bit (objects.h:42, `BITS`): it is set on exactly the 139 objects that have no description.
- [ ] Extract with `c_array`, never by hand, the tables the spec's Part 1 lists, and also `compounds` (objnam.c:2786), `def_inv_order` (options.c:118), `sir_Terry_novels` (do_name.c:1591), `candy_wrappers` (read.c:283) and `tintxts` (eat.c:143). The word lists that `nethacked-i18n` reads go to `crates/nethacked-types/src/generated/`, because that crate depends only on `nethacked-types`.
- [ ] `python3 scripts/extract/c_tables.py --check` and `python3 scripts/extract/gen_rust.py --check` pass. `ItemInitProfile` and its generator stay as they are (Z1 removes them).
- [ ] Tests (`m4_tables.rs`), each fact read from C:
  - 463 rows; 324 have a description and 139 have `name_known`; no row has both or neither;
  - `one_off` maps `knife` to `knives` (objnam.c:2662), and `as_is` holds `boots`;
  - the first `spellings` entry maps `pickax` to `PICK_AXE` (objnam.c:3377);
  - `shuffle_classes` has seven classes and `shuffle_types` four types (`shuffle_all`, o_init.c:325).
- [ ] Goldens must not move.
- **Report handoff:** each generated name and where it lives, for X1 and wave 1.

### Task X1: State, accessors, actions and seams (Sonnet, lane `sim`, after X0)

X1 adds state and seams. Every default keeps today's behaviour, so no golden moves. It ports no C logic: where a stub needs logic, it stays empty.

**Files:**
- `crates/nethacked-arena/src/` (the object state, in a new file), and every `ItemRecord {` literal in the tree (56, half of them in `crates/nethacked-sim/tests/simulation_tests.rs`);
- `crates/nethacked-sim/src/world.rs` (the two fields and the `init_objects()` call), `src/lib.rs` (`mod` lines), `src/u_init.rs` and `src/actions/stairs.rs` (stub calls only), `src/weapon.rs` and `src/wear/names.rs` (the material reader only), `src/actions/mod.rs` (the new arms);
- every new module of wave 1, empty or with stubs: in `crates/nethacked-sim/src/`, `o_init.rs`, `u_init/knows.rs`, `identify.rs`, `objnam.rs`, `objnam/{view,xname,doname,corpse,forms}.rs`, `mkobj.rs`, `mkobj/probs.rs`; in `crates/nethacked-i18n/src/`, `objnam/{mod,view,xname,doname,corpse,forms}.rs`, `grammar/mod.rs`, `discoveries.rs`, with their `mod` lines in `lib.rs`;
- `crates/nethacked-core/src/ast.rs`, and any exhaustive `ActionAst` match in the agent, terminal and wasm crates (a minimal arm);
- `scripts/plan/c_rust_map.toml`;
- `crates/nethacked-sim/tests/m4_seams.rs`.

**Interfaces produced:**
- `ItemRecord.obj: ObjState`, with C's `o_id`, `known`, `dknown`, `bknown`, `rknown`, `cknown`, `lknown`, `oeroded2`, `greased`, `nomerge`, `age`, `oeaten`, `odiluted`, `obroken`, `invlet` and `oname`. Today's `erosion` is C's `oeroded`. `ObjState::default()` is the staged state: every knowledge bit set.
- `SimulationWorld.objects: ObjClasses`, C's mutable `objects[]` and `disco[]`, with one accessor per C field: `oc_name_known(kind)`, `oc_encountered(kind)`, `oc_uname(kind)`, `oc_descr(kind)`, `oc_color(kind)`, `oc_material(kind)`, `oc_tough(kind)`, `oc_prob(kind)`, `oclass_prob_total(class)`, `wan_nothing_dir()`, `disco(class)`, and a public setter for each, for the lanes and their tests.
- `SimulationWorld::discover_all()`: every type known and encountered. For tests of mechanics only.
- `SimulationWorld::set_bknown(id, on)`: C `set_bknown` (mkobj.c:1864); its `update_inventory` is display only.
- `SimulationWorld.ident: u32`: C's `svc.context.ident`, which starts at 2 (`newgame`, allmain.c:773).
- `ActionAst::{DropCount, PickUpSome, CallType, NameItem, CallFloor, RenameDiscovery, Adjust}`, each reaching the engine's not-yet line and spending no time.
- Stubs with call sites: `init_objects()` in `o_init.rs`, called just before `u_init_inventory()` in `world.rs`; `oinit()` in `mkobj/probs.rs`, called where `actions/stairs.rs` fills a new level; `knows_role(role)` and `knows_race()` in `u_init/knows.rs`, called at the end of `u_init_role` and `u_init_race`; `discover_kit_object(id)` at the marker in `ini_inv_use_obj`.
- Stubs without call sites: `observe_object(id)`, `discover_object(kind, mark_as_known, mark_as_encountered, credit_hero)` and `makeknown(kind)` in `o_init.rs`; `setgemprobs(level)` and `init_oclass_probs()` in `mkobj/probs.rs`.

- [ ] The object state and the per-game state, both serialized with the world. A new world's per-game state changes nothing: no look moved, every type's name known, nothing encountered, no user names, the generated probabilities. I1 turns C's values on.
- [ ] The two places that build an object's material (the weapon view in `src/weapon.rs` and `material` in `src/wear/names.rs`) read `oc_material`.
- [ ] `init_objects()` sits where the world can first draw. C runs it before `mklev()` (`newgame`, allmain.c:783 and allmain.c:807); the engine's first level is made before the world exists. Say so in a comment; M6 moves the call.
- [ ] `scripts/plan/c_rust_map.toml`: add an atom for each new object field and each `objects[]` accessor, so wave 1's skeletons arrive mapped; `python3 scripts/tests/test_c_rust_map.py` passes.
- [ ] `world.rs`, `actions/stairs.rs` and the arena's `lib.rs` are over the file cap: see *Code rules*.
- [ ] Tests (`m4_seams.rs`):
  - `staged_object_is_fully_known`;
  - `new_world_looks_are_generated_descriptions`: `oc_descr` of every type equals its generated description;
  - `discover_all_leaves_nothing_unknown`;
  - `new_actions_say_not_yet_and_take_no_time`;
  - `state_round_trips_through_save`.
- [ ] Goldens must not move.
- **Report handoff:** every accessor, setter and stub with its file and signature. The briefs of wave 1 carry it.

### Task O4: Oracle kit and traces (Sonnet, lane `oracle`)

**Files:** `scripts/oracle/{rnglog.patch,driver.c,record.py,probe.lua}`, `scripts/oracle/scenarios/*.{lua,script}`, `tests/oracle/traces/*.trace`, `tests/oracle/grammar/cases.jsonl`, `tests/oracle/README.md`, and the step-mark parser in `crates/nethacked-sim/src/oracle.rs`.

- [ ] **Record from process start.** Today logging starts off and a script turns it on. Add an environment switch read before the first draw, and a scenario key that sets it.
- [ ] **Step marks.** One `step <name> ident=<n>` line before each step of `newgame`: `init_objects` (allmain.c:783), `role_init`, `init_dungeons`, `init_artifacts`, `u_init_misc`, `mklev` (allmain.c:807), `makedog`, `u_init_inventory_attrs` (allmain.c:816) and `u_init_skills_discoveries` (allmain.c:824). The stored trace keeps the draws of `init_objects`, `u_init_inventory_attrs` and `u_init_skills_discoveries`. For any other step it keeps one line with the draw count, so a trace stays under the 200 KB cap.
- [ ] **Probe lines.** After startup: one line per object type from C's Lua `obj.class` (description, color, material, known name, probability), and one per pack object from `totable` (`o_id`, `otyp`, `quan`, `spe`, BUC, erosion and every knowledge bit).
- [ ] **Record every trace in the spec's Part 8 table.** For `mksobj-all`, make each type with `obj.new` and an id, which calls `mksobj(id, TRUE, FALSE)` (`l_obj_new_readobjnam`, nhlobj.c:368), then print its fields. Number the `startup-valkyrie` runs until one has two food rations.
- [ ] **Grammar table.** `tests/oracle/grammar/cases.jsonl`, in the dice table's format, from C's Lua `nh.makeplural`, `nh.makesingular` and `nh.an` over every object name and description, every monster name, and every entry of X0's word lists.
- [ ] If C cannot stage a scenario in wizard mode, say so in the report and the README, and record nothing for it. Wizard mode skips the wish caps (`readobjnam`, objnam.c:5073 and objnam.c:5097): `wish-forms` records the wizard path only.
- [ ] `cargo test -p nethacked-sim --locked` still passes.
- **Report handoff:** each trace and table with what it covers and its step marks, for the tasks that replay them.

### Task A0: Command wiring (Sonnet, lane `agent`, after X1)

A0 is wiring only (spec, *Owner decisions on execution* 2). It writes no filter, prompt, text or refusal: those are A1 and A2. Its brief starts from `python3 scripts/plan/api_map.py --flow Inventory,Pickup,Drop`.

**Files:** `crates/nethacked-agent/src/{command,keymap,commands,mcp,graphql}.rs`, `crates/nethacked-agent/src/commands/m4.rs`, the step-name lists under `crates/nethacked-agent/src/bin/`, the `stage` action's file, `crates/nethacked-wasm/src/command.rs`, minimal arms in `crates/nethacked-tui`, `crates/nethacked-agent/tests/m4_commands.rs`.

**Interfaces produced:**
- `Command::{Discoveries, ClassDiscoveries, Call, Name, Adjust, InventType}`.
- `MenuItem.heading: bool`, for class headings in a menu.
- `M4_STEP_ACTIONS` beside `M3_STEP_ACTIONS`, with the text names `drop_count`, `pickup_some`, `call_type`, `name_item`, `call_floor`, `rename_discovery` and `adjust`.
- `stage` keys for an item's `known`, `dknown` and `bknown`, and `type_known` for its type.

- [ ] Map C's keys from the generated commands table. In `cmd.c` they are: `known` (cmd.c:1750), `knownclass` (cmd.c:1752), `call` (cmd.c:1687), `name` (cmd.c:1773), `adjust` (cmd.c:1673) and `inventtype` (cmd.c:1742).
- [ ] Each new command and action reaches the engine's not-yet line until its engine task lands.
- [ ] If `stage` is not on `main` yet, leave its keys out and say so in the report; A3 adds them.
- [ ] The terminal's `\` stays the language switch here; T1 rebinds it (Open question 3).
- [ ] Tests (`m4_commands.rs`): each key resolves to its command; each text name reaches its `ActionAst`; MCP, JSON-RPC, GraphQL and wasm accept every name in `M4_STEP_ACTIONS`; `stage` sets each new key.
- [ ] Goldens must not move.

### Task I1: Shuffled appearances (Opus, lane `ident`)

**Ports** (card and sheet each): `init_objects`, `shuffle`, `shuffle_all`, `obj_shuffle_range`, `randomize_gem_colors`, `objdescr_is`.

**Files:** `crates/nethacked-sim/src/o_init.rs`, `crates/nethacked-sim/tests/o_init_tests.rs`.

- [ ] `init_objects` fills X1's per-game state. First each type's known-name flag takes C's starting value: known exactly when the type has no description (the repair loop of `init_objects`, o_init.c:210-224). Then the draws, in C's order: `randomize_gem_colors` (o_init.c:89-95), then `shuffle_all` — the seven classes with their material (o_init.c:339), then the four armor ranges without (o_init.c:344) — then the wand of nothing's direction (`init_objects`, o_init.c:234).
- [ ] `shuffle` (o_init.c:113) swaps the description, toughness and color of two types, and the material when asked. A type whose name is known keeps its look: the pick is drawn again until it lands on an unknown type (o_init.c:129).
- [ ] `obj_shuffle_range` (o_init.c:269): potions stop before water (o_init.c:292); amulets, scrolls and spellbooks stop at the first unique or non-magic type (o_init.c:300); rings, wands and venom take the whole class.
- [ ] `init_objects` calls `setgemprobs` and `init_oclass_probs` where C does (o_init.c:187, o_init.c:227). They are X1's stubs; G2 fills them. They draw nothing.
- [ ] `objdescr_is` (o_init.c:352) compares a per-game look with a word. Nothing in the engine calls it yet; later milestones do.
- [ ] A pack item with no C id takes no part in the shuffle.
- [ ] Tests (`o_init_tests.rs`):
  - replay the `init_objects` step of `startup-valkyrie-01` and `startup-wizard-01`: the tape is used up exactly, and every type's description, color and material equal the probe lines;
  - `same_seed_same_looks` and `two_seeds_differ`;
  - `known_names_keep_their_look`;
  - `looks_survive_save_and_restore`.
- [ ] Goldens: may move (the shuffle's draws come before every other draw). Report the causes.
- **Report handoff:** the readers of color the engine has, if any, and whether they read `oc_color`.

### Task I2: Discoveries, starting knowledge, identify (Opus, lane `ident`, after I1)

**Ports** (card and sheet each): `discover_object`, `observe_object`, `undiscover_object`, `interesting_to_discover`, `knows_object`, `knows_class`, `fully_identify_obj`, `identify`, `set_cknown_lknown`, `count_unidentified`, `identify_pack`, `learn_unseen_invent`, `not_fully_identified`. Also the 54 `knows_object` and `knows_class` call lines of `u_init_role` and `u_init_race`, and the two `discover_object` lines of `ini_inv_use_obj`.

**Files:** `crates/nethacked-sim/src/o_init.rs`, `src/u_init/knows.rs`, `src/identify.rs`, `crates/nethacked-i18n/src/discoveries.rs`, `crates/nethacked-sim/tests/discover_tests.rs`.

- [ ] `discover_object` (o_init.c:454) keeps C's four arguments. It adds the type to its class's discoveries once. It exercises Wisdom only when the name becomes known and the hero is credited (o_init.c:483): this is F56's missing draw. `makeknown` is `discover_object` with all three flags set (hack.h:1530). The Samurai clause uses X0's `Japanese_items`. `gem_learned` is shop prices: not modelled (M5).
- [ ] `observe_object` (o_init.c:442): nothing while hallucinating; it sets `dknown` and marks the type encountered without making it known.
- [ ] Starting knowledge fills `knows_role` and `knows_race`. `knows_object` (u_init.c:575) discovers without encounter or credit; its pauper test has no engine counterpart: not modelled. `knows_class` (u_init.c:586) keeps its exclusions. Port every call line of `u_init_role` (u_init.c:637) and `u_init_race` (u_init.c:792) in C's order.
- [ ] Kit discoveries fill `discover_kit_object`: the type of a kit object that has a description and is `known` (`ini_inv_use_obj`, u_init.c:1258), and the potion of oil for an oil lamp (u_init.c:1260).
- [ ] `fully_identify_obj` (invent.c:2637) and `identify` (invent.c:2651), which prints the object with the existing `prinv`.
- [ ] `identify_pack` (invent.c:2711): the count of unidentified objects; "You have already identified %s of your possessions." (invent.c:2719); the identify-everything branch. The branch that identifies a limited number asks through a menu inside the action: return the limit and leave a `// not modelled: menu_identify (D3)` comment (Open question 1). Its traditional-style loop (`ggetobj`) is not modelled: the engine has one menu style.
- [ ] `learn_unseen_invent` (invent.c:2750) and `not_fully_identified` (objnam.c:1787).
- [ ] Tests (`discover_tests.rs`):
  - `makeknown_exercises_wisdom_once`: the first discovery of a type takes the exercise draw, the second draws nothing;
  - `observe_marks_encountered_not_known`;
  - `valkyrie_start_knowledge` and `wizard_start_knowledge`: the known types and the discovery order equal the probe lines of `startup-valkyrie-01` and `startup-wizard-01`;
  - `identify_pack_all`, and C's line when nothing is left to identify.
- [ ] Goldens: may move. Report the causes.

### Task I3: Identification by use (Opus, lane `ident`, after I2)

M3 left a `(M4)` marker wherever C learns something about an object. This task ports the call at each marker.

**Ports** (card and sheet each): `learnring`, `learnwand`, `learnscroll`, `learnscrolltyp`, `speed_up`, `skill_based_spellbook_id`; and, at each marker, the one C call it names.

**Files:**
- in `crates/nethacked-sim/src/`: `wear/{accessory,amulet,body,limbs,off,on,ring}.rs`, `wield.rs`, `wield/{quiver,swap}.rs`, `worn.rs`, `throw.rs`, `throw/{thit,breaks}.rs`, `skills/mod.rs`, `props/timeout.rs`, and the `speed_up` stub in `actions/items.rs`;
- `crates/nethacked-sim/src/identify/by_use.rs`, `crates/nethacked-sim/tests/by_use_tests.rs`;
- comment-only re-labels in `uhitm.rs` and `props/effects/tele.rs`.

- [ ] List the markers with `git grep -n 'M4)' crates/nethacked-sim/src`. For each one in your files, read the C function its `// C:` line cites, port the call and delete the marker:
  - `makeknown` (16 sites) and `learnring` (8 sites; do_wear.c:1193);
  - `set_bknown` (7 sites) and the `known` flag C sets on a worn armor (7 sites);
  - the `bknown` tests: a curse the hero knows of refuses without spending the move (the markers in `wear/on.rs`, `wear/off.rs`, `wield/quiver.rs` and `throw.rs`);
  - `learn_unseen_invent` in `wear/accessory.rs`, `dknown` in `props/timeout.rs`, `oc_tough` in `throw/thit.rs`, and the mirror's and the egg's luck in `throw/breaks.rs` (`breakobj`, dothrow.c:2480);
  - `skill_based_spellbook_id` (spell.c:864) at the two markers in `skills/mod.rs`.
- [ ] `speed_up` (potion.c:2919) replaces the stub in `actions/items.rs` (F33).
- [ ] Re-label, do not port: `erode_obj` in `throw/breaks.rs` (M6); `weaphit` and `hmon_hitmon_misc_obj` in `uhitm.rs` and `throw/thit.rs` (M5); the wand of stasis in `props/effects/tele.rs` (M7).
- [ ] Leave for wave 2: `trycall` in `wear/amulet.rs` (D2), `gem_accept` in `throw/thit.rs` (D3), and every marker in `throw/flight.rs`, `throw/up.rs`, `wield/swap.rs` (its `doaltarobj`) and `actions/burden.rs`. The markers in `wear/names.rs` belong to N2.
- [ ] Tests (`by_use_tests.rs`):
  - replay `discover-by-use`;
  - `ring_shows_itself_and_is_discovered`, and `ring_with_no_visible_effect_stays_unknown` (`learnring`'s `observed`);
  - `known_curse_refuses_without_a_move`, and the unknown curse spends the move and becomes known;
  - `speed_up_lasts`.
- [ ] Goldens: may move (the exercise draw of a first discovery). Report the causes.
- **Report handoff:** every marker left, with its file, line and owner.

### Task N1: `xname` (Opus, lane `names`)

**Ports** (card and sheet each): `xname_flags`, `xname`, `obj_typename`, `simple_typename`, `safe_typename`, `obj_is_pname`, `xcalled`, `the_unique_obj`, `the_unique_pm`, `Japanese_item_name`, `fruitname`, `fruit_from_indx`.

**Files:** `crates/nethacked-sim/src/objnam.rs`, `src/objnam/{view,xname}.rs`, `crates/nethacked-i18n/src/objnam/{mod,view,xname}.rs`, `crates/nethacked-sim/tests/objnam_tests.rs`, `crates/nethacked-i18n/tests/objnam.rs`.

**Interfaces produced:**
- `nethacked_i18n::objnam::ObjView`: plain data, everything `xname_flags` and `doname_base` read of an object, its type and the hero.
- `nethacked_i18n::objnam::xname(&ObjView, Locale) -> String`.
- `SimulationWorld::obj_view(&self, ItemId) -> ObjView`.
- `SimulationWorld::xname(&mut self, ItemId) -> String`: observes, then names, as C.
- `SimulationWorld::xname_seen(&self, ItemId) -> String`: the same text, storing nothing, for a caller that holds `&self`.

- [ ] **The split.** The sim collects the view; `nethacked-i18n` renders it. English follows `xname_flags` (objnam.c:581) branch by branch. Ukrainian reads the same view.
- [ ] **Naming changes knowledge, as C.** Unless blind or naming from a distance, `xname_flags` calls `observe_object` (objnam.c:628), and a Cleric learns the BUC (objnam.c:630). `xname` does both through X1's stub; `xname_seen` computes the text C would give after observing.
- [ ] `iflags.override_ID` (`xname_flags`, objnam.c:632) is a flag of the view, set by the end-of-game disclosure and by `stage`. It is not a player option.
- [ ] Every class case of the switch (`xname_flags`, objnam.c:671). The look comes from `oc_descr`, the user's type name from `oc_uname`. "pair of" for lenses (objnam.c:695) and for boots and gloves (objnam.c:725) closes F58; "set of" for dragon scales (objnam.c:722); "labeled" (objnam.c:864); "named" (objnam.c:999).
- [ ] **Plural.** `xname_flags` pluralizes with `makeplural` when the quantity is not 1. Call today's `nethacked_i18n::makeplural`; E2 replaces its body behind the same signature. Mark a test that needs an irregular plural as ignored with the reason `grammar` and list it in the report; F1 turns it on.
- [ ] `obj_typename` (objnam.c:201) and `simple_typename` (objnam.c:298) for the discoveries list and the type-name prompts of wave 2.
- [ ] The engine has no fruit option: `fruitname` gives C's default fruit.
- [ ] Tests:
  - `objnam.rs` (i18n), a table with one row per class case and knowledge state: unseen, seen and unknown, called, known; a unique; a Samurai's names;
  - `objnam_tests.rs`: `unknown_ring_shows_its_look` after a shuffle set through X1's setters; `pair_of_boots`; `called_type_shows_the_users_name`; `cleric_learns_buc_by_naming`.
- [ ] Goldens: may move. Report the causes.
- **Report handoff:** the fields of `ObjView`, for N2, N3 and E3. The Forms batch starts from this task's commit.

### Task N2: `doname`, garment names, the old copies (Opus, lane `names`, after N1)

**Ports** (card and sheet each): `doname_base`, `doname`, `doname_with_price`, `doname_vague_quan`, `Doname2`, `add_erosion_words`, `erosion_matters`, `armor_simple_name`, `suit_simple_name`, `cloak_simple_name`, `helm_simple_name`, `gloves_simple_name`, `boots_simple_name`, `shield_simple_name`, `shirt_simple_name`.

**Files:** `crates/nethacked-sim/src/objnam/doname.rs`, `src/wear/names.rs`, `src/wield/names.rs`, `crates/nethacked-i18n/src/objnam/doname.rs`, `crates/nethacked-i18n/src/weapons/objnam.rs`, and N1's two test files.

**Interfaces produced:**
- `nethacked_i18n::objnam::doname(&ObjView, Locale) -> String`.
- `SimulationWorld::doname(&mut self, ItemId) -> String` and `doname_seen(&self, ItemId) -> String`.

- [ ] The prefix order is `doname_base`'s (objnam.c:1223): the quantity, "some" or the article (objnam.c:1287); "empty" (objnam.c:1316); the BUC word (objnam.c:1325-1348); "trapped" (objnam.c:1357); the lock state (objnam.c:1363-1367); "greased" (objnam.c:1371); then, by class, "poisoned", the erosion words (objnam.c:1421), the enchantment when `known` (objnam.c:1423) and a wand's charges (objnam.c:1486); a container's item count (objnam.c:1379).
- [ ] `flags.implicit_uncursed` (`doname_base`, objnam.c:1328) is on, C's default. The engine has no option for it.
- [ ] `add_erosion_words` (objnam.c:1143): both erosion kinds and the proof word, each only when C shows it.
- [ ] The worn and wielded phrases M3 wrote in `worn_phrase_en` and `worn_phrase_uk` move in unchanged.
- [ ] Articles use today's `nethacked_i18n::an`; E1 replaces its body. The same `grammar` rule as N1 for tests.
- [ ] Not modelled: the price and unpaid marks (`doname_base`, objnam.c:1654; M5); lit and leash marks (M7); a partly eaten mark is rendered from `oeaten`, which nothing sets yet (M7).
- [ ] The garment names test `dknown`, then read the known name or the per-game look, as C (`gloves_simple_name`, objnam.c:5532). This removes the two look markers in `wear/names.rs`.
- [ ] **The old copies become calls.** `xname`, `an_xname`, `the_xname`, `doname` and `prinv_worn` in `wear/names.rs`, `obj_name` and `prinv` in `wield/names.rs`, and `xname`, `doname` and `prinv` in `i18n/src/weapons/objnam.rs` keep their signatures and call the one implementation. `otense`, `yname2` and `yobjnam2` stay as they are (F1).
- [ ] Tests:
  - a table row per prefix and per class tail in `objnam.rs`;
  - replay `names-pack`: every line of the `i` menu and, with `override_ID`, of the `^I` menu;
  - `uncursed_only_where_c_shows_it`: the cases of the `implicit_uncursed` test;
  - `enchantment_hidden_until_known`, `wand_charges_when_known`, `rusty_and_very_corroded`.
- [ ] Goldens: may move. Report the causes.
- **Report handoff:** every caller still on a `_seen` form, with file and line, for wave 2.

### Task E1: Articles and verbs (Opus, lane `grammar`)

**Ports** (card and sheet each): `just_an`, `an`, `An`, `the`, `The`, `otense`, `vtense`.

**Files:** `crates/nethacked-i18n/src/grammar/`, the body of `an` in `crates/nethacked-i18n/src/lib.rs`, `crates/nethacked-i18n/tests/grammar.rs`.

- [ ] Pure text functions over X0's word lists, English only. `an` in `lib.rs` keeps its signature and calls the port.
- [ ] `just_an` (objnam.c:2109) with every exception C lists. The definite article likewise: C's `the`, whose comment names `type_is_pname` (objnam.c:2171).
- [ ] `vtense` (objnam.c:2563) with `special_subjs`; `otense` (objnam.c:2531) takes the plural flag instead of the object.
- [ ] Tests (`grammar.rs`): every `an` row of `tests/oracle/grammar/cases.jsonl`, none skipped; a `the` and a `vtense` case for each branch of their sheets.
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
- [ ] `distant_name` (objnam.c:347) names without observing; `killer_xname` (objnam.c:1942) names the object as fully identified, for the death text; `minimal_xname` (objnam.c:1038) and `short_oname` (objnam.c:2009) for prompts.
- [ ] Not ported: `mimic_obj_name` (M5); `fruit_from_name` and `reorder_fruit` (the fruit option, M8).
- [ ] Tests: `corpse_names_its_monster`, `distant_name_does_not_observe`, `killer_name_hides_nothing_c_shows`, `short_name_fits_the_limit`.
- [ ] Goldens: may move. Report the causes.

### Task E3: Object forms (Opus, lane `grammar`, after N3)

**Ports** (card and sheet each): `aobjnam`, `yobjnam`, `Yobjnam2`, `Tobjnam`, `yname`, `Yname2`, `ysimple_name`, `Ysimple_name2`, `simpleonames`, `ansimpleoname`, `thesimpleoname`, `actualoname`, `bare_artifactname`, `singular`, `safe_qbuf`.

**Files:** `crates/nethacked-i18n/src/objnam/forms.rs`, `crates/nethacked-sim/src/objnam/forms.rs`, `crates/nethacked-sim/tests/objnam_forms_tests.rs`.

- [ ] Each wraps N1's and N3's names with E1's and E2's grammar, as C: `aobjnam` (objnam.c:2244), `yname` (objnam.c:2359), `simpleonames` (objnam.c:2428), `safe_qbuf` (objnam.c:5624).
- [ ] `yname` says "your" for what the hero carries. The shopkeeper's and a monster's possessive are not modelled (M5).
- [ ] Do not edit `i18n/src/weapons/objnam.rs`: F1 points its `yname2` and `yobjnam2` here.
- [ ] Tests: `aobjnam_counts_and_agrees`, `yname_of_a_carried_stack`, `simple_names_use_no_hidden_knowledge`, `safe_qbuf_shortens_in_cs_order`; replay `names-events`.
- [ ] Goldens: may move. Report the causes.

### Task G1: `mksobj` (Opus, lane `mkobj`)

**Ports** (card and sheet each): `mksobj`, `mksobj_init`, `next_ident`, `nextoid`, `mkobj_erosions`, `may_generate_eroded`, `unknow_object`, `clear_dknown`.

**Files:** `crates/nethacked-sim/src/mkobj.rs`, `src/mkobj/`, the id draw in `src/wield/split.rs`, the revival record's id draw in `crates/nethacked-data/src/ruleset.rs`, `crates/nethacked-sim/tests/mksobj_tests.rs`.

**Interfaces produced:**
- `SimulationWorld::mksobj(&mut self, otyp: ItemKindId, init: bool, artif: bool) -> ItemRecord`: a free object, as C's; the caller places it.
- `SimulationWorld::next_ident(&mut self) -> u32`.

- [ ] **Order is C's** (`mksobj`, mkobj.c:1179): the id from `next_ident` (mkobj.c:1187) before any roll; `unknow_object` (mkobj.c:1192); `mksobj_init` when `init`; the tail for corpses, statues, figurines and eggs; a unique type becomes its artifact (mkobj.c:1255); the weight last (mkobj.c:1257).
- [ ] `next_ident` (mkobj.c:509) returns the counter, then adds `rnd(2)` (mkobj.c:521). The bare draw in `wield/split.rs` and the revival record's draw now call it. Monsters' ids stay as they are (M5).
- [ ] `mksobj_init` (mkobj.c:869) is a dispatcher with one handler per class, each from its skeleton: weapons (mkobj.c:876), food (mkobj.c:895) with the second-item roll (mkobj.c:970-972; F25), gems, tools, amulets, potions, scrolls, spellbooks, armor, wands, rings and rocks. It ends with `mkobj_erosions` (mkobj.c:1172). A container calls `mkbox_cnts` (mkobj.c:1021), which is G2's: leave a stub until then.
- [ ] `mkobj_erosions` (mkobj.c:196) with `may_generate_eroded` (mkobj.c:177): both erosion kinds, proofing and grease.
- [ ] `unknow_object` (mkobj.c:854) and `clear_dknown` (mkobj.c:835), with X0's `dknowns`.
- [ ] **What stays in the data crate.** The corpse, egg and figurine timers (`attach_generated_item`), the monster choice (`rndmonst_adj`) and artifact creation (`make_existing_artifact`) are kept and called. `initialize_supported_fields` and `ItemInitProfile` are not on the new path. Compare each kept piece with its sheet; the report lists kept and replaced.
- [ ] A pack item with no C id is initialized by its class's handler.
- [ ] Not modelled: globs (M7).
- [ ] Tests (`mksobj_tests.rs`):
  - replay `mksobj-all-01` to `-03`: for each type the tape is used up exactly, and quantity, enchantment, BUC, erosion, proofing, poison, grease, `known` and `dknown` equal the probe line. A type that needs a system the engine lacks is listed in the report, never skipped silently;
  - `id_is_drawn_before_init`;
  - `food_pair_one_time_in_six`.
- [ ] Goldens: may move. Report the causes.

### Task G2: `mkobj`, containers, BUC, weight (Opus, lane `mkobj`, after G1)

**Ports** (card and sheet each): `mkobj`, `mkbox_cnts`, `rnd_class`, `mkobj_at`, `mksobj_at`, `rndmonnum`, `rndmonnum_adj`, `set_corpsenm`, `bless`, `unbless`, `curse`, `uncurse`, `blessorcurse`, `bcsign`, `weight`, `container_weight`, `add_to_container`, `mkgold`, `fixup_oil`, `mkcorpstat`, `mk_named_object`, `assign_candy_wrapper`, `can_be_hatched`, `set_tin_variety`, `tin_variety`, `setgemprobs`, `init_oclass_probs`, `oinit`.

**Files:** `crates/nethacked-sim/src/mkobj/`, `crates/nethacked-sim/tests/mkobj_tests.rs`.

**Interfaces produced:**
- `SimulationWorld::mkobj(&mut self, oclass: Option<ItemClass>, artif: bool) -> ItemRecord`.
- `SimulationWorld::weight(&self, &ItemRecord) -> u32`.

- [ ] `mkobj` (mkobj.c:270): the class by `rnd(100)` over `mkobjprobs`, or the Gehennom and Rogue tables (mkobj.c:280); the type by a draw on the class total, walking `oc_prob` (mkobj.c:289) through X1's accessors.
- [ ] `setgemprobs` (o_init.c:54), `init_oclass_probs` (o_init.c:240) and `oinit` (o_init.c:369) fill X1's stubs. They are here because `mkobj` is their reader.
- [ ] `mkbox_cnts` (mkobj.c:304): the count by box type and `rn2(n + 1)` (mkobj.c:338); `boxiprobs` (mkobj.c:354); gold (mkobj.c:362); the empty sack of the first move (mkobj.c:324); the ice box's corpses; the bag of holding's exclusions.
- [ ] `blessorcurse` (mkobj.c:1841), `bless` (mkobj.c:1745) and `curse` (mkobj.c:1783) with the side effects their sheets list.
- [ ] `weight` (mkobj.c:1888): containers, corpses, gold and stacks. Every weight set at creation comes from it.
- [ ] `rndmonnum` reuses the data crate's `rndmonst_adj`.
- [ ] Tests (`mkobj_tests.rs`):
  - replay `mkobj-random-01` to `-03`, with the gem probabilities of the trace's level: the class and type of every object;
  - replay `mkbox-contents`: counts and contents, recursively;
  - `gem_probabilities_follow_depth`; `weight_of_a_stack_and_a_full_box`.
- [ ] Goldens: may move. Report the causes.

### Task G3: The kit and room loot (Opus, lane `mkobj`, after G2)

**Ports** (card and sheet each): `ini_inv`, `ini_inv_mkobj_filter`, `ini_inv_obj_substitution`, `ini_inv_adjust_obj`, `trquan`.

**Files:** `crates/nethacked-sim/src/u_init.rs` (split it if it passes the cap), `crates/nethacked-sim/src/actions/stairs.rs`, `crates/nethacked-sim/src/object_timers.rs`, `crates/nethacked-sim/tests/kit_tests.rs`.

- [ ] `ini_inv` (u_init.c:1301) makes a named kit item with `mksobj` and a class-only one with `mkobj`, under C's retry filter (`ini_inv_mkobj_filter`, u_init.c:1118). The `Wizard` kit has such entries (u_init.c:167).
- [ ] `ini_inv_adjust_obj` (u_init.c:1208) sets what C sets: `known` for types that use it; `dknown`, `bknown` and `rknown`; for containers `cknown` and `lknown`, and no trap; not cursed; the quantity; a ring's enchantment; the weight.
- [ ] **Kit ids and F26.** C makes the kit after the level (`newgame`, allmain.c:807 and allmain.c:816), which contradicts F26 as written. Compare each kit object's `o_id` with the trace, starting the counter from the step mark's `ident`. Report whether F26 is closed or a real difference remains.
- [ ] Room loot: `roll_room_object` and its callers in `actions/stairs.rs` call `mkobj`. The data crate's `mkobj_kind` and `initialize_supported_fields` lose their sim callers (Z1 deletes them).
- [ ] Leave X1's stub calls in `u_init.rs` as they are.
- [ ] Tests (`kit_tests.rs`):
  - replay the kit steps of every `startup-valkyrie` and `startup-wizard` trace: the tape is used up exactly, and each pack object's fields equal the probe lines;
  - `valkyrie_with_two_food_rations`, on the run that has them (F25);
  - `room_loot_goes_through_mkobj`.
- [ ] Goldens: may move. Report the causes.

### Task F1: Gate 1 fixtures and cross-lane tests (Sonnet, main checkout, at gate 1)

F1 runs after gate 1's merges. It ports nothing.

**Files:** test files of any crate, `crates/nethacked-i18n/src/weapons/objnam.rs`, `crates/nethacked-sim/tests/m4_gate1.rs`.

- [ ] Point the old `otense`, `yname2` and `yobjnam2` in `i18n/src/weapons/objnam.rs` at E1's and E3's functions.
- [ ] Turn on every test ignored with the reason `grammar`. Each must pass.
- [ ] Fix the tests that fail only because a name changed. A test of a mechanic gets `discover_all()`. A test of naming, identification or generation, and a trace replay, is never given it: report it as failing.
- [ ] Cross-lane tests (`m4_gate1.rs`):
  - `xname_of_an_unseen_object_marks_it_seen`;
  - the steps of `startup-valkyrie-01` replay in one world, in order;
  - `names-pack` replays with nothing ignored.
- [ ] Expected size: about 30 test files (today 94 lines in 26 sim test files and 8 lines in 4 agent test files name a magic item kind). If more than twice that need a change, stop and report: the staging rule is reviewed before the gate goes on.
- **Report:** every test changed and by which rule; every test still failing. Each failing test becomes a repair task.

## Later waves

Scope, size and dependencies only. The orchestrator creates the worktrees `stacks`, `wish` and `invent` at gate 1. P2 writes wave 2's full tasks while wave 1 runs, against X1's merged code, and folds in wave 1's handoffs and gate 1's review at the gate. P3 does the same for wave 3. Both are Fable agents (description `M4 plan wave <n> tasks`), and `scripts/check-plan-refs.py` must pass on what they write.

**X2: seams for wave 2** (Sonnet, lane `sim`, right after gate 1). It adds the pending-question state and its reply action (Open question 1), moves `handle_wish` out of `actions/items.rs` into its own file, and creates the empty modules of wave 2. No golden moves.

**Wave 2 (Opus).** Shared files to keep apart: `throw/flight.rs` (K1 only), `actions/inventory.rs` and `actions/burden.rs` (Stacks only), `actions/items.rs` (Lists only).

| Task | Scope | Ports (C lines) | Needs |
|---|---|---|---|
| K1 | Merging and letters: stacks merge and split, C's inventory letters, a full pack | `mergable`, `merged`, `addinv` and its parts, `hold_another_object`, `assigninvlet`, `splitobj`, `unsplitobj`, `freeinv`, `useup` (852) | G1's `next_ident` |
| K2 | Pickup by count with C's texts (F52) | `carry_count`, `lift_object`, `pickup_object`, `pick_obj`, `pickup_prinv`, `delta_cwt` (403) | K1 |
| K3 | `pickup` with a list of picks and counts | `pickup` (239) | K2 |
| Q1 | The wish parser's phases | `readobjnam_init`, `readobjnam_preparse`, `readobjnam_parse_charges`, `readobjnam_postparse1` to `readobjnam_postparse3`, `wishymatch`, `rnd_otyp_by_wpnskill`, `rnd_otyp_by_namedesc`, `shiny_obj` (1,151) | N1's type names, E2 |
| Q2 | One wish entry for the wand, the djinni and the text action; quantity and enchantment caps tested from the sheet; the object goes into the pack and merges | `readobjnam`, `makewish` (600) | Q1, K1's commit, X2 |
| D1 | The two discoveries lists, their sort orders and lines | `dodiscovered`, `doclassdisco`, `choose_disco_sort`, `disco_typename` and the sort helpers (541) | N1 |
| D2 | Naming an object, calling a type or a floor object, renaming from the list | `docall`, `docall_xname`, `do_oname`, `oname`, `objtyp_is_callable`, `namefloorobj`, `rename_disco`, `trycall` (400) | D1, X2 |
| D3 | The scroll of identify with its menu; objects on an altar; gems thrown to a unicorn | `seffect_identify`, `menu_identify`, `doaltarobj`, `gem_accept` (183) | I2, X2 |
| V1 | The inventory by class with C's letters and lines; one `prinv` (T13) | `display_pickinv`, `display_inventory`, `xprname`, `prinv`, `let_to_name`, `display_used_invlets` (557) | K1's commit, N2 |
| V2 | `#adjust` | `doorganize`, `doorganize_core`, `adjust_split` (301) | V1 |

**Wave 3.**

| Task | Model | Scope | Needs |
|---|---|---|---|
| A1 | Opus | What C decides in `I`, `C` and `#name`: `dotypeinv`, `this_type_only`, `docallcmd`, `name_ok`, `call_ok`, `name_from_player` (390 C lines); the class question of the `` ` `` list | D1, D2, V1 |
| A2 | Opus | What C decides in pickup, drop by count, `#adjust`, the wish prompt and the identify menu: `query_objlist`, `query_category` and their class helpers, `adjust_ok` (645 C lines); `bknown` in the existing filters | K3, V2, Q2, D3 |
| A3 | Sonnet | Wiring: `inventory()` and the GraphQL fields built from the engine's lines; menu headings; fixtures; the old naming copy in `crates/nethacked-agent/src/naming.rs` becomes calls | A2 |
| T1 · W1 | Sonnet | Draw the lists, menus and prompts; page a long menu; `\` in the terminal (Open question 3). Live checks stage each identification state with `stage` (an unknown look, a known BUC, known charges, a stack), never a scratch save | A3 |
| Y1 | Sonnet | Ukrainian words for the 255 looks and the kit names of F30 (Open question 2) | gate 2 |
| Z1 | Sonnet | Delete what nothing calls: the data crate's generator and `ItemInitProfile`, the old `parse_wish`, the unused lattice in `crates/nethacked-core/src/identification.rs` (Open question 5) | A3 |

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

### Task Cw: Gate chore (Haiku, main checkout, at each gate)

The orchestrator gives you the wave's `rows:` lines.

- [ ] **Step 1.** Apply them to `docs/parity/*.md`; change only status cells and notes, and keep evidence columns to code names. Write a status cell exactly as `✅ PRESENT` or `🟡 PARTIAL`. A row is `✅ PRESENT` when the engine reports it done and, for a row a player sees, both frontends report it done.
- [ ] **Step 2.** Regenerate: `python3 scripts/extract/c_logic.py --join`, `python3 scripts/parity-summary.py`, `python3 scripts/behaviour-coverage.py`, `python3 scripts/plan/call_clusters.py`.
- [ ] **Step 3.** `git add docs/parity data/nethack-5.0/logic-index.json`.
- [ ] **Step 4.** Each of those four with `--check`, and `bash scripts/check-doc-links.sh`, pass.
- [ ] **Step 5.** If anything is staged, commit as `docs: parity rows after gate <n>`; otherwise report "nothing to commit". Report the new row totals in one line.

### Task R: Final pass and pull request (orchestrator)

1. One short find-then-refute pass on Fable over `git diff main...feat/m4`, for what no gate review could see: an interaction between two gates' code, and any `(M4)` marker left in `crates/`. Save it to `~/.cache/nethacked-m4/reports/R.json`. Repairs as in *Gate review*.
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

## Open questions for the owner

The spec states each in full. Until the owner answers, the plan applies the recommendation; none blocks waves 0 and 1.

1. **Questions asked inside an action** (the identify menu, the wish's second try). Build one pending-question state in M4, or keep M4 to questions asked before the action and move the scroll of identify to M7. *Applied:* build it (X2, D3, Q2).
2. **Ukrainian for the 255 looks.** Translate in M4, or show English looks for now. *Applied:* translate (Y1).
3. **The terminal's `\` key.** Give it to C's discoveries list and keep `L` for the language, or keep both and reach discoveries as `#known`. *Applied:* give it to C (T1).
4. **Naming monsters** (142 C lines). M5, or M4. *Applied:* M5.
5. **The old generator and the pack key `initialization`.** Delete the generator and ignore the key, or keep the key as an override. *Applied:* delete and ignore (Z1).
