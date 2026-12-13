# M5a Living Monsters Implementation Plan

> **For agentic workers:** this plan is run by the *Run protocol* below. One
> orchestrator dispatches batch agents, and a review runs after every gate. Do not
> wrap tasks in a per-task review loop. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Deliver roadmap part M5a (v0.8.0): monsters that see, move, sleep,
appear, carry, die and grow as in C, and the pet.

**Architecture:**
- **Seams first (Sonnet).** X0 extracts C's data on species. X1 adds the monster's state, one function that walks the monsters in C's order, and a stub with a fixed signature for every function that one lane calls in another. X2 switches the present walks to that order.
- **The oracle records calls.** A trace carries its level, its monsters, and the state before and after single calls of a C function. A function ported in wave 1 is compared with C before the turn that calls it exists.
- **Wave 1 (Opus), four lanes:** sight and names, reach and step, creation, belongings.
- **Wave 2 (Opus), four lanes:** the turn, death and growth, the pet, travel and waking. The old turn is deleted here.
- **Wave 3:** the pet's attacks, naming a monster, wiring, frontends, cleanup.

**Tech stack:** Rust workspace (cargo), Python 3 standard library, the C oracle kit (`scripts/oracle/`, local only), wasm-pack, browser ES modules.

**Spec:** [`docs/superpowers/specs/2026-12-13-m5a-monsters-design.md`](../specs/2026-12-13-m5a-monsters-design.md).
**Worker rules:** [`docs/workflow.md`](../../workflow.md).

## Global Constraints

**Branches and C source:**
- The milestone branch is `feat/m5`, cut from `main` at the v0.7.0 release. Only it is pushed.
- Lanes work in `.worktrees/<lane>` on `lane/<lane>`, each with a symlink `NetHack-5.0.0` to the C tree of the main checkout (`$NETHACK_SRC`). The tree is read-only and never committed.
- Only the oracle kit builds or runs C, and it patches its own copy.

**Models** (a hook checks the `Agent` description):
- **Opus ports C:** every S, N, W, C, G, T1–T2, D, P and V card, and A1. The description starts `M5 batch <name>`; a repair's starts `M5 repair <lane>`.
- **Sonnet:** X0 to X3, O5, F1, F2, A2, T3, B1, Z1, the golden agent, merge conflicts.
- **Haiku:** Cw.
- **Reviews** run on Opus until 2026-12-18 and on Fable from then on. The description contains `review`.
- The orchestrator writes plans itself. A denied dispatch means another model, not another description.

**What an agent must not do:**
- Stop a process by name or pattern (`pkill`, `killall`). Stop only what you started, by task id or PID.
- Open a browser with a window: no Playwright, DevTools or Chrome extension tools, no `open`. Only Chrome with `--headless=new` and its own `--user-data-dir`.
- Write into `NetHack-5.0.0`, push, or run `git stash`.

**Reading C:**
- `python3 scripts/extract/c_logic.py --card <function>`, then `--sheet <function>` for every function on your **Ports** line, and `sed` on the C file for what a sheet leaves out (macros, statics, a function with no draw or message).
- Start each port from `python3 scripts/plan/sheet_skeleton.py <function>`. Every draw, branch and message stays, in C's order, or becomes `// not modelled: <what> (<milestone>)`.
- Messages come from `data/nethack-5.0/logic-messages.tsv`, confirmed with `sed -n` on the C line. Never from memory.
- A species question is asked through X0's generated predicates, never by a name or a hand-written list.
- A test's expected value is read from C too, not from what players know about the game.
- The report's `tools:` line lists the functions carded and sheeted, the message lookups and the traces replayed.

**API rules:**
- After X1, no engine task adds a field of the monster's state, an `ActionAst` variant or a C extraction. Stop and report; the orchestrator runs a Sonnet task for it on lane `sim`.
- A task fills X1's stubs and keeps their signatures. One that does not fit: stop and report.
- MCP, JSON-RPC, GraphQL and wasm `step` keep working.

**Monster rules** (new in M5):
- Product code makes a monster only through `makemon`. `create_monster_record` makes *staged* monsters, for tests and the `stage` action.
- Every walk over the monsters of the level uses `fmon()` (C's order, newest first) or a snapshot of it where C takes one.
- `hp == 0` is C's `DEADMONSTER`. A dead monster stays in the walk until `dmonsfree`.
- No text is built from a monster's `name` field: N1's functions name it.

**Goldens** (`crates/nethacked-agent/tests/golden_determinism.rs`):
- X0, X1, X3, O5, A2, T3, B1 and Z1 must not move one. X2 moves them for one cause, the order of the walk.
- Engine cards may. A lane updates the values in its worktree with `python3 scripts/update-goldens.py`, and its report gives each family's old value, new value and cause, proven by taking the change back locally.

**Game text:** it comes from the engine, in English and Ukrainian, as `impl Messages` functions in the lane's own file. Frontends hold no game text and no rules. English is exactly C's.

**Code rules:**
- Tables are never typed by hand (`scripts/check-no-static-tables.sh`, `scripts/find-data-copies.py --check`).
- A function is at most 60 lines, a product file at most 500. A touched file over the cap ends no longer than it started; pay with a `split:` commit. `python3 scripts/check-code-shape.py --base origin/main`.
- Saves need no backward compatibility.
- New code cites C at function level: `// C: monmove.c m_move`.

**Checks:**
- A task ends with `cargo fmt --all --check`, clippy and the tests of the crates it touched, then its commit.
- A batch ends with the new `bash scripts/check-lane.sh` on a clean tree: the crates it changed and those that depend on them. `scripts/check-all.sh` runs once, at the gate (owner, 2026-12-13).

**Commits:** `feat: <task id> <what>` (or `fix:`, `split:`, `test:`, `docs:`), ending with the attribution lines your harness gives you.

## Batching

C lines are `end - line + 1` of the functions on a card's **Ports** line, as `python3 scripts/plan/engine_map.py --plan docs/superpowers/plans/2026-12-13-m5a-monsters.md --size --card <ids>` prints them.

| Wave | Batch | Lane | Tasks (C lines) | C lines | Model | Starts |
|---|---|---|---|---:|---|---|
| 0 | Seams | `sim` | X0 → X1 → X2 | – | Sonnet | after Prep |
| 0 | Oracle | `oracle` | O5 | – | Sonnet | after Prep |
| 0 | Loader | `oracle` | X3 | – | Sonnet | after O5's and X1's commits |
| 1 | Sight | `sight` | S1 (1,152) → N1 (682) | 1,834 | Opus | after gate 0 |
| 1 | Walk | `walk` | W1 (840) → W2 (862) | 1,702 | Opus | after gate 0 |
| 1 | Create | `create` | C1 (752) → C2 (546) → C3 (729) | 2,027 | Opus | after gate 0 |
| 1 | Gear | `gear` | G1 (694) → G2 (428) → G3 (593) | 1,715 | Opus | after gate 0 |
| 2 | Turn | `turn` | T1 (488) → T2 (1,177) | 1,665 | Opus | after gate 1 |
| 2 | Death | `death` | D1 (928) → D2 (939) | 1,867 | Opus | after gate 1 |
| 2 | Pets | `pets` | P1 (874) → P2 (1,039) | 1,913 | Opus | after gate 1 |
| 2 | Travel | `travel` | V1 (1,159) → V2 (557) | 1,716 | Opus | after gate 1 |
| 3 | Fight | `turn` | P3 (465) → A1 | 465 | Opus | after gate 2 |
| 3 | Wiring | `agent` | A2 | – | Sonnet | after A1's commit |
| 3 | Frontends | `terminal`, `browser` | T3 · B1 | – | Sonnet | after A2's commit |
| 3 | Cleanup | `sim` | Z1 | – | Sonnet | after P3's commit |

F1 runs at gate 1 and F2 at gate 2 (Sonnet, main checkout). Cw runs at every gate.

**Lanes of wave 1 share no product file.** X1 makes that so: it splits sight and the first level's monsters out of `world.rs`, and gives every card its own modules.

## Lane ownership

- `sim` (X0, X1, X2, Z1): the files those cards list.
- `oracle`: `scripts/oracle/`, `tests/oracle/`, `crates/nethacked-sim/src/oracle.rs` and the new `crates/nethacked-sim/src/oracle/`.
- `sight`: the new `crates/nethacked-dungeon/src/vision.rs`, `crates/nethacked-dungeon/src/fov.rs`, the new `crates/nethacked-sim/src/sight.rs` and `src/sight/`, the new `crates/nethacked-sim/src/monnam.rs`, the new `crates/nethacked-i18n/src/monnam/`. For N1, also every place that names a monster by hand: the `monnam` helper of `crates/nethacked-i18n/src/lib.rs`, `crates/nethacked-i18n/src/{weapons,equipment,hero,discoveries}/`, and in `crates/nethacked-sim/src/`: `throw/`, `ad_effects.rs`, `ad_effects/`, `mhitu_effects.rs`, `combat/kill_line.rs`, `uhitm/`, `actions/{movement,wish}.rs`, `actions/wand/effects.rs`, `wear/delay.rs`, `identify/by_theft.rs`, `peace.rs` (its `monnam_article` only).
- `walk`: the new `crates/nethacked-sim/src/monmove.rs` and `src/monmove/`, the new `crates/nethacked-i18n/src/monster_lines/walk.rs`.
- `create`: the new `crates/nethacked-sim/src/makemon.rs` and `src/makemon/`; `crates/nethacked-sim/src/{placement,monster_generation}.rs`, `crates/nethacked-sim/src/actions/wand/creation.rs`, the two spawn functions and the room filling of `crates/nethacked-sim/src/actions/stairs.rs`, `spawn_random_at` in `crates/nethacked-sim/src/actions/wand_legacy.rs`, `crates/nethacked-data/src/generation.rs`, `crates/nethacked-sim/src/mkobj/species.rs` (its choice by class only), the new `crates/nethacked-i18n/src/monster_lines/create.rs`.
- `gear`: the new `crates/nethacked-sim/src/mgear.rs` and `src/mgear/`, the new `crates/nethacked-i18n/src/monster_lines/gear.rs`.
- Tests: each task adds its own new files. No lane edits another lane's test before F1, except a test its own change breaks, only to follow the change, listed in the report.

## Run protocol (orchestrator)

As in the [M4 plan](2026-12-11-m4-identification.md) (*Tick*, *Cross-lane edge*, *Dispatch*, *Strings*, *Failure*, *Gate*, *Gate review*, *Plan edits*, *Restart*), with these values and changes:
- Branch `feat/m5`, tags `m5-gate-<n>`, reports in `~/.cache/nethacked-m5a/reports/`, trailers in `~/.cache/nethacked-m5a/trailers.txt`.
- Briefs: `python3 scripts/plan/brief.py --plan docs/superpowers/plans/2026-12-13-m5a-monsters.md --card <ids> --lane <lane> --model <model>`, used verbatim. X1's handoff (every stub with its file and signature) goes into each brief of wave 1.
- Before the merges of a gate: `python3 scripts/plan/lane_collisions.py m5-gate-<n-1> lane/<a> lane/<b> ...`.
- Merge: `bash scripts/plan/merge-lane.sh <lane> "<what>" <trailers file>`.
- Gate 0 compares with `main`.
- At most five batch agents at once, at most four finders and four refuters in a review.
- A batch may begin as soon as its *Starts* condition holds, also while another batch of the earlier wave is still open. Nothing waits for a review.
- After each gate: goldens explained cause by cause, rows through `apply_rows.py`, `pipeline_metrics.py` into `docs/pipeline-metrics.md`, build directories freed with `clean_targets.py`.

**Prep:**
- [ ] Merge `lane/tools`: the new lane check, the tools that follow the current milestone, the headless smoke test.
- [ ] Review this plan and the spec with a find-then-refute Workflow and fix what it confirms.
- [ ] Worktrees `sim` and `oracle` with their symlinks.
- [ ] The board in `docs/status.md`.

## Review Focus

Inputs the spec implies and a person will meet. Each has a test in the card in brackets, and every gate review reads this list.

1. **A monster that cannot see the hero does not know where the hero is.** It strikes at the wrong square for an invisible or displaced hero, and behind a corner it walks to the last place or follows tracks. [W2, T2]
2. **A closed door.** An animal stops, an orc opens it, a giant breaks it, a fog cloud flows under it, a locked one needs a key. No one steps diagonally through a doorway. [W1, T1]
3. **The hero in a lit hall, in the dark, in a pit, blind, behind a boulder.** What is drawn and what is remembered is C's. [S1]
4. **A new game.** The first level has C's share of monsters, the pet stands next to the hero, the same seed gives the same game, and a save taken on turn 1 restores it. [C1, P1]
5. **What a monster carries is not lost.** It falls when the monster dies, follows it to another level, and is named without telling what the hero does not know. [G1, D1, V1]
6. **A pet left behind** for a hundred turns is hungry, may be wild, and its place on arrival is free. [P2, V1]
7. **Two monsters in one corridor.** They never share a square and never swap unless C displaces them. [W2, P3]
8. **A mimic** looks like a door or an object until touched, and `;` does not tell. [C2, V2]
9. **A shapeshifter dies** in another shape: the corpse and the count are C's. [D1, D2]
10. **A monster's name in both languages:** seen, unseen, named, invisible, saddled, tame. [N1]

---

## Wave 0

### Task X0: Species data from C (Sonnet, lane `sim`)

X0 extracts and generates. It ports no logic and moves no golden.

**Files:** `scripts/extract/c_tables.py`, `scripts/extract/gen_rust.py`, the new `scripts/extract/gen_mondata.py` and its test under `scripts/tests/`; TOML files in `data/nethack-5.0/`; `crates/nethacked-data/src/generated/`, the new `crates/nethacked-data/src/mondata.rs`, `crates/nethacked-data/src/ruleset.rs` (`MonsterDef` and its constructor only), `crates/nethacked-data/src/lib.rs`; the new `crates/nethacked-types/src/circles.rs` (generated) and `crates/nethacked-types/src/lib.rs` (its `mod` line); the new `crates/nethacked-data/tests/m5_mondata.rs`.

**Interfaces produced:**
- `MonsterDef` gains `mr: u8`, `resists: MResist`, `conveys: MResist` and `color`, and `flags1`, `flags2`, `flags3` as words with C's bits. The text flags stay for packs; a pack's definition gets its words from them.
- `nethacked_data::mondata`: one function per macro of `include/mondata.h` that takes only a `permonst *`, with C's name in snake case, as `fn nohands(m: &MonsterDef) -> bool`. Macros that take a `struct monst *` or read game state (`grounded` reads `has_ceiling`) are not generated; the file's head lists them, for the cards that need them.
- `nethacked_data::monster_tables`: `RWEP`, `PWEP`, `ARWEP` (weapon.c:498-514), `HWEP` (weapon.c:691), `MIMIC_SYMS` and `FURNSYMS` (C `syms` and `furnsyms`, makemon.c:2385, makemon.c:2491), `GHOSTNAMES` (do_name.c:759). C's `grownups` is there already (`nethacked_data::object_tables::GROWNUPS`, from M4): use that one.
- `SHTYPES` in the same module: C `shtypes` (shknam.c:209), with each shop's name, class, share and its list of goods. C2 reads it for a mimic in a shop; shops themselves are M5c.
- `CIRCLE_DATA` and `CIRCLE_START` (C `circle_data`, vision.c:27; `circle_start`, vision.c:53) in a generated file of `nethacked-types`, beside `crates/nethacked-types/src/c_defines.rs`, because the dungeon crate reads them and does not depend on `nethacked-data`.

- [ ] Extend the extraction with `c_array`.
- [ ] Write the generator. It parses the macro's body: flag tests on `mflags1..3`, `msize`, `mlet`, comparisons with `&mons[PM_X]`, `attacktype` and `dmgtype`, calls of other macros, `&&`, `||`, `!`, `?:`. It stops with the macro's name on anything else; nothing is guessed.
- [ ] `--check` of each generator passes and runs in `scripts/check-all.sh` beside the others.
- [ ] Tests (`m5_mondata.rs`): C's `mr` of a titan (70), a rock mole (20) and a grid bug (0); a grid bug resists shock and poison; `nohands` is true for a jackal and false for an orc; `tunnels` and `needspick` for a dwarf and a rock mole differ in `needspick`; `HWEP` starts with a corpse and ends with a worm tooth; `SHTYPES` starts with the general store; the circle of radius 1 is 1, 1. X3 compares every predicate with C's own answers.
- **Report handoff:** the list of generated predicates, the macros left out, each table's name.

### Task X1: State, order and seams (Sonnet, lane `sim`, after X0)

X1 adds state and seams. Every default keeps today's behaviour; no golden moves. It ports no C logic.

**Files:**
- `crates/nethacked-arena/src/lib.rs`, the new `crates/nethacked-arena/src/mon_state.rs`, and the 28 `ActorRecord {` literals (15 of them in `crates/nethacked-sim/tests/simulation_tests.rs`);
- `crates/nethacked-sim/src/world.rs` (two `split:` commits: `compute_perception` moves to the new `crates/nethacked-sim/src/sight.rs` with `canseemon`, `canspotmon`, `sensemon` and `tp_sensemon` from `crates/nethacked-sim/src/props/effects.rs`; the monsters of the first level move to the new `crates/nethacked-sim/src/makemon/first_level.rs`), `crates/nethacked-sim/src/lib.rs`;
- the new modules of every wave 1 and wave 2 card, with stubs;
- `crates/nethacked-data/src/roles.rs` (`CharacterConfig`), `scripts/plan/c_rust_map.toml`, the new `crates/nethacked-sim/tests/m5_seams.rs`.

**Interfaces produced:**
- `ActorRecord.mon: MonState`, with `Default`. C's fields of `struct monst` (monst.h:96) that the record lacks: `m_id`, `cham`, `mux`, `muy`, `mtrack` (4), `mappearance`, `m_ap_type`, `mintrinsics`, `mextrinsics`, `seen_resistance`, `minvis`, `invis_blkd`, `perminvis`, `mundetected`, `mcansee`, `mblinded`, `mspeed`, `permspeed`, `mrevived`, `mcloned`, `mavenge`, `mfleetim`, `msleeping`, `mstun`, `mfrozen`, `mcanmove`, `mconf`, `mtrapped`, `isshk`, `isminion`, `isgd`, `ispriest`, `iswiz`, `meverseen`, `mspotted`, `mwandexp`, `mgenmklev`, `mstrategy`, `mgoal`, `mtrapseen`, `mlstmv`, `mw`, `misc_worn_check`, `weapon_check`, `meating`, `mgivenname`, `mcorpsenm`, and `edog: Option<Edog>` with C's fields (mextra.h:172). `mcansee` and `mcanmove` default to true. What the record already has (`movement`, `tameness`, `is_peaceful`, `is_fleeing`, `is_cancelled`, `mspec_used`, `malign`, `sex`) is not copied.
- `EntityArena` gives each actor a birth number when it is spawned, as `next_link` does for items. `SimulationWorld::fmon() -> Vec<ActorId>`: the monsters of the level, highest birth number first, the dead included until they are freed. A level that comes back from `stored_levels` keeps its order; a monster that arrives from elsewhere is newest (C `mon_arrive` puts it at the head).
- `SimulationWorld.births: BTreeMap<MonsterSpeciesId, u8>` (C `mvitals[].born`), `utrack` (C's ring of `UTSZ` squares, track.c:9, with its count and its place), `migrating` (C `migrating_mons`), `in_mklev: bool`.
- `CharacterConfig.pettype: PetType { None, Dog, Cat, Any }`, default `None`. Nothing reads it before P1.
- **Stubs.** Each lives in the module of the card in brackets and is replaced by it. "Today" means a thin call of the present code.

| Stub | Card | Body until then |
|---|---|---|
| `couldsee(c)`, `cansee(c)`, `m_cansee(mon, c)`, `m_canseeu(mon)` | S1 | today's field of view |
| `mon_view(id) -> MonView`; in i18n `mon_nam`, `monnam_cap`, `a_monnam`, `y_monnam` over `&MonView` | N1 | today's `monnam` |
| `mfndpos(mon, flag) -> Vec<MonSquare>`, `mon_allowflags(mon)`, `onscary(c, mon)`, `can_carry(mon, item) -> i32`, `settrack()` | W1 | empty, no flags, `false`, 0, nothing |
| `set_apparxy(mon)`, `m_move(mon, after, events) -> MMove` | W2 | `mux`, `muy` are the hero's square; `MMove::Nothing` |
| `postmov(mon, from, mmoved, seen, events) -> MMove` | T1 | returns `mmoved` |
| `dog_move(mon, after, events) -> MMove` | P2 | `MMove::Nothing` |
| `makemon(species: Option<M>, at: Option<Coord>, flags: MmFlags, events) -> Option<ActorId>` | C1 | today's creation |
| `set_mimic_sym(mon)`, `rndmonst() -> Option<M>` | C2 | nothing; today's choice |
| `m_initweap(mon)`, `m_initinv(mon)` | C3 | nothing |
| `mpickobj(mon, item) -> bool`, `which_armor(mon, slot)`, `m_dowear(mon, creation, events)`, `mon_set_minvis(mon)`, `mon_adjust_speed(mon, adjust, item)`, `can_saddle(mon)`, `put_saddle_on_mon(item, mon)` | G1 | the item gets `CarriedBy(mon)`; `None`; nothing |
| `mon_wield_item(mon, events) -> bool`, `select_rwep(mon)` | G2 | `false`, `None` |
| `mpickstuff(mon, events) -> bool` and the `meat…` family | G3 | `false` |
| `mondead(mon, events)`, `mondied(mon, events)`, `xkilled(mon, flags, events)` | D1 | today's death |
| `newcham(mon, to, flags, events) -> bool` | D2 | `false` |
| `rloc(mon, flags, events) -> bool`, `mnexto(mon, flags, events)` | V1 | today's `teleport_theft_attacker` |
| `wakeup(mon, via_attack, events)`, `hideunder(mon) -> bool`, `maybe_unhide_at(c)` | V2 | today's anger; `false`; nothing |
| `mattacku(mon, events) -> MAttk`, `mattackm(attacker, defender, events) -> MAttk` | M5b | today's attack code; the result has C's bits `M_ATTK_HIT`, `M_ATTK_DEF_DIED`, `M_ATTK_AGR_DIED`, `M_ATTK_AGR_DONE` (monattk.h:108) |
| `find_defensive(mon, tryescape) -> bool`, `find_misc(mon) -> bool` | M5b | `false` |
| `mintrap(mon, events) -> MTrap` | M6 | not caught |

- `MmFlags`: C's `MM_*` and `GP_*` bits (hack.h:1148-1175). `MMove`: `Nothing`, `Moved`, `Died`, `Done`, `NoMoves` (hack.h:1322-1326).

- [ ] The state, the birth number, the stubs and the empty modules, in that order, each its own commit. `settrack()` is called where C calls it, once per turn after the hero's movement is allotted (allmain.c:242). `c_rust_map.toml`: an atom for each new field and each stub, under `[field."struct monst *"]`, so that the skeletons of wave 1 arrive mapped (`python3 scripts/tests/test_c_rust_map.py`).
- [ ] Tests (`m5_seams.rs`):
  - `new_monster_state_is_awake_and_sighted`;
  - `fmon_is_newest_first_also_after_a_slot_is_reused`;
  - `fmon_keeps_its_order_across_save_and_across_a_level_change`;
  - `a_new_game_by_default_has_no_pet`.
- [ ] Goldens must not move.
- **Report handoff:** every field, stub and module with its file and signature. The briefs of wave 1 carry it.

### Task X2: The present walks in C's order (Sonnet, lane `sim`, after X1)

**Files:** `crates/nethacked-sim/src/{monster_turn,turns,occupation,world,sight}.rs`, `crates/nethacked-sim/src/identify/by_detect.rs`, `crates/nethacked-sim/src/combat/kill_line.rs`, `crates/nethacked-sim/src/actions/{religion,items}.rs`, `crates/nethacked-agent/src/session.rs`, `golden_determinism.rs`.

- [ ] Every loop over `arena.actors` that visits the level's monsters goes over `fmon()`. `by_detect.rs` reverses ids today to imitate C's order: it uses `fmon()` too. A lookup by square or id is not a walk and stays.
- [ ] Test: `two_jackals_act_newest_first`.
- [ ] Goldens: they move for this one cause. Show it: with `fmon()` sorted by id they return to the old values.
- **Report handoff:** any walk left over `arena.actors`, with the reason.

### Task O5: The kit records levels, monsters and calls (Sonnet, lane `oracle`)

**Files:** `scripts/oracle/{rnglog.patch,driver.c,record.py,README.md}`, `scripts/oracle/scenarios/`, `tests/oracle/traces/`, the new `tests/oracle/mondata/`, the new `tests/oracle/sight/`, `tests/oracle/README.md`.

- [ ] **A `level` block** when recording starts: for each square its `typ`, light, `doormask` and `seenv`; traps (`ttyp`, square, seen); floor objects with `o_id`, `otyp`, quantity, blessing, enchantment, erosion, corpse species, in pile order; stairs; the level's flags that the functions read (`noteleport`, `shortsighted`, `has_temple`, `rndmongen`). Rows of the map are packed, so that a block stays under 10 KB.
- [ ] **A `mon` line** per monster, in the order of `fmon`, with the fields X1 lists, the pack (as objects) and `edog`. All of them when recording starts; later only lines that changed, and `mongone <m_id>` for one that left the list. A `hero` line the same way: square, hit points, level, the properties the functions read (invisible, displaced, blind, conflict, stealth, protection from shape changers), and the tracks.
- [ ] **A scenario key `@turns`**: the changed lines once per turn, after `mcalcdistress`.
- [ ] **A scenario key `@calls <function>...`**: before each call of the named C functions the changed lines, then `call <function> <m_id>`; after it the changed lines, then `ret <function> <value>`. Draws and messages stay between them. Supported: `mfndpos` (its squares and their `info` follow as `poss` lines), `set_apparxy`, `m_move`, `postmov`, `dog_move`, `m_dowear`, `mon_wield_item`, `mpickstuff`, `onscary`, `makemon`, `newcham`, `mon_arrive`.
- [ ] **A scenario key `@pet dog|cat|none`**; today's `pettype:none` stays the default.
- [ ] **Tables.** `mondata`: every macro X0 generates over every species, one row per species. `sight`: on three maps (a lit room with a pillar and a door, a dark room with corridors, a maze), from ten squares each, the rows of `couldsee`, `cansee` and lit squares, and the same for a hero who is blind, in a pit, with a lamp, and next to a boulder.
- [ ] **Traces** of the spec's Part 9. For wave 1 first: `walk-room`, `walk-corridor`, `walk-unseen` (the hero invisible, then displaced), `walk-doors`, `makemon-all` (one of every species, `@calls makemon`), `makemon-random` (300, company included), `startup-*` with a dog and with a cat, `items-wear`, `items-wield`, `items-pickup`, `names-monsters`. Then the others. A `startup` trace keeps the step `makedog`.
- [ ] Level setup takes `des.level_flags("noflip", "nomongen")`: with `mongen = false` the C code makes no monster at all (`scripts/oracle/README.md`).
- [ ] A trace stays under its scenario's cap (200 KB unless it names another). Old traces are not recorded again.
- [ ] If C cannot stage a scenario, say so in the report and the README, and record nothing for it.
- **Report handoff:** the format of each new line, each trace with what it covers, and what could not be recorded.

### Task X3: The loader of monster traces (Sonnet, lane `oracle`)

Starts after the commits of O5 and X1; the orchestrator merges X1's into the worktree.

**Files:** `crates/nethacked-sim/src/oracle.rs` (the parser's new events), the new `crates/nethacked-sim/src/oracle/{level,monsters,calls}.rs`, the new `crates/nethacked-sim/tests/oracle_loader.rs`, the new `crates/nethacked-data/tests/mondata_oracle.rs`.

**Interfaces produced:**
- `world_from_trace(&Trace) -> SimulationWorld`: the level, floor objects, hero and monsters with their packs and C ids, in C's order.
- `mon_diff(&SimulationWorld, &MonLine) -> Vec<String>`: the fields of a monster that differ from its trace line, by name.
- `replay_calls(&Trace, function, f) -> CallReport`: for every `call`, set the state from the lines before it, attach its draws, run `f`, then compare the return value, the draws used, the messages and the changed lines. It goes on after a difference: the report counts the calls and lists the differences.
- `replay_turns(&Trace) -> TurnReport`: plays the hero's commands and compares after each turn. The first difference gives its turn and monster.

- [ ] A field the engine cannot hold yet is a line in the report's list of skipped fields, never a silent pass.
- [ ] Tests: a level and its monsters make the same block again when written back; `mon_diff` finds a planted difference in each field; every generated predicate of X0 equals the `mondata` table for all 383 species.
- [ ] Goldens must not move.
- **Report handoff:** how a card calls each function, with one example.

**Gate 0:** merge `sim` and `oracle`, `check-all.sh`, goldens with X2's cause, push, CI, tag, review.

---

## Wave 1

Each card replays its traces with X3's functions: the report gives the number of calls, how many agree and why the others do not. A call that enters a stub of another card is counted apart.

### Task S1: What the hero sees (Opus, lane `sight`)

**Ports** `clear_path`, `_q1_path`, `_q2_path`, `_q3_path`, `_q4_path`, `right_side`, `left_side`, `view_from`, `vision_recalc`, `does_block`, `howmonseen`, `block_point`, `unblock_point`, `recalc_block_point`, `do_light_sources`.

**Files:** see *Lane ownership*; tests in the new `crates/nethacked-sim/tests/sight_tests.rs`.

- [ ] The dungeon crate gets the geometry over a grid of clear squares: the view, the clear path and C's circles (vision.h:60 for the largest radius). It knows no objects and no monsters.
- [ ] The sim fills the grid (walls, closed doors, boulders, a mimic that looks like a door or a boulder) and recalculates where C does. Nothing else keeps a second copy of what blocks.
- [ ] The recalculation for a seeing, blind and trapped hero. `couldsee` is computed also for a blind hero, because the monsters need it. Night vision reaches C's `u.nv_range`. A door or wall at the end of a dark corridor is seen only when the square before it is lit.
- [ ] Not modelled, with their comment: the Rogue level, clouds and water (M6), being engulfed (M5b), C's redraw of single squares, which the frontends do from the screen.
- [ ] `canseemon`, `sensemon` and `canspotmon` know invisible, hidden and disguised monsters and infravision (display.h:102). `compute_perception` keeps its signature.
- [ ] `throw/unicorn.rs` calls `compute_fov` for what C asks of `couldsee`; give it `couldsee` (your own lane's file).
- [ ] Tests: the `sight` table, all rows; `the_far_wall_of_a_lit_hall_is_seen`; `a_dark_room_shows_the_next_squares_only`; `a_blind_hero_is_still_seen`; `an_invisible_monster_is_not_seen_without_see_invisible`; `a_lamp_lights_its_circle`.
- [ ] Measure 1,000 recalculations on the largest map, before and after, in the report.
- [ ] Goldens move (sight). Other callers of `compute_fov`: move them or name them in the handoff.

### Task N1: A monster's name (Opus, lane `sight`, after S1)

**Ports** `x_monnam`, `l_monnam`, `mon_nam`, `noit_mon_nam`, `some_mon_nam`, `Monnam`, `noit_Monnam`, `Some_Monnam`, `noname_monnam`, `m_monnam`, `y_monnam`, `YMonnam`, `Adjmonnam`, `a_monnam`, `Amonnam`, `distant_monnam`, `mon_nam_too`, `monverbself`, `minimal_monnam`, `pmname`, `mon_pmname`, `obj_pmname`, `bogusmon`, `rndmonnam`, `do_mgivenname`, `alreadynamed`, `christen_monst`, `new_mgivenname`, `free_mgivenname`, `pronoun_gender`, `gender`.

**Files:** see *Lane ownership*; tests in the new `crates/nethacked-i18n/tests/monnam_tests.rs` and `crates/nethacked-sim/tests/monnam_tests.rs`.

- [ ] As for objects in M4: the sim builds a `MonView` of facts, and the i18n crate renders it. The article, the adjective, the suppression bits and `called` are arguments of the renderer.
- [ ] The order of the branches decides: "it" before everything, then priests and minions (their names are M5c: the type's name for now), a shopkeeper, adjectives, then the name. A name of its own without an adjective takes no article, and a unique species takes "the".
- [ ] The bogus names draw. Hallucinatory names are M8: keep the calls out and mark them.
- [ ] Ukrainian from the same facts: cases and gender as the present names have them (`crates/nethacked-i18n/tests/coverage.rs`), "хтось" and "щось" for what the hero cannot see. No half-translated line.
- [ ] The places that name a monster by hand (in *Lane ownership*) call the new functions, and the old helpers go. A line about a monster the hero cannot see now says "It" (finding F78).
- [ ] The naming command's rules and refusals are functions; A1 gives them their prompt.
- [ ] Tests: replay `names-monsters`; `an_unseen_monster_is_it`; `a_named_dog_has_no_article`; `the_saddled_pony_and_the_poor_kitten`; `a_unique_monster_is_the`; `pronouns_follow_the_species`.
- [ ] Goldens may move (texts only). Say which.

### Task W1: Where a monster may go (Opus, lane `walk`)

**Ports** `mfndpos`, `mon_allowflags`, `mm_2way_aggression`, `mm_aggression`, `mm_displacement`, `m_poisongas_ok`, `m_in_air`, `monnear`, `monlineu`, `curr_mon_load`, `max_mon_load`, `can_touch_safely`, `can_carry`, `mon_track_add`, `mon_track_clear`, `monhaskey`, `m_can_break_boulder`, `onscary`, `closed_door`, `accessible`, `stuff_prevents_passage`, `can_ooze`, `can_fog`, `dissolve_bars`, `mon_knows_traps`, `mon_learns_traps`, `mons_see_trap`, `passes_bars`, `can_track`, `resist_conflict`, `locomotion`, `stagger`, `initrack`, `settrack`, `gettrack`, `hastrack`.

**Files:** the new `crates/nethacked-sim/src/monmove/{reach,flags,scary,track,traps,carry}.rs`; tests in the new `crates/nethacked-sim/tests/reach_tests.rs`.

- [ ] The squares come in C's order: the column outside, the row inside, both rising (mon.c:2207). Later draws depend on it. Each square keeps its `info` bits.
- [ ] Looking for squares also changes the monster: next to the hero it corrects `mux` and `muy` (mon.c:2292). An eel with no water near tries again on land (mon.c:2377).
- [ ] `ALLOW_MDISP` is cleared from the running `flag` at the first monster it cannot attack (mon.c:2311) and stays cleared for the squares after it.
- [ ] What the engine's `goodpos_onscary` lacks: a peaceful or blind monster ignores Elbereth, the engraving counts only under the hero, under the image, or with its `guardobjects`, and a shopkeeper or priest at home fears nothing. `goodpos_onscary` itself stays with creation, as in C.
- [ ] Not modelled, with their comment: gas clouds (M6), the sanctuary of a temple (M5c), worms crossing (M5b).
- [ ] Tests: every `mfndpos` and `onscary` call of the `walk-*` traces; `no_diagonal_through_a_doorway`; `a_giant_may_enter_a_closed_door`; `a_fog_cloud_may_too`; `a_grid_bug_has_four_squares`; `a_jackal_does_not_enter_water`; `it_avoids_a_trap_type_it_knows`; `tracks_are_kept_for_100_steps`; `a_stealth_ring_leaves_no_track` (track.c:24).
- [ ] Nothing in play calls these before T2, except the tracks, which nothing reads, so no golden moves.

### Task W2: The step (Opus, lane `walk`, after W1)

**Ports** `m_move`, `m_move_aggress`, `m_search_items`, `m_balks_at_approaching`, `should_displace`, `undesirable_disp`, `m_digweapon_check`, `leppie_avoidance`, `m_avoid_kicked_loc`, `m_avoid_soko_push_loc`, `mon_would_take_item`, `mon_would_consume_item`, `set_apparxy`, `itsstuck`, `can_hide_under_obj`.

**Files:** the new `crates/nethacked-sim/src/monmove/{step,goal,apparxy}.rs`; tests in the new `crates/nethacked-sim/tests/step_tests.rs`.

- [ ] Where it thinks the hero is: a monster that sees the hero draws nothing. One that does not draws `rn2(3)`, or `rn2(4)` for a displaced image (monmove.c:2239). Then it draws pairs until the square is one it could stand on and `couldsee` holds (monmove.c:2258).
- [ ] The step in C's order: caught in a trap, eating, under its object, then the aim, then pets, the covetous, shopkeepers and priests, the tengu, the approach (`appr`), tracks, objects, the squares, the choice. `appr` can be -2: keep a distance between two ranges.
- [ ] The choice: skip a square of its own track with `rn2(4 * (cnt - j))`; without a direction, `rn2(++chcnt)`; the first allowed square is taken even if it is worse.
- [ ] A step does not attack the hero: it ends with `mux`, `muy` set to the hero and `MMove::Nothing`, and `dochug` (T2) attacks. Another monster in the way is attacked through `mattackm`.
- [ ] The moves of shopkeepers, guards and priests are M5c: such a monster stays, as today. `find_defensive` is M5b's stub.
- [ ] Tests: every `set_apparxy` and `m_move` call of `walk-room`, `walk-corridor` and `walk-unseen`; `an_invisible_hero_is_looked_for_in_the_wrong_square`; `a_dog_follows_tracks_around_the_corner`; `a_bat_flutters`; `two_monsters_never_share_a_square`; `a_dwarf_goes_for_gold`.
- [ ] No golden moves.

### Task C1: Making a monster (Opus, lane `create`)

**Ports** `makemon`, `m_initgrp`, `newmonhp`, `monhp_per_lvl`, `adj_lev`, `golemhp`, `mbirth_limit`, `makemon_rnd_goodpos`, `propagate`, `unmakemon`, `create_critters`, `is_home_elemental`, `wrong_elem_type`.

Of `fill_ordinary_room` (mklev.c:939) only its monster is ported here; M4 ported its objects, and the rest of it is M6.

**Files:** the new `crates/nethacked-sim/src/makemon.rs` and `src/makemon/{company,hp,place,first_level}.rs`, and the callers in *Lane ownership*; tests in the new `crates/nethacked-sim/tests/makemon_tests.rs`.

- [ ] The order of the draws is C's (makemon.c:1147). The place, the species (tried again up to 50 times while the place is not good for it), the id, hit points, sex, attitude, the case of its class (disguise, sleep), the shape, the sleep of some in a new level, company, weapons, belongings, armor, `rn2(100)` for a saddle. The attitude draws before the disguise.
- [ ] Births are counted before the monster exists, and a species whose limit is reached is gone: 9 Nazgul, 3 Erinyes (makemon.c:1550).
- [ ] Company: `rnd(n)` divided by 4, 2 or 1 by the hero's level; a member for whom the peaceful draw succeeds is not made; each member is made next to the one before, with `MM_NOGRP`.
- [ ] `next_ident` is the objects' counter (mkobj.c:509); the revival record's id, left over from M4, takes it too (finding F26).
- [ ] All creation goes through it: `maybe_generate_rnd_mon`, the create monster wand, scroll and horn, the djinni, summoning, eggs, a new level, the first level. `spawn_monster_near` and `spawn_monster_by_name` stay for tests and staging and say so. The report lists every caller of `create_monster_record` left in product code.
- [ ] The share of a room: one in three gets a monster, with `MM_NOGRP`, at a free place of the room. A giant spider also gets a web there (M6: mark it). The first level is filled after the world exists and before the kit, with `in_mklev` set. The placing of objects in rooms stays as it is (M6).
- [ ] The line "... appears" with its "suddenly", "next to you" and "close by" (makemon.c:1492).
- [ ] Not modelled, with their comment: worm tails (M5b), quest leaders (M7), the endgame's planes (M6), minions' extra record (M5b, M5c).
- [ ] Tests: every call of `makemon-all` and `makemon-random`, up to the shape (D2) and the belongings (C3, G1), which the report counts apart; `a_low_level_hero_meets_small_packs`; `the_first_level_has_one_monster_in_three_rooms` over 200 seeds; `a_genocided_species_is_not_made`; `the_tenth_nazgul_is_not_made`; `the_same_seed_makes_the_same_level`.
- [ ] Goldens move. Give the causes apart: the id draw, the first level, company.

### Task C2: Which monster (Opus, lane `create`, after C1)

**Ports** `rndmonst_adj`, `rndmonst`, `uncommon`, `align_shift`, `temperature_shift`, `mk_gen_ok`, `mkclass`, `mkclass_aligned`, `init_mongen_order`, `cmp_init_mongen_order`, `set_mimic_sym`, `clone_mon`.

**Files:** `crates/nethacked-data/src/generation.rs`, the new `crates/nethacked-sim/src/makemon/{choice,mimic,clone}.rs`; tests in the new `crates/nethacked-sim/tests/choice_tests.rs`.

- [ ] The weighted choice exists in `generation.rs`: compare it line by line with the sheet, give it extinct species, and keep one copy. The quest's `rn2(7)` is M7's, the Rogue level M6's.
- [ ] The choice by class walks the class in C's order of difficulty and draws as C does. `crates/nethacked-sim/src/mkobj/species.rs` has a part of it for corpses: one implementation stays.
- [ ] A mimic's disguise in a shop, in a doorway, in a room, with its `MIMIC_SYMS`. It is `m_ap_type` and `mappearance`; what it looks like on the screen is joined at gate 1.
- [ ] A clone halves the hit points and stands next to the original. The handoff names the places in the engine that should call it (a gremlin in water, a pudding hit by iron).
- [ ] Tests: the choice in `makemon-random`; `a_mimic_in_a_shop_looks_like_goods`; `a_mimic_in_a_doorway_is_a_door`; `the_choice_by_class_never_returns_a_genocided_species`.

### Task C3: What a monster comes with (Opus, lane `create`, after C2)

**Ports** `m_initweap`, `m_initthrow`, `m_initinv`, `mongets`, `mkmonmoney`.

**Files:** the new `crates/nethacked-sim/src/makemon/{weapons,belongings}.rs`, split by class of monster so that no function passes 60 lines; tests in the new `crates/nethacked-sim/tests/belongings_tests.rs`.

- [ ] Both big functions are tables written as a switch. Keep the switch's shape (one small function per class) and every draw; kinds are `ItemKindId`s, and numbers of C's `#define`s come from the generated constants.
- [ ] A soldier's armor: `mac` starts from the species and grows by what each piece gives, and each round asks `mac` again (makemon.c:607).
- [ ] `mongets` makes the object with `mksobj(otyp, TRUE, FALSE)`, then makes its own changes (a demon's blessed object becomes cursed, a prince's weapon is at least +1), then hands it to `mpickobj` (makemon.c:2224).
- [ ] Tests: the packs of `makemon-all`, object by object; `a_soldier_has_armor_and_a_weapon`; `a_demon_has_nothing_blessed`; `a_leprechaun_carries_gold`; `a_stack_of_darts_is_one_object`.

### Task G1: Armor, the pack and the saddle (Opus, lane `gear`)

**Ports** `m_dowear`, `m_dowear_type`, `which_armor`, `find_mac`, `update_mon_extrinsics`, `mon_set_minvis`, `mon_adjust_speed`, `extract_from_minvent`, `m_lose_armor`, `racial_exception`, `extra_pref`, `mpickobj`, `can_saddle`, `put_saddle_on_mon`.

**Files:** the new `crates/nethacked-sim/src/mgear/{worn,props,saddle,pack}.rs`; tests in the new `crates/nethacked-sim/tests/mgear_tests.rs`.

- [ ] A worn object keeps its worn mask, the monster its `misc_worn_check`.
- [ ] Armor class: the function that counts it is ready here. Its readers (a blow or a throw at a monster) are in the files of lane `sight`: name each line in the handoff, and F1 joins them at gate 1.
- [ ] A monster looks through its pack in the pack's order (newest first) and changes only for a better piece; the delay goes into `mfrozen` and clears `mcanmove`. At creation there is no message and no delay.
- [ ] What worn armor gives: resistances in `mextrinsics`, invisibility, speed, as C's switch.
- [ ] Taking an object merges it with what the monster carries (`mergable`, M4) and returns whether it did. An object taken unseen by a monster that is no pet loses what the hero knew of it (steal.c:663).
- [ ] Tests: every `m_dowear` call of `items-wear`; `the_message_names_old_and_new_armor`; `a_mummy_wears_its_wrapping`; `a_hobbit_wears_elven_mithril` (`racial_exception`, worn.c); `a_monster_in_a_cursed_helm_keeps_it`; `armor_class_counts_worn_armor`.

### Task G2: Weapons in a monster's hand (Opus, lane `gear`, after G1)

**Ports** `select_hwep`, `select_rwep`, `mon_wield_item`, `setmnotwielded`, `possibly_unwield`, `mwepgone`, `monmightthrowwep`, `autoreturn_weapon`, `oselect`.

**Files:** the new `crates/nethacked-sim/src/mgear/wield.rs`; tests in the new `crates/nethacked-sim/tests/mwield_tests.rs`.

- [ ] The order of choice is X0's tables. The choice of a ranged weapon also sets the launcher (C's `propellor`): return both. C's macro `Oselect` returns at the first hit.
- [ ] Wielding follows `weapon_check`; a welded weapon costs the turn and sets `NO_WEAPON_WANTED`. Its texts use the monster names of X1's seam and M4's object names.
- [ ] Today's monster blow takes no weapon. M5b ports the damage; here the weapon is only in the hand and in the lines.
- [ ] Tests: every `mon_wield_item` call of `items-wield`; `an_orc_wields_its_best_weapon`; `a_shield_forbids_a_two_handed_sword`; `a_silver_weapon_is_refused_by_a_demon`; `a_giant_prefers_a_club`.

### Task G3: What lies on the floor (Opus, lane `gear`, after G2)

**Ports** `mpickgold`, `mpickstuff`, `meatmetal`, `meatobj`, `meatbox`, `meatcorpse`, `m_consume_obj`, `mon_givit`, `mon_give_prop`, `check_gear_next_turn`, `quickmimic`.

**Files:** the new `crates/nethacked-sim/src/mgear/{pickup,eat}.rs`; tests in the new `crates/nethacked-sim/tests/mpickup_tests.rs`.

- [ ] A monster takes one stack a turn, in pile order, and may split it by `can_carry` (W1's stub until the gate). A shop's goods are left 24 times in 25 (mon.c:1857).
- [ ] Eating: what it digests, what it leaves, what a meal gives, the line when the hero sees or hears it. A change of shape after a meal goes through `newcham`'s stub.
- [ ] Whether a monster can reach an object under water or lava is P2's function (`could_reach_item` there); until gate 2 it cannot.
- [ ] Tests: every `mpickstuff` call of `items-pickup`; `a_rock_mole_eats_the_dagger_and_leaves_the_apple`; `an_unseen_pick_up_says_nothing`; `the_hero_does_not_learn_what_was_picked_up`.

### Task F1: Gate 1 fixtures and cross-lane tests (Sonnet, main checkout)

F1 runs after the merges of gate 1. It ports nothing.

**Files:** test files of any crate, the new `crates/nethacked-sim/tests/m5_gate1.rs`, and the places the reports name as open seams.

- [ ] Take out every stub of X1 whose card is merged, and join what two lanes left open, the readers of a monster's armor class among them.
- [ ] Fix the tests that fail only because the hero sees farther, a level has other monsters or a name changed. A trace replay or a test of a ported mechanic is never changed: report it.
- [ ] Cross-lane tests: `makemon-all` and `makemon-random` replay whole except the calls that enter D2; a monster made with a pack wears and wields it; a mimic is drawn as its disguise; a monster picks up through `can_carry`; armor lowers the hero's chance to hit.
- [ ] If more than 60 test files need a change, stop and report.

**Gate 1:** merge, regenerate, F1, goldens, `check-all.sh`, rows, push, CI, tag, review. Then the cards of wave 2 are written in full against the merged code.

---

## Later waves

Only the function lists are fixed here. The full cards are written at the gate before them.

### Task T1: After the step (Opus, lane `turn`)

**Ports** `postmov`, `mb_trapped`, `m_break_boulder`, `maybe_spin_web`, `holds_up_web`, `count_webbing_walls`, `soko_allow_web`, `m_postmove_effect`, `m_everyturn_effect`, `vamp_shift`, `mdig_tunnel`.

Doors opened, unlocked, broken and flowed under, with their lines and noises; digging; webs; what a step leaves behind.

### Task T2: The turn (Opus, lane `turn`, after T1)

**Ports** `dochug`, `dochugw`, `m_arrival`, `disturb`, `distfleeck`, `monflee`, `release_hero`, `bee_eat_jelly`, `gelcube_digests`, `mind_blast`, `leppie_stash`, `mon_yells`, `watch_on_duty`, `mon_regen`, `find_pmmonst`, `msg_mon_movement`, `mcalcdistress`, `m_calcdistress`, `movemon`, `movemon_singlemon`, `mcalcmove`, `minliquid`, `minliquid_core`, `m_respond`, `m_respond_shrieker`, `m_respond_medusa`, `unstuck`, `set_ustuck`.

Deletes the old turn of `crates/nethacked-sim/src/monster_turn.rs` in the commit that switches to the new one. Measures 100 monsters over 100 turns before and after.

### Task D1: Death (Opus, lane `death`)

**Ports** `mondead`, `m_detach`, `mondied`, `mongone`, `monkilled`, `xkilled`, `killed`, `corpse_chance`, `mon_leaving_level`, `relmon`, `dmonsfree`, `lifesaved_monster`, `mlifesaver`, `set_mon_min_mhpmax`, `undead_to_corpse`, `zombie_maker`, `healmon`, `dead_species`, `relobj`, `mdrop_obj`, `mdrop_special_objs`, `thiefdead`.

### Task D2: Growth and shape (Opus, lane `death`, after D1)

**Ports** `grow_up`, `little_to_big`, `big_to_little`, `set_mon_data`, `newcham`, `select_newcham_form`, `decide_to_shapeshift`, `pickvampshape`, `pick_animal`, `mgender_from_permonst`, `accept_newcham_form`, `isspecmon`, `validspecmon`, `validvamp`, `valid_vampshiftform`, `pm_to_cham`, `rescham`, `restartcham`, `m_restartcham`, `restore_cham`, `normal_shape`, `mon_animal_list`, `vamprises`.

### Task P1: Pets: made, tamed, abused (Opus, lane `pets`)

**Ports** `newedog`, `free_edog`, `initedog`, `makedog`, `pet_type`, `pick_familiar_pm`, `make_familiar`, `tamedog`, `wary_dog`, `abuse_dog`, `dogfood`, `growl_sound`, `growl`, `yelp`, `whimper`, `beg`, `maybe_gasp`, `dog_sound`.

### Task P2: Pets: their turn (Opus, lane `pets`, after P1)

**Ports** `dog_move`, `dog_goal`, `dog_invent`, `dog_eat`, `dog_hunger`, `dog_starve`, `droppables`, `cursed_object_at`, `dog_nutrition`, `could_reach_item`, `can_reach_location`, `wantdoor`, `finish_meating`.

### Task V1: Other levels and other places (Opus, lane `travel`)

**Ports** `keepdogs`, `losedogs`, `mon_arrive`, `mon_leave`, `keep_mon_accessible`, `migrate_to_level`, `discard_migrations`, `mon_catchup_elapsed_time`, `set_mon_lastmove`, `update_mlstmv`, `m_into_limbo`, `migrate_mon`, `mnexto`, `maybe_mnexto`, `mnearto`, `ok_to_obliterate`, `deal_with_overcrowding`, `rloc`, `rloc_to`, `rloc_to_core`, `rloc_to_flag`, `rloc_pos_ok`, `tele_restrict`, `control_mon_tele`.

### Task V2: Waking and hiding (Opus, lane `travel`, after V1)

**Ports** `wakeup`, `wake_nearby`, `wake_nearto_core`, `wake_nearto`, `wake_msg`, `seemimic`, `hide_monst`, `restrap`, `hideunder`, `maybe_unhide_at`, `see_monster_closeup`, `see_nearby_monsters`, `setmangry`, `peacefuls_respond`, `notice_mon`, `notice_all_mons`, `aggravate`.

### Task F2: Gate 2 fixtures and cross-lane tests (Sonnet, main checkout)

Every `walk-*`, `sleep-*`, `flee-*`, `items-*`, `shape-*`, `death-*` and `pet-*` trace replays by turns. The stubs left are those of M5b and M6.

### Task P3: Whom a pet attacks, and monsters against monsters (Opus, lane `turn`)

**Ports** `score_targ`, `best_target`, `find_targ`, `find_friends`, `pet_ranged_attk`, `fightm`, `mdisplacem`.

### Tasks A1, A2, T3, B1, Z1

- **A1** (Opus): the prompt, refusals and lines of naming a monster (`C` `m`), what `look` and `;` say of a monster.
- **A2** (Sonnet, lane `agent`): `#name` and `C` in every interface, the pet as an argument of a new game, `stage` for a sleeping, tame, hidden, disguised, armed or fleeing monster; the status line that gives way in Ukrainian (finding F90).
- **T3** (Sonnet, `crates/nethacked-tui`) and **B1** (Sonnet, `web/play`, `crates/nethacked-wasm`): tame, remembered and disguised monsters on the map, the pet's choice, the headless smoke test.
- **Z1** (Sonnet, lane `sim`): every `(M5)` mark answered (done, M5b, M5c, M6, M7); leashes re-labelled M7; hand-written species tests (`has_flag`, glyph comparisons) replaced by X0's predicates; `fov.rs` and the old spawn helpers gone if nothing calls them.

### Task Cw: Gate chore (Haiku, main checkout, at each gate)

As in the M4 plan: `apply_rows.py` with the wave's `rows:` lines, the four generators, the commit `docs: parity rows after gate <n>`.

### Close

**R** (orchestrator): a short find-then-refute pass over `main...feat/m5`, `check-all.sh`, the checks it does not cover (docs, `cargo check -p nethacked-py`, page tests, Linux clippy), the pull request with the exit rows, the moved goldens with their causes and the review results; merge when CI is green.

**Release v0.8.0** as v0.7.0 was: versions, roadmap, status, release pull request, tag, notes, Cloudflare with the headless smoke test, hub note, worktrees and local tags cleaned.
