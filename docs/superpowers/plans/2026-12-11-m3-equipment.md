# M3 Equipment Implementation Plan

> **For agentic workers:** this plan is run by the *Run protocol* below. One
> orchestrator dispatches the lane agents, and one review runs at the end. Do not
> wrap tasks in a per-task review loop. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Deliver roadmap milestone M3 (equipment) on C's property model, with
every ported mechanic checked against the C source and, where C can be recorded,
against oracle traces.

**Architecture:**
- **First slice.** X0 generates every C table M3 needs, adds every new `ActionAst` variant with "not yet" stubs, and moves the code both engine lanes would touch behind accessors and per-module functions.
- **Two engine lanes**, working in disjoint files after X0:
  - `sim` builds the property model, the worn state, wear and take off, and the property effects.
  - `weapons` builds skills, wielding, the hero's melee and throwing.
- **Agent lane.** It gives each command C's `getobj` callback, prompts, questions and menus.
- **Frontends.** They only draw.

**Tech stack:** Rust workspace (cargo), Python 3 standard library, the C oracle kit (`scripts/oracle/`, local only), wasm-pack, browser ES modules.

**Spec:** [`docs/superpowers/specs/2026-12-11-m3-equipment-design.md`](../specs/2026-12-11-m3-equipment-design.md). Its *Owner decisions* section holds the owner's answers this plan applies.
**Worker rules:** [`docs/workflow.md`](../../workflow.md).

## Global Constraints

**Branches and C source:**
- The milestone branch is `feat/m3`, cut from `main` at `c95fea1`.
- Lanes work in `.worktrees/<lane>` on `lane/<lane>`.
- `$NETHACK_SRC` is the absolute path of `NetHack-5.0.0/` in the main checkout. It is read-only, not in the repo and never committed. Every worktree has a symlink `NetHack-5.0.0` to it.
- Only the oracle kit builds or runs C. Product code and CI never do.

**Models:**
- X0, S1–S6, K1–K3, A0–A2 and O2 run on Opus.
- The terminal and browser slices, tool slices (T-C, T-S, T-M and later ones), the golden-conflict agent and V's save check run on Sonnet. Mechanical work split out of an engine card (moving readers to new accessors, updating test fixture values, compile fixes after a merge) also runs on Sonnet; Opus is for porting C.
- Cw runs on Haiku.
- The review runs on Fable, as a find-then-refute Workflow.
- Repair and CI-fix agents use the model of the slice they fix.

**Reading C:**
- Read C through the logic map first:
  1. `python3 scripts/extract/c_logic.py --card <command or function>` (only mechanics functions have a card; the card says so otherwise);
  2. then `--sheet <function>` for every function you port;
  3. `sed` on a C file only for what a sheet leaves out.
- Your report lists the functions you carded and sheeted.
- Never write a C message or prompt from memory. Copy messages from `data/nethack-5.0/logic-messages.tsv` (`grep -P '\t<function>\t'`). The TSV has no prompts (`yn_function`, `ynq`, `getobj`), no menu rows and no `nomovemsg` strings: copy those with `sed` from the C line that the sheet's `ASK` or `SET gn.nomovemsg` row names, or from a trace (traces are recorded in wizard mode; do not copy wizard-only text). Your report lists the lookups and the C lines.
- Where a trace in `tests/oracle/traces/` covers your code, replay it. For a new dice use, check it against `tests/oracle/dice/` where the draw is covered.

**Lane ownership:**
- `oracle`: `scripts/oracle/`, `tests/oracle/`.
- `sim`:
  - `crates/nethacked-{core,data,types,dungeon,arena}` (except `core/src/skills.rs` and the skill types `SkillClass` and `SkillTree` in `types/src/lib.rs`);
  - in `crates/nethacked-sim`, everything except the files `weapons` owns; `combat.rs` and all of `actions/` stay with `sim`;
  - `data/`, `scripts/extract/`, `Cargo.lock`;
  - `crates/nethacked-i18n/src/hero.rs` and the new `crates/nethacked-i18n/src/equipment.rs`.
- `weapons`:
  - `crates/nethacked-core/src/skills.rs` and the skill types `SkillClass` and `SkillTree` in `crates/nethacked-types/src/lib.rs`;
  - the sim files X0 creates for it, `src/skills/`, `src/wield.rs`, `src/throw.rs` and `src/uhitm.rs`, the new `src/weapon.rs`, and their tests;
  - `crates/nethacked-i18n/src/weapons.rs`.
- `agent`: `crates/nethacked-agent` and the rest of `crates/nethacked-i18n`.
- `terminal`: `crates/nethacked-tui`.
- `browser`: `crates/nethacked-wasm`, `web/play`, `web/js`, `web/index.html`, `scripts/build-cf.sh`.
- Chores (main checkout): `docs/`.
- `crates/nethacked-agent/tests/golden_determinism.rs`: either engine lane may update the expected values. See *Golden conflicts*.
- `crates/nethacked-py` and `crates/nethacked-pack` belong to no lane. A change that breaks them is a bug of the slice that made it.

**One-time grants.** A slice edits another lane's file only here:
- X0, which runs before any other engine or agent slice: the files its card lists.
- X1: the role kit field in `crates/nethacked-agent/src/graphql.rs` (it reads `role_kit`), and in any crate's tests only the assertions that pin the old kit, the old starting gold or the old starting skills (values only; list each in the report).
- S1: the hero-side `intrinsics` readers and writers in `crates/nethacked-agent` (`src/here.rs`, `src/status.rs`, `src/bin/demo.rs` and the tests that set them). A0 does not touch these files.
- S2: the readers and writers of `wielded_item`, `quivered_item` and `equipment` in `crates/nethacked-agent` and `crates/nethacked-py`, while the agent lane waits for S4.
- The `weapons` repair agent in Task R: the old skill helpers in `nethacked-data` and `nethacked-pack`.

**API rules:**
- After X0, no slice adds an `ActionAst` variant or a C extraction. A slice that needs one stops and reports.
- The engine lanes only add public API. A change that would break another lane's caller stops and reports, unless a one-time grant covers it.
- After X0, `weapons` code reads and sets worn things only through the accessors in `worn.rs` (`uwep()`, `uquiver()`, their setters, and S2's), and no slice edits the arms X0 routed in `actions/mod.rs`.
- New `Command`, `PromptKind` and `Reply` variants are added in A0 only. A0 may add the minimal match arms in the terminal and wasm crates that keep them compiling.
- MCP, JSON-RPC, GraphQL and wasm `step` keep working and take the new action names.

**Goldens** (`golden_determinism.rs`):
- They may change in S1, S2, S3, S4, S5, S6, K1, K2 and K3.
- Such a slice updates the expected values in its commit. Its report lists each family's old value, its new value and the cause, checked by reverting the change locally.
- Anywhere else, a changed fingerprint is a bug to report.

**Game text:**
- All game text comes from the engine, in English and Ukrainian.
- `sim` strings go in `i18n/src/equipment.rs` (or `hero.rs` for hero-side lines). `weapons` strings go in `i18n/src/weapons.rs`. Both are `impl Messages` functions. Frontends hold no game text and no rules.

**Code rules:**
- Tables are never typed by hand (`scripts/check-no-static-tables.sh`). Production code outside `nethacked-data` and `nethacked-core` reads item data through the Ruleset.
- Code shape: a new or changed function is at most 60 lines, and a new or changed product file at most 500. A touched file over the cap ends no longer than it started. Splits go in their own `split: ...` commit. A function moved whole keeps its name, so the check compares it with its old self. Run `python3 scripts/check-code-shape.py --base origin/main` before committing.
- Saves need no backward compatibility during development (owner, 2026-12-11). A save from an older build is refused by the existing version check. No slice writes save migrations or old-save tests.
- New code cites C at function level: `// C: do_wear.c Ring_on`.
- Python scripts use the standard library only.

**Skeletons (from wave 1 on, and for S1).** Before porting a C function, generate its skeleton with `python3 scripts/plan/sheet_skeleton.py <function>`, for every C function the card names and every callee the slice ports, and start the Rust from it. Every draw, branch and message in the skeleton either stays, in C's order, or becomes a `// not modelled: <what> (<milestone>)` comment. The report lists the not-modelled lines. Measured on 8 ports, the skeleton fixes about half of a port's lines and states every branch, draw and text the hand ports had dropped (`scripts/plan/SKELETON.md`).

**Checks.** A lane slice, before it reports, runs `cargo fmt --all --check`, then
`cargo clippy -p <crate> --all-targets --locked -- -D warnings` and the tests of each
crate it touched (`--test <file>` or a name filter), then the doc checks in item 5.
A command that may run longer than five minutes runs with `run_in_background`.
The orchestrator runs CI's whole list at every gate:
1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets --locked -- -D warnings`
3. `cargo test --workspace --exclude nethacked-py --locked`
4. `cargo build -p nethacked-wasm --target wasm32-unknown-unknown --locked`
5. These doc checks:
   - `C_LOGIC_NO_CLANG=1 python3 scripts/tests/test_c_logic.py`
   - `bash scripts/check-doc-links.sh`
   - `bash scripts/check-no-static-tables.sh`
   - `python3 scripts/behaviour-coverage.py --check`
   - `python3 scripts/check-code-shape.py --base origin/main`
   - `python3 scripts/extract/c_logic.py --check` (regenerate with `--join`)
   - `python3 scripts/extract/c_tables.py --check`
   - `python3 scripts/extract/gen_rust.py --check`
   - `python3 scripts/parity-summary.py --check`
   - `python3 scripts/tests/test_code_shape.py`

**Commits:** subjects start with `feat:`, `fix:`, `split:`, `test:` or `docs:` and end with the attribution lines your harness gives you.

## Batching (owner request, 2026-12-11)

The rest of M3 runs in big batches, not slice by slice. One agent runs two cards in a row and commits after each card, so a run that is cut off resumes from the last commit. Inside a batch, a card ends with its own crates' tests (for example `cargo test -p nethacked-sim --locked`), `cargo fmt` and `cargo clippy` on those crates, and a commit; the whole local check (every crate, wasm, every doc check, goldens) runs once, at the end of the batch.

| Batch | Lane | Cards | Starts |
|---|---|---|---|
| Wear | `sim` | S3, then S4 | after S2 is merged |
| Effects | `effects` (new) | S5, then S6 | after S2 is merged; does not need S4: tests set worn properties through S2's `setworn` |
| Weapons | `weapons` | K2, then K3 | after S2 is merged |
| Commands | `agent` | A1, then A2 | after the three batches above are merged (gate 1) |
| Terminal | `terminal` | T1, then T2 | after Commands |
| Browser | `browser` | W1, then W2 | after Commands |

- Gate 1 follows the three engine batches; gate 2 follows Commands, Terminal and Browser; then R and V.
- Shared files: Wear and Effects both add texts to `i18n/src/equipment.rs` (each in its own block at the end; the orchestrator joins them) and both touch `actions/stairs.rs` (Wear only `dodown`, Effects only `doup`).
- From M4 on, a milestone is planned as batches of call-graph clusters (`docs/parity/call-clusters.md`), and each batch starts from generated skeletons with C expressions already mapped to the engine (a new map file, task T-M).

### Engine map before each batch (after the gate 1 metrics, 2026-12-11)

Measured: in the first three batches the Opus agents made 2, 0 and 0 calls to the code graph. They found their way with grep and Read, which took about a third of their time, the same as single slices. Two causes:
- The graph tools are deferred, so an agent has to load them with ToolSearch first, while grep is always at hand.
- The batch prompts were contradictory: they said to `git grep '// C:'` first and to ask the graph "before you grep".

From the Commands batch on:
1. **Scout (Sonnet, about 5 minutes).** Before an Opus batch starts, a Sonnet agent writes `~/.cache/nethacked-m3/maps/<batch>.md`. For every C function, field and macro the batch's cards name, it gives:
   - the engine file:line and symbol that holds it, or "none";
   - the callers to change.

   It finds these through the graph (`search_graph`, `trace_path`, `get_code_snippet`) and `// C:` citations, and checks each line against the merged code.
2. **The Opus prompt starts from the map.** It names the map file and says to edit at those places, and to use grep or the graph only for what the map lacks. Its first tool call loads the graph tools: `ToolSearch select:mcp__codebase-memory-mcp__search_graph,mcp__codebase-memory-mcp__trace_path,mcp__codebase-memory-mcp__get_code_snippet`.
3. **Each gate checks.** At each gate, `python3 scripts/plan/pipeline_metrics.py <subagents dir> --match "M3 batch"` reports graph calls and time to the first `.rs` edit per agent. Targets: first edit under 5 minutes, finding the way under 20% of the time.

## Review Focus

Inputs the spec implies and a person will hit. Each has a test in the task in brackets.

1. **Taking off under a cloak.** Taking off body armor while a cloak is worn is refused with C's text and no time passes. Putting on a third ring is refused with C's "There are no more ring-fingers to fill." (`accessory_or_armor_on`, do_wear.c:2259) and no time passes. [S3, S4]
2. **Cursed items.** A cursed ring of teleportation cannot be removed. A cursed two-hander welds. `x` and `w -` refuse with `weldmsg`'s text ("Your two-handed sword is welded to your hands!") and take no time. `X` refuses with `can_twoweapon`'s text instead, and takes no time: "Your left hand is empty." with no secondary weapon, or "<Your weapon> isn't one-handed." with one. [S4, K2]
3. **Saving in the middle of something.** A game saved while plate mail is half on, or while strangled, restores to the same state and plays on exactly as if never saved. [S3, S4]
4. **Throwing more than the stack holds.** `t` with a count prefix larger than the stack: the volley is capped by the stack and the prefix. A count typed with the item is refused except for gold. A stack of one, or the wielded weapon, is thrown with no extra question; a welded weapon is refused. Nothing is duplicated or lost. [K3, A2]
5. **Dying while levitating or strangling.** Death from strangulation, or a cursed ring of levitation that comes off once uncursed, ends or lands as C does, and the end flow runs once. [S4, A1]

---

## Run protocol (orchestrator)

You read this plan, `docs/status.md`, worker reports and CI results. You never read code or diffs.

**Tick.** Each time you wake (start, an agent's completion notice, a CI result, a restart), make one pass, then end the turn:
1. Read `docs/status.md`. If a gate is in progress, continue it from its first unfinished step and do nothing else this tick.
2. For each agent that finished, save its reply verbatim to `~/.cache/nethacked-m3/reports/<slice>.md`. Then set the slice's row: state, commit, a one-line note. A reply of `stopped` is `blocked`.
3. **Tooling check.** If a report does not list carded and sheeted C functions and `logic-messages.tsv` lookups for the C it ported, send the agent one message asking it to do so and fix what that changes. This counts as its one failure retry.
4. Dispatch every `todo` slice whose predecessors are `done` and whose previous wave's gate is green. Mark it `running` first.
5. When every lane slice of the wave is `done`, run the gate.

**Cross-lane edge.** Before dispatching a slice with an *after* note, merge the commit recorded for each slice named in the note: `git -C .worktrees/<lane> merge --no-edit <that slice's commit from docs/status.md>`. If the conflict is in `golden_determinism.rs` only, go to *Golden conflicts*. Any other conflict: stop and ask.

**Golden conflicts.**
1. In the merging worktree (or the main checkout, at a gate), take the current side of `golden_determinism.rs`.
2. Dispatch a Sonnet agent with both slices' golden lines. It runs the golden test, sets the expected values to the printed actual ones, and checks that every moved family is explained by one of the two reports' causes. It reports any family neither cause explains as `blocked`.

**Concurrency.** At most five agents at once.

**Dispatch.** One `Agent` call per slice, `subagent_type: general-purpose`, with the model the task names. Use this prompt, verbatim apart from the blanks:

```text
You are the worker for slice <ID> of NetHackED milestone M3.
Worktree: <absolute path> (branch <branch>). C source: NETHACK_SRC=<absolute path>.
Read docs/workflow.md, then in docs/superpowers/plans/2026-12-11-m3-equipment.md
read lines <a>-<b> (Global Constraints) and <c>-<d> (your task). Read nothing else first.
Handoff from the previous slice in your lane: <its handoff lines, or "none">.
Handoff from the slice you depend on in another lane: <its handoff lines, or "none">.
Extra step from the orchestrator: <text, or "none">.
Do the steps in order. Commit in your worktree. Do not push.
Reply with the report format from docs/workflow.md, plus a `tools:` line listing
the C functions you carded and sheeted, the logic-messages.tsv lookups and the
traces you replayed, and nothing else.
```

**Strings.** A report's `strings:` lines go as the `Extra step` to the next agent-lane slice dispatched.

**Failure.**
- On `blocked`, do not design a fix.
- If the report names one small concrete cause, send the agent one instruction of at most five lines.
- Otherwise dispatch a fresh agent of the same model with the report as the handoff, once per slice.
- After that the slice stays `blocked`. Write the question under *Waiting on the owner* in `docs/status.md`.

**Gate.** In the main checkout:
1. Merge each lane with work in the wave (`git merge --no-ff lane/<lane>`). If a merge conflicts only in `golden_determinism.rs`, run *Golden conflicts* in the main checkout and commit the merge. Any other conflict: stop and ask.
2. Run the whole local check from the Global Constraints. Regenerate the generated docs if a check says stale.
3. Dispatch Cw with the wave's `rows:` lines, then push `feat/m3`.
4. Wait for CI with one background command:
   `until id=$(gh run list -b feat/m3 -c "$(git rev-parse HEAD)" -w CI --json databaseId --jq '.[0].databaseId') && [ -n "$id" ]; do sleep 10; done; gh run watch "$id" --exit-status >/dev/null; echo "ci=$? id=$id"`.
5. **Red:** dispatch a fresh agent of the owning lane with `gh run view <id> --log-failed | tail -40`. A second red run at the same gate: stop and ask.
6. **Green:** record the gate in `docs/status.md` and post a progress note to the hub. Fast-forward every lane worktree (`git -C .worktrees/<lane> merge --ff-only feat/m3`).
7. **Re-check the next wave's cards against the merged code** before dispatching them. The later waves' cards were written before this wave's code existed. For each next-wave card: every file and symbol it names exists now or is marked new; its handoff lines from this wave's reports are folded in; no two parallel cards in different lanes edit one file; and `python3 scripts/check-plan-refs.py` prints `plan references ok`. Commit card fixes as `docs:` on `feat/m3`, then start the next wave.

**Plan edits.** After any change to this plan or the spec, run `python3 scripts/check-plan-refs.py` on both; it must print `plan references ok` before a slice is dispatched from the changed text.

**GitHub.** Push only `feat/m3`. Write through `gh` as the owner: `GH_TOKEN="$(gh auth token --user "$(gh repo view --json owner --jq .owner.login)")" gh ...`. Never print a token.

**Restart.** Resume from `docs/status.md` and the saved reports. A slice marked `running` with no live agent is dispatched again with this handoff: "an earlier worker may have left work in the worktree; run `git status` and `git log --oneline feat/m3..HEAD` first".

| Wave | `sim` | `weapons` | `agent` | `oracle` and frontends |
|---|---|---|---|---|
| Prep | | | | P |
| 0 | X0 → X1 → S1 | | A0 (after X0) | O2 |
| 1 | S2 → S3 → S4 | K1 (after X1) → K2 (after S2) | A1 (after S4) | T1 · W1 (after A1) |
| 2 | S5 → S6 | K3 | A2 (after K3 and S6) | T2 · W2 (after A2) |
| Review | | | | R, repairs, Cw, PR, V |

---

### Task P: Prep (orchestrator)

- [ ] `git switch feat/m3` (it exists, cut from `main` at `c95fea1`, with the spec and plan committed on it); push it.
- [ ] Create the worktrees `oracle`, `sim`, `weapons`, `agent`, `terminal` and `browser` on `lane/<lane>`, each with the `NetHack-5.0.0` symlink.
- [ ] `mkdir -p ~/.cache/nethacked-m3/reports`.
- [ ] Set the board in `docs/status.md` (one row per slice, all `todo`). Commit the board, then push.

### Task X0: Extraction, actions and seams (Opus, lane `sim`)

X0 runs before every other engine and agent slice, so it may edit the other lanes' files listed here (see *One-time grants*).

**Files:**
- Generator: `scripts/extract/c_tables.py` and `gen_rust.py`; the generated files in `crates/nethacked-data/src/generated/` and in the new `crates/nethacked-types/src/generated/` (a second output directory; add it to `scripts/code-shape-exempt.txt`); the `mod` and `pub use` lines in `crates/nethacked-types/src/lib.rs`.
- Data and types: `crates/nethacked-data/src/{items,ruleset,lib}.rs`, the skill types in `crates/nethacked-types/src/lib.rs`, `crates/nethacked-core/src/ast.rs`; in `crates/nethacked-core/src/skills.rs` and `crates/nethacked-tui/src/modals.rs`, only the match arms for the new `SkillLevel` values.
- Pack: `crates/nethacked-pack/src/{format,merge,files}.rs`, and the tests `crates/nethacked-pack/tests/worn_property.rs`, `crates/nethacked-data/tests/worn_property.rs` and `crates/nethacked-sim/tests/worn_property_tests.rs`.
- Sim: the `mod` lines in `crates/nethacked-sim/src/lib.rs`; `actions/mod.rs`, `actions/inventory.rs`, `actions/ranged.rs`, `actions/equipment.rs`, `combat.rs`, `world.rs` and `experience.rs`, for the moves below only; new `src/{wear,worn,wield,throw,uhitm}.rs` and `src/skills/mod.rs`.
- i18n: new `crates/nethacked-i18n/src/{equipment,weapons}.rs` and their `mod` lines in `crates/nethacked-i18n/src/lib.rs`.
- Agent and browser: `crates/nethacked-agent/src/commands.rs` (the new names go in a new `commands/m3.rs` function that `parse_action`'s fallback arm calls, so `parse_action` does not grow), any exhaustive `ActionAst` match in the agent crate, `crates/nethacked-agent/tests/m3_actions.rs`, and the argument tables in `crates/nethacked-wasm/src/command.rs`.

**Interfaces produced:**
- `nethacked_data::Prop` (C `prop_types`, with C's numeric values), `Prop::name()` (C `propertynames[]`, English), `Prop::ALL`.
- `nethacked_data::role_kit(RoleId) -> &'static [KitItem]` from each role's `trobj` array in `u_init.c` (`Valkyrie[]` is at u_init.c:160), with C's fields (u_init.c:8-15): object type or class only (`UNDEF_TYP`), `trspe` (`UNDEF_SPE` kept as such), `trquan_min` and `trquan_max` (C `trquan`, u_init.c:1109, draws the quantity between them with one `rn2`), `trbless` (`UNDEF_BLESS` kept as such); and `race_kit_substitute(RaceId, ItemKindId) -> Option<ItemKindId>` from `inv_subs[]` (u_init.c:225).
- `ItemDef.oprop: Option<Prop>` (C `oc_oprop`) replaces `WornProperty`; migrate its readers. The wire and pack key `worn_property` is still read: a serde alias of `oprop`, with `fire_resistance` accepted as `Prop::FireRes`; `clear_worn_property` clears `oprop`.
- `nethacked_data::WornMask` with C's `W_*` bits from `prop.h`.
- Generated into `crates/nethacked-types/src/generated/` and re-exported from `nethacked-data` (the core's `ActionAst` names them, and the core depends only on `nethacked-types`):
  - `Skill` (C `p_skills`, values 1–37; C's `P_NONE` is `None`). Its names keep the seven old `SkillClass` spellings (`Dagger`, `LongSword`, `ShortSword`, `Bow`, `Crossbow`, `Club`, `BareHanded`). `SkillClass` becomes `pub type SkillClass = Skill`, so its readers in `nethacked-data`, `nethacked-pack`, `nethacked-sim` and the terminal, and old saves, keep working.
  - `SkillLevel` (C `P_ISRESTRICTED`..`P_GRAND_MASTER`, with C's values). It replaces the 4-variant enum and keeps its names `Unskilled`, `Basic`, `Skilled` and `Expert`. Where a match needs the new values, give them today's behaviour: Restricted as Unskilled, Master and Grand Master as Expert.
- `RingHand { Left, Right }` (C `W_RINGL`, `W_RINGR`) in `nethacked-types`.
- `role_skill_max(RoleId, Skill) -> SkillLevel` in `nethacked-data`, from the `Skill_*` table of every role in `u_init.c`.
- `item_skill_id(ItemKindId) -> Option<(Skill, bool)>` (generated; C `oc_skill` and its sign). `item_skill` stays for its current callers.
- New `ActionAst` variants: `PutOn { item, hand: Option<RingHand> }`, `TakeOff(usize)`, `TakeOffAll(Vec<usize>)`, `WieldHands`, `WieldCount { item: usize, count: u32 }`, `QuiverEmpty`, `QuiverCount { item: SlotId, count: u32 }`, `Swap`, `TwoWeapon`, `Throw { item, shotlimit: Option<u32>, dir }` (C's count prefix: a cap on the volley) and `Enhance(Skill)`. `Wield`, `Quiver`, `Wear` and `Remove` keep their shapes.
- Each new variant reaches a stub `pub(crate) fn` in its module (`wear.rs`, `wield.rs`, `throw.rs`, `skills/mod.rs`) that pushes one `GameEvent::LogMessage` (`Messages::not_yet(locale)`, an engine line, not C's, in `i18n/src/equipment.rs`) and spends no time.
- The text action names for MCP, JSON-RPC, GraphQL and wasm `step`: `puton`, `takeoffall`, `wieldhands`, `wieldcount`, `quiverempty`, `quivercount`, `swap`, `twoweapon`, `throw` and `enhance`. `takeoff` already exists and keeps mapping to `ActionAst::Remove` until A1. Arguments that `ActionArgs` cannot carry today (a count, a hand, a skill, a list) go in a new optional field or in `text`; the report names the choice.
- Routing of the existing arms, with the bodies moved unchanged: `Wield` to `wield::wield` (from `handle_wield`), `Quiver` to `wield::quiver` (from `handle_quiver`), `Fire` to `throw::fire` (from `handle_fire`), and `Wear` and `Remove` to `wear::wear` and `wear::take_off` (wrapping `handle_dressing`). After X0 no slice edits `actions/mod.rs`, `actions/inventory.rs` or `actions/ranged.rs` for these.
- Seams, moved unchanged:
  - `resolve_combat` (combat.rs:35-252, the hero's melee) moves whole, keeping its name, into `src/uhitm.rs` (C `uhitm.c`). `combat.rs` keeps the monster side and the shared helpers (`land_hit`, `push_miss`, `defender_ac`).
  - The `skills:` initialiser in `world.rs` becomes `SkillTree::default()` plus a call of `skill_init()` (C `skill_init`, in `src/skills/mod.rs`) once the starting inventory exists; its body is today's computation.
  - The weapon-slot lines of `experience.rs` (C `add_weapon_skill`/`lose_weapon_skill`, slots only) become a call of `adjust_weapon_slots(old, new)` in `src/skills/mod.rs`.
  - `SimulationWorld::uwep()`, `set_uwep()`, `uquiver()` and `set_uquiver()` in `src/worn.rs`, over today's `wielded_item` and `hero.quivered_item`. The moved bodies and `uhitm.rs` read and set the wielded item and the quiver only through them.

- [ ] Card `Ring_on`, `dowear`, `doputon`, `dothrow` and `enhance_weapon_skill`. Sheet `setworn` and `skill_init` (neither has a card). Read `include/prop.h`, `include/skills.h`, `timeout.c propertynames` and `u_init.c Skill_*` through the extractor.
- [ ] Do the routing and the seams first, in their own `split:` commit: behaviour, tests and goldens unchanged.
- [ ] Tests (`crates/nethacked-data/tests/m3_tables.rs`):
  - `prop_ids_are_cs`: `Prop::FireRes as u8 == 1`, `Prop::Antimagic == 12`, `Prop::Levitation == 48`, `Prop::Regeneration == 57`, `Prop::Reflecting == 65`, `Prop::FreeAction == 66`, `Prop::Lifesaved == 68` and the last id.
  - `prop_names_are_cs`: `Antimagic.name() == "magic resistance"`, `Regeneration.name() == "HP regeneration"`.
  - `every_oc_oprop_maps`: 80 objects have `oprop`, matching `objects.toml`'s `property`; the ring of regeneration has `Regeneration`; the cloak of magic resistance has `Antimagic`.
  - `skills_are_cs`: `Skill::Dagger == 1`, `Bow == 20`, `UnicornHorn == 27`, `BareHanded == 35`, `Riding == 37`.
  - `archeologist_skills`: Pick-axe Expert, Dagger Basic, Sling Skilled, Bare hands Expert; a skill not in `Skill_A` is Restricted.
  - `valkyrie_role_kit_table_is_cs`: `role_kit(Valkyrie)` is SPEAR spe 1, DAGGER spe 0, SMALL_SHIELD spe 3, FOOD_RATION spe 0, each quantity 1 to 1 (u_init.c:160-165); `role_kit(Ranger)`'s first ARROW entry is spe 2, quantity 50 to 59 (u_init.c:127); `race_kit_substitute(Elf, DAGGER) == Some(ELVEN_DAGGER)` and `race_kit_substitute(Orc, SPEAR) == Some(ORCISH_SPEAR)` (u_init.c:226, 236).
- [ ] Test (`crates/nethacked-pack/tests/worn_property.rs`): `worn_property_key_still_loads`: a pack item with `worn_property='fire_resistance'` loads with `oprop == Some(Prop::FireRes)`.
- [ ] Tests (`crates/nethacked-agent/tests/m3_actions.rs`): each new action name parses through `parse_action` and through JSON-RPC `nethacked.step`; after the step `world.turn` is unchanged and the log holds the `not_yet` line. `takeoff` still parses to `ActionAst::Remove`.
- [ ] Goldens must not move. Run the whole local check in the background (`run_in_background`), then commit.
- **Report handoff:** the interface names above, for S1, K1 and A0.

### Task X1: Starting kits as C (Opus, lane `sim`, after X0)

Owner decision 1 (spec): every role starts with C's kit for its fixed items, C's starting gold and C's worn and wielded choices.

**Files:** new `crates/nethacked-sim/src/u_init.rs`; the hero-creation code in `crates/nethacked-sim/src/world.rs` (the food ration, `player_gold` and `known_spells` there; ending no longer than it started); `crates/nethacked-data/src/{roles,ruleset,lib}.rs` (`starting_items`, `c_extra_weapons`, `starting_item_spe`, `starting_skills`, `spawn_player_character` and their tests); the X1 grant (Global Constraints); `crates/nethacked-sim/tests/kit_tests.rs` (new).

**Interfaces produced:** `SimulationWorld::ini_inv(kit)` (C `ini_inv`), called at creation for the role's kit and the race's extras in the order `u_init_role` and `u_init_race` call it.

- [ ] Card `u_init_role` (u_init.c:637, 21 draws) and `u_init_race` (u_init.c:792). Sheet `ini_inv` (u_init.c:1301), `ini_inv_mkobj_filter` (1118), `ini_inv_obj_substitution` (1182), `ini_inv_adjust_obj` (1208), `ini_inv_use_obj` (1254), `restricted_spell_discipline` (1094), `knows_object` (575) and `initialspell` (spell.c:2340).
- [ ] Fixed entries come exactly from X0's `role_kit`: type, enchantment and blessing as `ini_inv_adjust_obj` sets them, quantity through `trquan`. Race substitutions follow `ini_inv_obj_substitution`.
- [ ] Worn and wielded items follow `ini_inv_use_obj` (u_init.c:1262-1295): armor goes on in its empty slot, a shield only if the wielded weapon is not two-handed; ammunition and missiles go to the quiver; the first other weapon is wielded through X0's `set_uwep`. The alternate weapon (`uswapwep`) has no slot until S2: leave that item carried and name it in the report.
- [ ] Class-only (`UNDEF_TYP`) entries use the engine's object generator for that class, with `ini_inv_mkobj_filter`'s exclusions. Their exact draws are M4's; gaps line.
- [ ] Starting gold is C's `u.umoney0`: Healer `rn1(1000, 1001)` (u_init.c:680), Tourist `rnd(1000)` (u_init.c:756), every other role 0; it enters the inventory as `ini_inv_adjust_obj` does (u_init.c:1213). The optional extras (`Lamp`, `Magicmarker`, `Blindfold` and the rest) follow `u_init_role`'s card, with its draws.
- [ ] Spellbooks in the kit teach their spell through `initialspell` where the engine has the spell; the hand-written `known_spells` table goes. A spell the engine lacks goes on the gaps line. `knows_object` and `knows_class` pre-identification is M4's (identification); gaps line.
- [ ] `starting_skills` reads the weapon entries of `role_kit` and drops `c_extra_weapons`; K1 replaces it with `skill_init` over the inventory. Remove `starting_items` and the extra food ration once nothing reads them; the GraphQL role field reads `role_kit` (grant).
- [ ] Tests (`crates/nethacked-sim/tests/kit_tests.rs`):
  - `valkyrie_kit_is_cs`: a new human Valkyrie carries exactly a +1 spear, a +0 dagger, a +3 small shield and a food ration (u_init.c:160-165), and 0 gold; the spear is wielded and the shield worn.
  - `wizard_kit_fixed_items_are_cs`: a new Wizard has a +1 blessed quarterstaff, wielded; a +0 cloak of magic resistance, worn; a blessed spellbook of force bolt, and knows force bolt; and one wand, two rings, three potions, three scrolls and one more spellbook from the class-only entries (u_init.c:167-178).
  - `orcish_rogue_kit`: a new orcish Rogue carries an orcish short sword and 6 to 15 uncursed orcish daggers in place of the short sword and daggers (`inv_subs[]` rows ORCISH_DAGGER and ORCISH_SHORT_SWORD, u_init.c:235, 237; `Rogue[]`, u_init.c:133-141), with the rest of `Rogue[]` unchanged. The engine has no Ranger (`RoleId`, `crates/nethacked-data/src/roles.rs`), so the elven substitutions are tested on `race_kit_substitute` only (X0's test).
  - `kit_fixed_entries_every_role`: for each of the engine's nine roles, every fixed entry of `role_kit` (after the race substitution) is in the new hero's inventory. The four C roles the engine lacks (Caveman, Priest, Ranger, Samurai; flow-ui.md "All 13 roles") keep their kits in X0's `c_role_kits` and go on the gaps line.
  - `starting_gold_is_cs`: a new Valkyrie has 0 gold; a new Healer has 1001 to 2000; a new Tourist has 1 to 1000.
- [ ] Run the whole workspace tests. Fix assertions in other crates that pin the old kit, gold or skills under the X1 grant, values only, and list each.
- [ ] Goldens: may move (every role's kit and gold). Report each family's old and new value and the cause.
- **Report handoff:** for K1, which weapons the new kits carry; for S2, the items left carried for `uswapwep`; for A0 and the frontends, the status line no longer shows `$:50`.

### Task S1: Property model (Opus, lane `sim`, after X1)

**Files:**
- Create `crates/nethacked-sim/src/props.rs` and `src/props/` as needed.
- Modify the readers of the hero's `Intrinsics` and of `effective_hero_intrinsics`, found with `grep -rn 'intrinsics\.\|effective_hero_intrinsics' crates/nethacked-sim/src`.
- One-time grant: the hero-side `intrinsics` readers and writers in `crates/nethacked-agent` (`src/here.rs`, `src/status.rs`, `src/bin/demo.rs` and the tests that set them), found with `grep -rn 'intrinsics' crates/nethacked-agent`.

**Interfaces produced:**
- `HeroProps` with `intrinsic: u32` (timeout in C's `TIMEOUT` bits plus `FROMOUTSIDE`, `FROMEXPER`, `FROMRACE`, `FROMFORM`), `extrinsic: u32` (`WornMask` bits) and `blocked: u32` per `Prop`. It is a `SimulationWorld` field (the types crate cannot name `Prop`), `#[serde(default)]`.
- On `SimulationWorld`, C's `youprop.h` predicates for every property M3 reads or sets, named for C: `fire_resistance()`, `antimagic()`, `reflecting()`, `free_action()`, `regeneration()`, `levitation()`, `strangled()`, `fumbling()` and so on, each with `// C: youprop.h <Macro>`.
- `set_intrinsic(prop, from_bits)`, `clear_intrinsic(prop, from_bits)` and `incr_itimeout(prop, n)`.
- `nh_timeout` handling for levitation, fast, see invisible, sleepy, strangled and fumbling, at C's turn-loop place. Each expiry runs its C dialogue or effect:
  - `float_up` and `float_down` are stubs in `props.rs` that S4 fills;
  - the strangulation countdown and death are S4's, and the Sleepy expiry is S5's (stubs until then);
  - fumbling is ported here (timeout.c:902): `slip_or_trip`, `nomul(-2)`, "You make a lot of noise!" and `wake_nearby`, then re-armed with `rnd(20)`. A part of `slip_or_trip` that needs a later system goes on the gaps line with its milestone.

- [ ] Card `nh_timeout`, `adjabil` and `pluslvl`. Sheet `nh_timeout`, `float_down`, `slip_or_trip`, the `HFast`-using code as needed, `adjabil` with the role and race `*_abil` tables in attrib.c (race intrinsics arrive through `adjabil(0, 1)` in `u_init_misc`, u_init.c:999; `u_init_race` gives none) and `pluslvl`. The `youprop.h` predicates are macros: read them with `sed`.
- [ ] Sources, as `adjabil` sets them: a race ability gets `FROMRACE`, a role ability `FROMEXPER`, and a level-1 ability its mask plus `FROMOUTSIDE` (attrib.c:1047). Other sources set `FROMOUTSIDE` where C does. Monsters keep `Intrinsics`. No save migration (Global Constraints).
- [ ] Every hero-side reader moves to a predicate, in the sim and in the agent. Until S2 the predicates `fire_resistance()` and `lifesaved()` keep computing their worn part from the worn items (the bodies of today's `effective_hero_intrinsics` and `hero_is_lifesaved`); S2 replaces that with `setworn` bits. The new predicate `half_physical_damage()` scans carried artifacts (C `W_ART`, artifact.c `set_artifact_intrinsic`); its stored bit is M7 and goes on the gaps line.
- [ ] Tests (`crates/nethacked-sim/tests/props_tests.rs`):
  - `elf_sleep_res_is_fromrace`: an elf raised to XL 4 has sleep resistance with `FROMRACE`; an XL 3 elf has none (`elf_abil`, attrib.c:95).
  - `level_ability_is_fromexper`: a Valkyrie reaching XL 7 gets `Fast` from `FROMEXPER`.
  - `timeout_runs_out`: levitation with a timeout of 3 is still up after two `nh_timeout` calls and floats down in the third (3, 2, 1, 0), with C's `float_down` text (stub text until S4).
  - `predicate_reads_extrinsic`: setting a `WornMask::ARM` extrinsic on `Antimagic` makes `antimagic()` true.
  - `fumbling_trips_after_a_move`: a fumbling hero who moved, when the timeout runs out, is helpless for 2 turns and the timeout is armed again.
- [ ] Goldens: may move. Report each family's old and new value and the cause.
- **Report handoff:** the predicate list and every reader you moved, for S2, K1 and A1.

### Task O2: Oracle traces (Opus, lane `oracle`)

**Files:** `scripts/oracle/scenarios/*.{lua,script}`, `tests/oracle/traces/*.trace`, `tests/oracle/README.md`.

- [ ] Record each scenario in the spec's Part 10 table. Use `u.giveobj(obj.new("..."))` for items and the existing debug flags. If C cannot stage a scenario in wizard mode, say so in the report and the README, and record nothing for it.
- [ ] Each trace has its header and `end-` keys, as the README describes.
- [ ] `cargo test -p nethacked-sim --locked` still passes (the existing replays).
- **Report handoff:** the list of traces with what each covers, for the slices that replay them (S2, S3, S4, S5, K1, K2, K3).

### Task A0: Commands and keymap (Opus, lane `agent`, after X0)

**Files:** `crates/nethacked-agent/src/{command,keymap,commands,arms}.rs`, new files as needed, `crates/nethacked-agent/tests/`. Add only minimal match arms in `crates/nethacked-tui` and `crates/nethacked-wasm`. Do not edit `src/here.rs`, `src/status.rs` or `src/bin/demo.rs` (S1 edits them in this wave), nor `src/graphql.rs` or assertions about the starting kit or gold (X1 edits them in this wave).

**Interfaces produced:**
- `Command` variants: `TakeOffAll`, `Swap`, `TwoWeapon`, `Throw`, `Enhance`, `SeeAll`, `SeeWeapon`, `SeeArmor`, `SeeRings`, `SeeAmulet`, `SeeTools`.
- `PromptKind` and `Reply` as needed for the ring-hand question (C: "Which ring-finger, Right or Left? [rl]", do_wear.c:2270, read with `sed`), the y/n/q questions A2 asks (the stack questions of `w` and `Q`, the pickup question), and multi-select menus.
- `Wear` and `PutOn` are separate commands; so are `TakeOff` and `Remove`.

- [ ] Card the commands: `doddoremarm`, `doswapweapon`, `dotwoweapon`, `dothrow`, `enhance_weapon_skill`, `doprwep`, `doprring`, `dopramulet`, `doprtool`, `doprinuse`. Sheet `doprarm` (it has no card).
- [ ] Map C's keys from the generated commands table: `A`, `x`, `X`, `t`, `M-e` and `#enhance`, and `*`, `)`, `[`, `=`, `"`, `(`.
- [ ] `w -` sends `WieldHands`; `Q -` sends `QuiverEmpty`. Until the engine slices land, each new command reaches the engine's "not yet" line, as X0 made it. `T` and the text name `takeoff` keep sending `ActionAst::Remove` until A1.
- [ ] Tests (`crates/nethacked-agent/tests/m3_commands.rs`): each key resolves to its command, `w -` and `Q -` reach their actions, and the ring-hand prompt round-trips a reply.
- [ ] Goldens must not move.

### Task S2: Worn state, AC and MC (Opus, lane `sim`, after S1)

**Files:**
- `crates/nethacked-sim/src/worn.rs` (X0 made it with the accessors).
- `actions/equipment.rs`, `actions/command_frame.rs` and `ad_effects.rs` (magic cancellation), `props.rs` (the worn-item fallbacks S1 left), `actions/wand_legacy.rs` (`zap_preflight`), and `world.rs` (fields, ending no longer than it started; no save migration, owner decision 2).
- `src/owner_persistence/partitions.rs`: one line per new world field at its two field lists (S1's `hero_props` and S2's `Worn`), so the parked owner runtime builds again (findings T9). Check with `cargo check -p nethacked-sim --features owner-runtime`.
- Every reader and writer found with `grep -rn 'wielded_item\|quivered_item\|\.equipment\b' crates/ --include='*.rs'`, outside the parked `src/owner_persistence/` tree. One-time grant: the call sites in `crates/nethacked-agent` (src, `bin/demo.rs`, tests) and `crates/nethacked-py/src/lib.rs`, for this move only.

**Interfaces produced:**
- `Worn`, a `SimulationWorld` field with C's slots (`uarm`, `uarmc`, `uarmh`, `uarms`, `uarmg`, `uarmf`, `uarmu`, `uamul`, `uleft`, `uright`, `ublindf`, `uwep`, `uswapwep`, `uquiver`) and `twoweap: bool`.
- `setworn(item: Option<ItemId>, mask: WornMask)` and `setnotworn(item)`, as `worn.c` does: they keep `HeroProps.extrinsic` from `ItemDef.oprop` and end two-weapon combat when the weapon or the secondary goes (worn.c:90, 158).
- Accessors: X0's `uwep()`, `uquiver()` and their setters, now over `Worn`, and new `uswapwep()`, `worn_in(ArmorSlot)`, `uamul()` and `dressing()`.
- `welded(item) -> bool` (C wield.c `welded`, with the `will_weld` macro at wield.c:68) and `set_twoweap(bool)`, in `worn.rs`. S3 and S4 use `welded`; K2 uses both. Wear needs no `weldmsg`: do_wear.c's call at 2201 is commented out in C.
- `find_ac()` and `magic_negation()` as C.

- [ ] Sheet `setworn`, `setnotworn`, `find_ac`, `magic_negation` (mhitu.c), `wearslot`, `welded` and `set_twoweap`. None of the first five has a card; card their callers `dowear`, `doputon` and `Ring_on`.
- [ ] Call graph (`docs/parity/call-clusters.md`; `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m3-equipment.md --milestone M3`): the clusters of `Ring_on` and `doputon` also hold `doseduce`, `mayberem`, `destroy_arm`, `disintegrate_arm`, `glibr` and `silly_thing`. Card each; port what the worn state needs; anything else is a stub with its milestone on the gaps line.
- [ ] Two text bugs in `ad_effects.rs` that the skeleton check found (`scripts/plan/SKELETON.md` #16, #17): the poisoned-attack line must use `s_suffix(Monnam(magr))` as uhitm.c:3155-3157 does ("The soldier ant's sting was poisoned!"; fix the assertion at `crates/nethacked-sim/tests/monster_attack_tests.rs` that pins the old text), and `mpoisons_subj` (mhitu.c:149-153) says "weapon" for an `AT_WEAP` attack with a poisoned wielded weapon.
- [ ] Carry C's `oc_bimanual` into the item data: `objects.toml` already lists `bimanual` in an item's `flags`; expose it as `ItemDef::bimanual()` (one-time exception to the no-new-extraction rule, findings F27). Use it in X1's `ini_inv_use_obj` shield rule in `src/u_init.rs` (no shield with a two-handed weapon). K2 needs it for the two-handed Str rule.
- [ ] The alternate weapon: X1 left C's `uswapwep` items carried (Valkyrie dagger, Knight lance, Rogue daggers, Barbarian axe or short sword, Archaeologist pick-axe). Set them in the `else` branch of `ini_inv_use_obj` in `src/u_init.rs` once the slot exists.
- [ ] S1's handoff: `setworn` writes `hero_props.get_mut(p).extrinsic` with the `WornMask` bits; then delete the worn-item fallbacks in `fire_resistance` (worn suit) and `lifesaved` (worn amulet) in `props.rs`. Keep the carried-artifact scan for half physical damage (W_ART is M7, findings F32). `zap_preflight`'s `(levitating, blind, hallucinating)` reads the predicates.
- [ ] Free action against a paralysing attack (`mhitm_ad_plys`, sheet it) at `ad_effects.rs` (findings F36).
- [ ] Move `EquipmentState`, `wielded_item` and `Hero.quivered_item` into `Worn`, and move every reader and writer the grep finds to the accessors and `setworn`, in the same commit.
- [ ] AC: C's terms, including rings of protection (spe), the amulet of guarding (+2) and `HProtection & INTRINSIC` (`u.ublessed`; the engine's `divine_protection` already feeds AC, S2 adds the property test). `uspellprot` is a field kept at 0 until spells set it; note it on the gaps line.
- [ ] MC (mhitu.c `magic_negation`): worn Protection gives +1 and the amulet of guarding +2, at most 3. Without them, intrinsic protection (`HProtection` with `u.ublessed > 0`) or spell protection gives at least 1.
- [ ] Tests (`crates/nethacked-sim/tests/worn_tests.rs`):
  - `cloak_of_mr_gives_antimagic`: a Wizard's starting cloak makes `antimagic()` true.
  - `new_valkyrie_swapwep_is_dagger`: a new Valkyrie wields the spear and has the dagger as `uswapwep` (u_init.c `ini_inv_use_obj`, 1290-1293); X1 left the dagger carried because the slot did not exist yet.
  - `ring_of_protection_ac`: a +2 ring of protection lowers AC by 2.
  - `guarding_ac_and_mc`: the amulet of guarding gives AC -2 and MC +2.
  - `divine_protection_gives_mc_one`: with no worn Protection, `u.ublessed > 0` gives MC 1.
  - Replay `ring-protection-ac`, and `cloak-mr-touch` if O2 recorded it.
- [ ] Goldens: may move (the Wizard's MR). Report the causes.
- **Report handoff:** `Worn`, `setworn`, the accessors, `welded` and `set_twoweap`, for K2, S3 and A1.

### Task S3: Wear and take off armor (Opus, lane `sim`, after S2)

**Files:** `crates/nethacked-sim/src/wear.rs` and `src/wear/` (new), `i18n/src/equipment.rs`. Also two small fixes K1 found in sim-owned files: `experience.rs` (findings F40) and the private helper copies in `u_init.rs` and `props/timeout.rs` (T10).

- [ ] Card `dowear`, `dotakeoff` and `doddoremarm`. Sheet `canwearobj`, `accessory_or_armor_on`, `armor_or_accessory_off`, `select_off`, `armoroff`, `stop_donning`, `Armor_on`/`_off`, `Boots_on`/`_off`, `Cloak_on`/`_off`, `Helmet_on`/`_off`, `Gloves_on`/`_off`, `Shield_on`/`_off`, `Shirt_on`/`_off`, `dragon_armor_handling` and `adj_abon`.
- [ ] Call graph (`docs/parity/call-clusters.md`; `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m3-equipment.md --milestone M3`): also card and sheet `Armor_off`, `Boots_off`, `Cloak_off`, `take_off`, `do_takeoff`, `menu_remarm`, `better_not_take_that_off`, `off_msg`, `already_wearing2`, `cursed`, `toggle_stealth`, `toggle_displacement` and `wielding_corpse` (clusters M3-01, M3-02, M3-03, M3-09): they belong to this slice. Sheet `drop` for its worn-item refusal. `break_armor`, `Armor_gone` and `drop_weapon` (M3-07) are polymorph (M7); `seffect_destroy_armor` and `some_armor` (M3-12) are the scroll's (M7); `m_dowear_type` and `mon_break_armor` (M3-14) are monsters' (M5): gaps line.
- [ ] K1's two findings: `experience.rs` drops the lines `adjust_weapon_slots` now returns on a level change (C attrib.c `adjabil`; F40): `events.extend(self.adjust_weapon_slots(old, new))`. Replace the private `is_ammo`/`is_missile` in `u_init.rs` and `is_pool` in `props/timeout.rs` with the shared helpers (`crate::weapon::{is_ammo, is_missile}`; the existing `is_pool`) (T10).
- [ ] S2's handoff: port `wearslot` (worn.c:282; findings F41) into `worn.rs` next to `setworn`; widen `selected_suit_is_worn` (`actions/equipment.rs`) to armor and accessories, `W_ARMOR | W_ACCESSORY` (F42); every wear and take-off goes through `setworn`/`setnotworn` and then `find_ac()`.
- [ ] Every armor slot can be worn and taken off with C's slot rules, delays and texts:
  - cloak over suit;
  - shield and two-hander;
  - gloves and a welded weapon (S2's `welded`);
  - boots and being trapped (canwearobj: bear trap, feet stuck in the floor or lava, buried ball; select_off: bear trap and stuck in the floor). This is a gap (M6, traps) if the engine has no such trap state; the polymorph cases are M7.
- [ ] `A` takes off a list in C's order.
- [ ] A cursed item is refused with C's text and no time passes.
- [ ] Replace the old suit-only path behind `wear::wear` and `wear::take_off`; the dressing delay becomes C's `afternmv` model.
- [ ] Each armor's on and off effects: speed boots, levitation boots (through S1's `float_up` and `float_down` stubs), fumble boots, elven boots, the cloaks of invisibility, displacement, magic resistance and protection, the helms of brilliance and telepathy, the helm of opposite alignment, the gauntlets of power, dexterity and fumbling, the shield of reflection, and dragon scales. Fumble boots and gauntlets of fumbling arm the Fumbling timeout on (`incr_itimeout(&HFumbling, rnd(20))`, as `Boots_on` and `Gloves_on` do) and clear it off; S1's `nh_timeout` runs the effect.
- [ ] Tests (`crates/nethacked-sim/tests/wear_tests.rs`):
  - `body_armor_under_cloak_refused`: Review Focus 1.
  - `plate_mail_delay`: delay 5, the hero is busy and the done message appears on the fifth turn.
  - `cursed_helmet_stays`: C's text and no time passes.
  - `gauntlets_of_power_str_25`.
  - `speed_boots_fast`.
  - `fumble_boots_arm_fumbling`.
  - `takeoff_all_order`.
  - Replay `wear-plate` and `wear-cursed`.
- [ ] Goldens: may move. Report the causes.

### Task S4: Rings, amulets and eyewear (Opus, lane `sim`, after S3)

**Files:** `crates/nethacked-sim/src/wear/` (accessories), `crates/nethacked-sim/tests/worn_tests.rs` (the `ring-protection-ac` replay puts the ring on with `Ring_on` and replays its two `rn2(70)` draws), `actions/stairs.rs` (the levitation refusal of `dodown`), `i18n/src/equipment.rs`.

- [ ] Card `doputon` and `doremring`. Sheet:
  - `Ring_on`, `Ring_off`, `Ring_gone`, `Ring_off_or_gone`, `Amulet_on`, `Amulet_off`, `Blindf_on`, `Blindf_off`;
  - `float_up`, `float_down` (the hero's part), and `dodown`'s levitation branch (do.c:1152-1198, `floating_above`);
  - `learnring`;
  - `choke_dialogue` (texts from `choke_texts[]` and `choke_texts2[]`, timeout.c:278-292, read with `sed`) and the `STRANGLED` case of `nh_timeout` (timeout.c:890, killer "strangulation");
  - `change_sex` for the amulet of change.
- [ ] Call graph (`docs/parity/call-clusters.md`; `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m3-equipment.md --milestone M3`): `float_up` and `float_down` call `reset_utrap` and the trap code in clusters U-19 and U-20; `dodown` calls `u_rooted` and `u_stuck_cannot_go`; `choke_dialogue` sits with `levitation_dialogue`. Card each; port what the rows of this slice need; the rest is a stub with its milestone on the gaps line.
- [ ] Put on and remove all 28 rings and 13 amulets, with C's texts.
  - The ring-hand question works.
  - Two rings and one amulet at most.
  - A cursed ring stays on.
  - Each ring's and amulet's property is set or cleared through `setworn`.
  - The charged rings (adornment, gain strength and constitution, increase accuracy and damage, protection) change what C changes.
  - `Ring_on`/`Ring_off_or_gone` and `Amulet_on`/`Amulet_off` are matches that name every C case by `ItemKindId`, with no `_` arm (28 rings, 13 amulets). After S4, `python3 scripts/behaviour-coverage.py` prints rings 28/28 and amulets 13/13; report the numbers.
- [ ] Strangulation counts down from 6 and kills with C's killer and text.
- [ ] Eyewear: blindfold, towel, lenses.
- [ ] A levitating hero's `>` is refused with C's `floating_above` text. S6 adds the pickup refusal.
- [ ] A ring or amulet whose effect needs a later system names its milestone on the gaps line: polymorph (M7), stealth and conflict in monster AI (M5), magical breathing underwater (M6).
- [ ] Tests (`crates/nethacked-sim/tests/accessory_tests.rs`):
  - `third_ring_refused` (Review Focus 1);
  - `cursed_ring_stays`;
  - `levitation_ring_floats_and_lands`;
  - `levitating_cannot_go_down`;
  - `cursed_levitation_ring_comes_off_after_uncurse_and_lands` (the test uncurses the ring directly, since the sim has no remove-curse effect yet; Review Focus 5);
  - `strangulation_kills_on_sixth_turn`;
  - `amulet_of_change_changes_sex_and_is_used_up`;
  - `gain_strength_ring_adds_spe`;
  - `every_ring_and_amulet_puts_on` (loops over the catalog and asserts that an uncursed one goes on).
  - Replay `ring-levitation` and `amulet-strangulation`.
- [ ] Goldens: may move. Report the causes.

### Task K1: Weapon skills (Opus, lane `weapons`, after X1)

**Files:** `crates/nethacked-sim/src/skills/` (X0 made `mod.rs`), `src/uhitm.rs` (the skill bonus and practice), the new `src/weapon.rs` (C `hitval`, `dmgval`), `crates/nethacked-core/src/skills.rs`, `SkillTree` in `crates/nethacked-types/src/lib.rs`, `i18n/src/weapons.rs`. Do not edit `crates/nethacked-tui` or any other `sim` file (S2 owns `worn.rs`, `world.rs`, `props.rs` and `u_init.rs`).

- [ ] Card `enhance_weapon_skill` and `dmgval`. Sheet `skill_init`, `use_skill`, `can_advance`, `could_advance`, `peaked_skill`, `skill_advance`, `weapon_type`, `weapon_hit_bonus`, `weapon_dam_bonus`, `slots_required`, `add_weapon_skill`/`lose_weapon_skill`, `hitval`, `dmgval` and `hmon_hitmon_dmg_recalc` (the `use_skill` site).
- [ ] Call graph (`docs/parity/call-clusters.md`; `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m3-equipment.md --milestone M3`): also card and sheet `show_skills` (cluster M7-13, with `enhance_weapon_skill`).
- [ ] C's skill list replaces `SkillClass` in the lane's code. Role maximums come from X0's `role_skill_max`. `skill_init()` follows its sheet over the hero's real inventory, not the data crate's kit table (`skills/mod.rs` still reads `starting_skills`, which sees only the first Barbarian kit: findings F28), for example Basic for each non-ammunition weapon in the starting inventory (weapon.c:1750-1761) and Unskilled for the rest of the role's table. Keep C's per-skill state (level, maximum, practice) inside `SkillTree` as new `#[serde(default)]` fields; add no `Hero` field.
- [ ] Until T2 removes their last caller, keep `SkillClass` (X0's alias), `SkillTree { skills, available_slots }`, `SkillLevel::Unskilled` and `nethacked_core::skills::{enhance_skill, skill_to_hit_bonus, skill_damage_bonus}` compiling with their current signatures. The review's repair pass deletes them.
- [ ] Practice through `use_skill` at C's call site in `hmon_hitmon_dmg_recalc` (uhitm.c:1494-1498). It runs only when `train_weapon_skill` is set, which `hmon_hitmon_weapon_melee` and `hmon_hitmon_barehands` set for a hit whose damage roll is above 1 (uhitm.c:946). The kick's call (dokick.c:122, martial arts only) is in sim-owned code: report it as a handoff line for S5.
- [ ] `#enhance` runs C's checks and advances a skill through `ActionAst::Enhance`. That is the engine path; T2 switches the terminal to it.
- [ ] Melee reads the weapon's skill from `item_skill_id`, not from the name. `resolve_combat` in `uhitm.rs` is over the size cap: split it first, in its own `split:` commit.
- [ ] `hitval` and `dmgval` in `src/weapon.rs`, with the object terms: `oc_hitbon`, blessed against undead and demons, silver, the large-monster and per-object bonus dice. `uhitm.rs` uses them, and K3 will.
- [ ] Tests (`crates/nethacked-sim/tests/skills_tests.rs`):
  - `new_valkyrie_skills`: a new Valkyrie (C's kit after X1) has spear and dagger at Basic and long sword at Unskilled with maximum Expert;
  - `practice_reaches_can_advance`: 20 hits whose damage roll is above 1, with a dagger at Unskilled, by a hero with a free slot (XL 2 or higher) and a role whose maximum allows it, make `can_advance` true; a hit that rolls 1 adds no practice; with no slot `can_advance` stays false and `could_advance` is true;
  - `enhance_spends_slots`;
  - `restricted_skill_never_advances`;
  - `blessed_weapon_bonus_against_undead`;
  - `large_monster_uses_large_dice`.
  - Replay `enhance` when O2 has it.
- [ ] Goldens: may move (melee to-hit and damage). Report the causes.
- **Report handoff:** skill API names for K2, K3 and A2; the kick's `use_skill` call for S5.

### Task K2: Wielding (Opus, lane `weapons`, after S2; merge S2's commit first)

**Files:** `crates/nethacked-sim/src/wield.rs` and its directory, `src/uhitm.rs` (the two-weapon attack and the Str scaling), `src/weapon.rs` and `src/skills/` (K1's), `crates/nethacked-core/src/skills.rs`, `i18n/src/weapons.rs`.

- [ ] Card `dowield`, `doswapweapon`, `doquiver_core`, `dotwoweapon`, `cant_wield_corpse` and `hitum`. Sheet:
  - `ready_weapon`, `wield_ok`, `weldmsg`, `can_twoweapon`, `untwoweapon`, `uwepgone`, `uswapwepgone`, `uqwepgone`;
  - `cant_wield_corpse` and `instapetrify` (the wield case);
  - the two-weapon part of `do_attack`, `hitum` and `known_hitum` (uhitm.c);
  - `hmon_hitmon_dmg_recalc` (the `twohits` and two-handed Str rule).
  `welded` and `set_twoweap` are S2's; call them.
- [ ] Call graph (`docs/parity/call-clusters.md`; `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m3-equipment.md --milestone M3`): also card and sheet `setuwep`, `wield_tool` (cluster M3-06) and `drop_uswapwep` (M3-05): they belong to this slice. `known_hitum` calls `attack_checks`, `double_punch`, `hitum_cleave` and `hmon_hitmon_poison` (U-61, shared with K3); `instapetrify` calls `selftouch` (M6-10): port what the rows need, stub the rest with its milestone on the gaps line.
- [ ] Wield anything C allows, with C's checks and texts:
  - a worn item;
  - a two-hander with a shield;
  - a cockatrice corpse bare-handed (stoning as C);
  - welding.
- [ ] `w -`, `x` (with C's swap and its time) and `Q`/`Q -` work. `WieldCount` and `QuiverCount` split the stack as `dowield` (wield.c:413-436) and `doquiver_core` (wield.c:579-640) do after a yes; A2 asks the questions.
- [ ] `X` toggles two-weapon combat with C's checks in C's order, and melee makes the second attack as C does.
- [ ] K1's handoff: set `BonusContext.twoweap` in `bonus_context` and in `uwep_skill_type`. Fill K1's not-modelled lines in `weapon.rs` with S2's item fields (findings F39): `oc_hitbon` in `hitval`, silver and leather against a thick hide in `dmgval`, and `bimanual` for the two-handed Str rule.
- [ ] Str scaling (uhitm.c:1463-1469): each two-weapon hit gets `(3 * |dbon| + 2) / 4` with dbon's sign, and a two-handed melee hit `(3 * |dbon| + 1) / 2`.
- [ ] Replace the moved `wield::wield` and `wield::quiver` bodies and the old quiver checks.
- [ ] Tests (`crates/nethacked-sim/tests/wield_tests.rs`):
  - `cursed_two_hander_welds` (Review Focus 2: `x` and `w -` give `weldmsg`'s text and take no time; `X` gives `can_twoweapon`'s);
  - `swap_takes_a_turn_and_swaps`;
  - `two_hander_with_shield_refused`;
  - `twoweapon_needs_a_two_weapon_form_and_two_one_handers`: `could_twoweap` on the role's monster entry first (a Wizard gets "Wizards aren't able to use two weapons at once."), then the empty-hand, suitable-weapon, one-handed and shield checks in C's order;
  - `cockatrice_corpse_bare_handed_stones`;
  - `wield_hands_and_empty_quiver`;
  - `wield_one_of_a_quivered_stack`;
  - `two_hander_str_bonus_is_three_halves`;
  - `twoweapon_str_bonus_is_three_quarters`.
  - Replay `wield-cursed` and `swap-and-twoweapon`.
- [ ] Goldens: may move. Report the causes.

### Task A1: Wear, put on, take off all, see-worn (Opus, lane `agent`, after S4; merge S4's commit first)

- [ ] Sheet `wear_ok`, `puton_ok`, `takeoff_ok`, `remove_ok`, `select_off`, `doprinuse` and the `dopr*` functions.
- [ ] Each command's item prompt offers what C's callback offers, with C's prompt text and its `[... or ?*]` letters.
- [ ] The ring-hand question.
- [ ] `A` shows C's menu.
- [ ] The see-worn commands print C's lines.
- [ ] `T` and the text name `takeoff` now send `ActionAst::TakeOff`; update `crates/nethacked-agent/tests/equipment_actions.rs`.
- [ ] The status line reads S1's predicates and shows `Strngl` while strangled.
- [ ] Tests (`crates/nethacked-agent/tests/wear_commands.rs`):
  - the prompts and offered letters for a Valkyrie with a spare ring;
  - `A` with three items;
  - `[` with nothing worn ("You are not wearing any armor.", TSV function `noarmor`);
  - `levitation_ring_shows_lev`: a worn ring of levitation shows `Lev` on the status line;
  - `strangulation_death_runs_end_flow_once`, at `AgentSession` (Review Focus 5).

### Task T1 and W1: Frontends, wear and put on (Sonnet, lanes `terminal` and `browser`, after A1; merge A1's commit first)

- [ ] Stage the items first: a leather armor and a ring of protection.
  - Browser: call the wasm `step('wish', '<item>')`.
  - Terminal: a scratch test (not committed) builds a Valkyrie `AgentSession`, adds the items with the `wish` text action, and writes `save_bytes()` to the terminal's save file (`crates/nethacked-tui/src/saves.rs` `save_path`). The pty run starts with that hero's name, and the terminal restores the save.
- [ ] Draw the new prompts and menus through the existing prompt and menu code. Add no game text.
- [ ] Run the Valkyrie in a pty (terminal) or a browser (Playwright, screenshots only under `.playwright-mcp/`, deleted afterwards) through: `W` the armor, `T` it, `P` the ring with the hand question, `R` it, `[`, `=`.
- [ ] Report the lines seen.

### Task S5: Property effects (Opus, lane `sim`, after S4)

**Files:** the turn loop (`moveloop.rs`, `turns.rs`), the regeneration code (`passive_regeneration.rs`), new `crates/nethacked-sim/src/props/effects.rs`, `actions/doors.rs` (the kick's practice call only), `i18n/src/equipment.rs`.

- [ ] Sheet:
  - `regen_hp` and `regen_pw` (allmain.c:625 and 600: Regeneration, Energy_regeneration, the amulet of magical breathing's +2, the sleep bonus `U_CAN_REGEN`);
  - `gethungry`'s accessory terms (Hunger, Slow digestion, Conflict, Regeneration, the ring and amulet charge);
  - `moveloop_core` (searching `dosearch0`; teleportitis `tele` and `scrolltele`, with teleport control's texts; warning `display_warning` where the screen allows);
  - `sleep_dialogue` and the Sleepy timeout;
  - `adjattrib` (sustain ability);
  - the paralysis and slowing sites with `Free_action`;
  - sleep resistance in `fall_asleep` callers;
  - see invisible and invisibility in what the engine draws;
  - telepathy when blind.
- [ ] Call graph (`docs/parity/call-clusters.md`; `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m3-equipment.md --milestone M3`): `scrolltele` calls `collect_coords`, `control_mon_tele`, `enexto_core` and `goodpos` (U-03); `sleep_dialogue` sits with the other timeout dialogues (M7-60). Card each; port what this slice's rows need; the rest is a stub with its milestone on the gaps line.
- [ ] Teleport control (spec, *Owner decisions* 3): with `Teleport_control`, print C's "Where do you want to be teleported?" and leave the hero in place, as when C's `getpos` is escaped (teleport.c:882-893). The question goes on the gaps line (M6).
- [ ] The kick's practice: add K1's `use_skill` call where the kick lands (dokick.c:121-122, martial arts only), from K1's handoff.
- [ ] Level teleport, polymorph and the monster-side readers go on the gaps line with M5, M6 or M7.
- [ ] Tests (`crates/nethacked-sim/tests/prop_effects_tests.rs`):
  - `regeneration_heals_each_turn`;
  - `energy_regeneration_predicate_feeds_regen_pw` (set through `set_intrinsic`);
  - `magical_breathing_amulet_adds_two_to_pw_roll`;
  - `restful_sleep_heals_one_more_while_asleep`;
  - `sleepy_timeout_runs_sleep_dialogue_and_falls_asleep`;
  - `slow_digestion_stops_base_hunger_but_ring_still_costs`: no base decrement; one point when `rn2(20)` is 4 (ring on the left hand) or 12 (right);
  - `hunger_ring_costs_one_more_on_even_draws`: with fixed `rn2(20)` draws from a tape, Hunger costs 1 more only on an even draw, plus the ring's own point at 4 (left hand) or 12 (right hand);
  - `free_action_resists_paralysis`;
  - `sustain_ability_blocks_loss`;
  - `teleportitis_teleports_at_random` (no control);
  - `teleport_control_asks_where_and_stays`;
  - `searching_finds_hidden_door`.
  - Replay `ring-regeneration-rest`.
- [ ] Goldens: may move. Report the causes.

### Task S6: Encumbrance (Opus, lane `sim`, after S5)

**Files:** `actions/stairs.rs` (`doup`), the pickup code in `actions/inventory.rs` (`handle_pickup`), `i18n/src/equipment.rs`.

- [ ] Sheet `near_capacity`, `calc_capacity`, `weight_cap` (Levitation sets the capacity), `lift_object` and its question (the prefixes `slightloadpfx`, `moderateloadpfx`, `nearloadpfx` and `overloadpfx` at pickup.c:67-70, read with `sed`), `doup`, and the levitation check on pickup.
- [ ] Call graph (`docs/parity/call-clusters.md`; `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m3-equipment.md --milestone M3`): `lift_object` calls `carry_count` (U-60). Card it; port it if the pickup question needs it.
- [ ] The stairs check is in `doup` only: `near_capacity() > SLT_ENCUMBER` gives "Your load is too heavy to climb the %s." (do.c:1326) and the turn passes. `dodown` has no load check.
- [ ] `pickup_question() -> Option<String>`: C's `lift_object` question for the next object `,` would lift, or `None`. C asks only when the lift goes past the larger of the current level and `pickup_burden`, whose default is Stressed (options.c:7207); the engine has no options, so it uses the default. A2 asks the question before sending `PickUp`; the sim itself never asks.
- [ ] Partial-stack pickup with C's count question is in scope only if C's `lift_object` asks it here. Otherwise it goes on the gaps line (M4, stacks).
- [ ] Tests (`crates/nethacked-sim/tests/encumbrance_tests.rs`):
  - `stressed_cannot_climb` (the turn passes);
  - `stressed_can_descend`;
  - `pickup_question_when_it_would_strain`: a lift that would leave the hero Strained gives `You have much trouble lifting <item>.  Continue?`;
  - `pickup_to_burdened_or_stressed_asks_nothing`;
  - `levitating_cannot_pick_up`.
- [ ] Goldens: may move. Report the causes.
- **Report handoff:** `pickup_question` for A2.

### Task K3: Throwing and firing (Opus, lane `weapons`, after K2)

**Files:** `crates/nethacked-sim/src/throw.rs` and its directory, `i18n/src/weapons.rs`. Remove the fixed values in `throw::fire` (X0 moved `handle_fire` there).

- [ ] Card `dothrow`, `dofire` and `throwit`. Sheet:
  - `throw_ok`, `ok_to_throw`, `throw_obj` (multishot, with the role, race and skill bonuses, and `shotlimit`), `canletgo`;
  - `throwit`, `throwing_weapon`, `thitmonst`, `tmiss`, and `hmon_hitmon` with its helpers `hmon_hitmon_weapon`, `hmon_hitmon_weapon_ranged`, `hmon_hitmon_misc_obj` and `hmon_hitmon_dmg_recalc` (the missile parts; `hmon` itself is only a wrapper in 5.0);
  - `breaktest`, `breakmsg`, `breakobj` (the objects the engine has);
  - `boomhit`, `toss_up`, `hurtle` (if the engine needs it; else a gap);
  - `throw_gold`, `splitobj`;
  - `bhit`, if the engine has no fitting path.
- [ ] Call graph (`docs/parity/call-clusters.md`; `python3 scripts/plan/call_clusters.py --compare docs/superpowers/plans/2026-12-11-m3-equipment.md --milestone M3`): also card and sheet `endmultishot`, `drop_ball`, `hitfloor`, `mhurtle`, `hurtle_step`, `mhurtle_step`, `in_out_region`, `should_mulch_missile`, `omon_adj`, `gem_accept` and `release_camera_demon` (clusters M3-04, M3-13, M3-15, M3-16): they belong to this slice; port each or stub it with its milestone on the gaps line. `throw_gold` (M5-19), `hmon` (M5-40) and `bhit` (M7-52) stay as the engine has them.
- [ ] `t` with C's count prefix as `shotlimit`: a cap on the volley, with `splitobj(obj, 1)` for each missile. Also: `f` with and without a quiver (C 5.0 `dofire`'s fill-the-quiver behaviour, and `fireassist`, on by default, which wields a carried launcher), launchers and ammunition, ammunition thrown by hand, range from weight and strength, landing, breakage of potions and glass where the engine has the object, the boomerang's path, and throwing up and down.
  - Mjollnir's return and artifact missiles are M7.
- [ ] `use_skill` for thrown and fired hits: the `hmd->thrown` branch of K1's call site (`weapon_type(skillwep)`, the launcher for launched ammunition). dothrow.c has no call of its own. `hitval` and `dmgval` come from K1's `weapon.rs`.
- [ ] Tests (`crates/nethacked-sim/tests/throw_tests.rs`):
  - `daggers_multishot_split_the_stack` (Review Focus 4);
  - `count_prefix_caps_the_volley`: a prefix larger than the stack throws at most the stack;
  - `throw_wielded_unwields_without_asking`: the wielded single weapon is thrown with no question and the hero is left empty-handed (dothrow.c:258-263);
  - `throw_welded_refused`: a welded weapon gives `canletgo`'s "You cannot throw something welded to your hand." ("hands" for a two-hander; do.c:680), nothing is thrown and no time passes;
  - `arrows_without_a_bow_are_thrown_by_hand`: "You aren't wielding a bow, so you throw your arrow by hand." (dothrow.c:1643), half range, one arrow, -4 to hit;
  - `fire_wields_a_carried_bow`;
  - `boomerang_returns`;
  - `throw_up_falls_on_head`.
  - Replay `throw-daggers`, `fire-arrows` and `throw-up`; check every new draw against `tests/oracle/dice/` where it is covered.
- [ ] Goldens: may move (the scripted `Fire` in the event-log family, `EXPECTED_LOGS`). Report the causes.

### Task A2: `#enhance`, throw, fire, stack and pickup questions, dumplog skills (Opus, lane `agent`, after K3 and S6; merge both commits first)

- [ ] Sheet:
  - `enhance_weapon_skill` (its menu and texts);
  - `throw_ok`, and `ready_ok` (update the existing port in `crates/nethacked-agent/src/filters.rs` for `uswapwep` and `u.twoweap`, wield.c:300-306);
  - `dowield` and `doquiver_core` (their stack questions, wield.c:413-436 and 579-640, read with `sed`);
  - `show_skills` and `add_skills_to_menu` (weapon.c:1306 and 1229; `dump_everything` calls `show_skills` at end.c:602). The row format strings are not in a sheet or the TSV: read them with `sed` at weapon.c:1277-1297 and use the non-wizard branch.
- [ ] `#enhance` shows C's menu and advances through `ActionAst::Enhance`.
- [ ] `t` takes its count from the command prefix as C's `shotlimit`, asks for the item ("What do you want to throw? [...]"), then the direction. A count typed at the item prompt follows getobj's rule (invent.c:2028-2047): above 1 for anything but gold it gives "You can only throw one at a time." (or "You only have <n> and can only throw one at a time.") and asks again. The wielded weapon's letter is not suggested (`throw_ok`, `GETOBJ_DOWNPLAY`). `f` with an empty quiver follows C.
- [ ] `w` and `Q` ask C's stack questions before the action and send `WieldCount`/`QuiverCount` or `Wield`/`Quiver` by the answer.
- [ ] `,` asks S6's `pickup_question` before sending `PickUp`; `n` or `q` sends nothing.
- [ ] The dumplog gains C's skills section. Report `rows: flow-ui.md "Dumplog" -> 🟡 a caster's spell lines (M7); the gamelog and the start time (M8)`; Cw applies it.
- [ ] Tests (`crates/nethacked-agent/tests/weapons_commands.rs`):
  - the enhance menu for a Valkyrie after practice;
  - `t` with a count prefix, and an item count refused (Review Focus 4);
  - `w` on a quivered stack asks C's question and wields one;
  - `,` asks before a lift that would strain;
  - the dumplog skills section.

### Task T2 and W2: Frontends, weapons (Sonnet, lanes `terminal` and `browser`, after A2; merge A2's commit first)

- [ ] Stage the items as in T1 and W1: 3 daggers, a second one-handed weapon and a ring of levitation.
- [ ] Terminal: remove `show_enhance_modal` and its direct world call; `#enhance` uses the engine's menu.
- [ ] Both: run a Valkyrie through `x`, `X`, `t` with daggers, `f` with an empty quiver, `#enhance`, and the ring of levitation's float up and down. Report the lines seen.

### Task Cw: Wave chore (Haiku, main checkout, after each wave's merges)

The orchestrator gives you the wave's `rows:` lines.

- [ ] **Step 1.** Apply them to `docs/parity/*.md`; change only status cells and notes, and keep evidence columns to code names. Write a status cell exactly as `✅ PRESENT` or `🟡 PARTIAL`. Each line starts with its slice id: `X0`, `S*`, `K*` and `A*` lines are the engine, `T*` the terminal, `W*` the browser, `O*` the oracle. A row is `✅ PRESENT` when the engine reports it done and both frontends report it done, or when the engine line says `(engine only)`; otherwise `🟡 PARTIAL` with the notes joined (an engine-only `done` reads "frontends pending").
- [ ] **Step 2.** Regenerate: `python3 scripts/extract/c_logic.py --join`, `python3 scripts/parity-summary.py`, `python3 scripts/behaviour-coverage.py`, `python3 scripts/plan/call_clusters.py`.
- [ ] **Step 3.** `git add docs/parity data/nethack-5.0/logic-index.json`.
- [ ] **Step 4.** `python3 scripts/parity-summary.py --check`, `python3 scripts/behaviour-coverage.py --check`, `python3 scripts/extract/c_logic.py --check`, `python3 scripts/plan/call_clusters.py --check` and `bash scripts/check-doc-links.sh` pass.
- [ ] **Step 5.** If anything is staged, commit as `docs: parity rows after wave <n>`; otherwise report "nothing to commit". Report the new row totals in one line.

### Task R: Review, repair, pull request (orchestrator)

1. Run a find-then-refute Workflow on Fable over `git diff main...feat/m3`, in four areas:
   - properties and worn state;
   - wear and accessories;
   - weapons;
   - commands and frontends.
   Each finder gets the logic map and the TSV. Each finding is checked by a refuter that reruns its input. Save the result to `~/.cache/nethacked-m3/reports/R.json`.
2. Give each lane one repair agent with its confirmed findings. The `weapons` repair agent also deletes what nothing calls after T2: `SkillClass`, `enhance_skill`, `skill_to_hit_bonus` and `skill_damage_bonus` in `nethacked_core::skills`, and the old skill helpers in `nethacked-data` (`starting_skills` with its private helpers, `ItemDef::weapon_skill`). It may edit `nethacked-data` and `nethacked-pack` for this only.
3. Merge, run the whole local check, run Cw, push.
4. Open the PR into `main` as the owner. Its body lists:
   - the exit rows;
   - the moved parts with their milestones;
   - every golden change with its cause;
   - the review's results;
   - the spec's *Owner decisions* and how each was applied.
   Merge it when CI is green.

### Task V: Release v0.6.0 (orchestrator)

1. Bump all 12 crates to 0.6.0 and run `cargo update -w`. Update the roadmap's Done table, restate the roadmap's M3 exit row by row as in the spec ("Polymorph breaking armor" stays for M7), and update the status board. Open the release PR and merge it when CI is green.
2. Create the annotated tag, then `gh release create --verify-tag` with notes in the v0.5.1 style.
3. Run `scripts/build-cf.sh` and a local Playwright smoke test of `deploy/cloudflare/dist`: pick a role, `W`, `P`, `t`, `#enhance`, `#quit`.
4. Run `cd deploy/cloudflare && npx wrangler deploy` and check the live `nethacked-build` meta.
5. Post a hub progress note, then remove the worktrees and `lane/*` branches.
