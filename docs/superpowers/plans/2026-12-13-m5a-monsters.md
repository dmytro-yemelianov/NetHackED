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
- **Opus ports C:** every S, N, W, C, G, T1, T2, D, P and V card, and A1. The description starts `M5 batch <name>`; a repair's starts `M5 repair <lane>`.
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

C lines are `end - line + 1` of the functions on a card's **Ports** line, as `python3 scripts/plan/engine_map.py --plan docs/superpowers/plans/2026-12-13-m5a-monsters.md --size --card <ids>` prints them. Parts of a function that a card names in prose (48 lines of `do_attack`, 123 of `domonnoise`) are not counted.

| Wave | Batch | Lane | Tasks (C lines) | C lines | Model | Starts |
|---|---|---|---|---:|---|---|
| 0 | Seams | `sim` | X0 → X1 → X2 | – | Sonnet | after Prep |
| 0 | Oracle | `oracle` | O5 | – | Sonnet | after Prep |
| 0 | Loader | `oracle` | X3 | – | Sonnet | after O5's and X1's commits |
| 1 | Scenes | `oracle` | O6 | – | Sonnet | after X3 |
| 1 | Sight | `sight` | S1 (1,194) → N1 (682) | 1,876 | Opus | after gate 0 |
| 1 | Walk | `walk` | W1 (1,043) → W2 (1,048) | 2,091 | Opus | after gate 0 |
| 1 | Create | `create` | C1 (757) → C2 (557) → C3 (858) | 2,172 | Opus | after gate 0 |
| 1 | Gear | `gear` | G1 (694) → G2 (428) → G3 (593) | 1,715 | Opus | after gate 0 |
| 2 | Turn | `turn` | T1 (529) → T2 (1,348) | 1,877 | Opus | after gate 1 |
| 2 | Death | `death` | D1 (909) → D2 (1,098) | 2,007 | Opus | after gate 1 |
| 2 | Pets | `pets` | P1 (865) → P2 (1,107) | 1,972 | Opus | after gate 1 |
| 2 | Travel | `travel` | V1 (1,175) → V2 (578) | 1,753 | Opus | after gate 1 |
| 3 | Fight | `turn` | P3 (465) → V3 (311) → A1 | 776 | Opus | after gate 2 |
| 3 | Wiring | `agent` | A2 | – | Sonnet | after A1's commit |
| 3 | Frontends | `terminal`, `browser` | T3 · B1 | – | Sonnet | after A2's commit |
| 3 | Cleanup | `sim` | Z1 | – | Sonnet | after P3's commit |
| 3 | Versions | `tools` | U1 | – | Sonnet | after gate 2 |
| 3 | Guards | `guard` | K1 | – | Sonnet | after gate 2 |
| 3 | Metrics | `metrics` | K2 | – | Sonnet | after gate 2 |
| 3 | Cost | `metrics` | K5 | – | Sonnet | after K2 |
| 3 | Map | `tools` | K6 | – | Sonnet | after K5 and V3's report |
| 3 | Integration | `integrate` | K3 | – | Sonnet | after gate 2 |
| 3 | Tests | main checkout | K4 | – | Sonnet | at gate 3, after the lanes P3, V3, A1, Z1 are merged |
| 3 | Kit repair | `oracle` | Q1 | – | Sonnet | after A1's commit |
| 3 | Engine repair | `turn` | Q2 | 44 | Opus | after A1's commit |
| 3 | Leftovers | `oracle` | Q3 | – | Sonnet | after the merge of Q1 and Q2 |
| 3 | Checks repair | `turn` | Q4 | – | Sonnet | after K4's merge |
| 3 | Engine repair | `turn` | Q5 | – | Opus | after Q4's commit |
| 3 | Guards repair | `tools` | Q6 | – | Sonnet | beside K4; merged after it |
| 3 | Screen repair | `agent` | Q7 | – | Sonnet | beside K4 |
| 3 | Engine repair | `turn` | Q8 | – | Opus | after the review of the whole branch (R) |
| 3 | Mimics repair | `agent` | Q9 | – | Opus | after R, beside Q8 |
| 3 | Guards repair | `tools` | Q10 | – | Sonnet | after R |
| 3 | Rows and frontends | `browser` | Q11 | – | Sonnet | after R |

F1 runs at gate 1 and F2 at gate 2 (Sonnet, main checkout). Cw runs at every gate.

**Lanes of wave 1 share no function.** X1 makes that so: it splits sight and the first level's monsters out of `world.rs`, and gives every card its own modules. Two files have two owners, each for the functions its list names: `world.rs` and `monsters.rs`.

## Lane ownership

- `sim` (X0, X1, X2, Z1): the files those cards list.
- `oracle`: `scripts/oracle/`, `tests/oracle/`, `crates/nethacked-sim/src/oracle.rs` and the new `crates/nethacked-sim/src/oracle/`.
- `sight`: the new `crates/nethacked-dungeon/src/vision.rs`, `crates/nethacked-dungeon/src/fov.rs`, the new `crates/nethacked-sim/src/sight.rs` and `src/sight/`, the new `crates/nethacked-sim/src/monnam.rs`, the new `crates/nethacked-i18n/src/monnam/`. For N1, also every place that names a monster by hand: the `monnam` helper of `crates/nethacked-i18n/src/lib.rs`, `crates/nethacked-i18n/src/{weapons,equipment,hero,discoveries}/`, and in `crates/nethacked-sim/src/`: `throw/`, `ad_effects.rs`, `ad_effects/`, `mhitu_effects.rs`, `combat/kill_line.rs`, `uhitm/`, `actions/{movement,wish}.rs`, `actions/wand/effects.rs`, `wear/delay.rs`, `identify/by_theft.rs`, `peace.rs` (its `monnam_article` only), `{combat,uhitm}.rs` (only the lines that name a monster), `world.rs` (only the thefts), `monsters.rs` (not `summon_skeletons`, which is lane `create`'s), `actions/hero_step.rs` (`displace_pet` only); and `crates/nethacked-agent/src/messages.rs` (the templates of `attack_hit`, `attack_miss`, `you_kill`).
- `walk`: the new `crates/nethacked-sim/src/monmove.rs` and `src/monmove/`, the new `crates/nethacked-i18n/src/monster_lines/walk.rs`.
- `create`: the new `crates/nethacked-sim/src/makemon.rs` and `src/makemon/`; `crates/nethacked-sim/src/{placement,monster_generation}.rs`, `crates/nethacked-sim/src/actions/wand/creation.rs`, the two spawn functions, the room filling and every spawn call of `unpack_or_generate_level` in `crates/nethacked-sim/src/actions/stairs.rs`, `spawn_random_at` in `crates/nethacked-sim/src/actions/wand_legacy.rs`, `crates/nethacked-data/src/generation.rs`, `crates/nethacked-sim/src/mkobj/species.rs` (`rndmonnum_adj` and `is_gone` only), the new `crates/nethacked-i18n/src/monster_lines/create.rs`. Also, in `crates/nethacked-sim/src/`, the creation branch of `actions/wand.rs`, a `Disclosure` for it in `actions/wand/ports.rs` and its handling in the zap route of `actions/wand_legacy.rs` (as `Disclosure::Wishing`); the cursed genocide scroll in `actions/items.rs`; the whole of `summon_skeletons` in `monsters.rs`; `spawn_bones_ghost` in `bones.rs`; `corpse_revival.rs`, `revival_law.rs`, and `create_revival_record_from_def` in `crates/nethacked-data/src/ruleset.rs`; the call in `world.rs` that fills the first level. `creation::birth_context` stays: lane `sight` uses it.
- `gear`: the new `crates/nethacked-sim/src/mgear.rs` and `src/mgear/`, the new `crates/nethacked-i18n/src/monster_lines/gear.rs`.
- `turn`, `death`, `pets`, `travel` (wave 2): the files their cards name. `crates/nethacked-i18n/src/lib.rs` and `monster_lines.rs` get one `mod` line from each lane; the merge joins them.
- Tests: each task adds its own new files. No lane edits another lane's test before F1, except a test its own change breaks, only to follow the change, listed in the report.

## Run protocol (orchestrator)

As in the [M4 plan](2026-12-11-m4-identification.md) (*Tick*, *Cross-lane edge*, *Dispatch*, *Strings*, *Failure*, *Gate*, *Gate review*, *Plan edits*, *Restart*), with these values and changes:
- Branch `feat/m5`, tags `m5-gate-<n>`, reports in `~/.cache/nethacked-m5a/reports/`, trailers in `~/.cache/nethacked-m5a/trailers.txt`.
- Briefs: `python3 scripts/plan/brief.py --plan docs/superpowers/plans/2026-12-13-m5a-monsters.md --card <ids> --lane <lane> --model <model>`, used verbatim. X1's handoff (every stub with its file and signature) goes into each brief of wave 1.
- Before the merges of a gate: `python3 scripts/plan/lane_collisions.py m5-gate-<n-1> lane/<a> lane/<b> ...`.
- Merge: `bash scripts/plan/merge-lane.sh <lane> "<what>" <trailers file>`.
- Gate 0 compares with `main`.
- At most five batch agents at once, at most four finders and four refuters in a review.
- When two or more lanes of a wave are done: `bash scripts/plan/trial_merge.sh <last gate tag> lane/<a> lane/<b> ...` (K3), and the failures go to the lanes while their agents still know their code.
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
8. **A mimic** looks like a door or an object until touched, and `;` does not tell. [C2, V2, V3]
9. **A shapeshifter dies** in another shape: the corpse and the count are C's. [D1, D2]
10. **A monster's name in both languages:** seen, unseen, named, invisible, saddled, tame. [N1]

---

## Wave 0

### Task X0: Species data from C (Sonnet, lane `sim`)

X0 extracts and generates. It ports no logic and moves no golden.

**Files:** `scripts/extract/c_tables.py`, `scripts/extract/gen_rust.py`, the new `scripts/extract/gen_mondata.py` and its test under `scripts/tests/`; TOML files in `data/nethack-5.0/`; `crates/nethacked-data/src/generated/`, the new `crates/nethacked-data/src/mondata.rs`, `crates/nethacked-data/src/ruleset.rs` (`MonsterDef` and its constructor only), `crates/nethacked-data/src/lib.rs`; the new `crates/nethacked-types/src/circles.rs` (generated) and `crates/nethacked-types/src/lib.rs` (its `mod` lines), the new `crates/nethacked-types/src/mresist.rs`; `crates/nethacked-data/src/monsters.rs` (`MonsterArchetype`), `crates/nethacked-pack/src/merge.rs`, `.github/workflows/lean_action_ci.yml`; the new `crates/nethacked-data/tests/m5_mondata.rs` and the new `crates/nethacked-pack/tests/m5_flags.rs`.

**Interfaces produced:**
- `MonsterDef` gains `mr: u8`, `resists: MResist`, `conveys: MResist` and `color`, and `flags1`, `flags2`, `flags3` as words with C's bits. The text flags stay for packs. The three words are `#[serde(skip)]` and come from one function over the text flags, called by the builder of C's monsters, by the pack merge after a patch, and after a ruleset is deserialized. The other new fields have `#[serde(default)]`. If they change the hash of a pack, the report says so.
- `MResist(u16)` in `nethacked-types`, with C's `MR_*` and `MR2_*` bits (monflag.h:62-83): the arena crate needs it and knows only that crate.
- `nethacked_data::mondata`: one function per macro of `include/mondata.h` that takes only a `permonst *`, with C's name in snake case, as `fn nohands(m: &MonsterDef) -> bool`. Macros that take a `struct monst *` or read game state (`grounded` reads `has_ceiling`) are not generated; the file's head lists them, for the cards that need them.
- `nethacked_data::monster_tables`: `RWEP`, `PWEP`, `ARWEP` (weapon.c:498-514), `HWEP` (weapon.c:691), `MIMIC_SYMS` and `FURNSYMS` (C `syms` and `furnsyms`, makemon.c:2385, makemon.c:2491), `GHOSTNAMES` (do_name.c:759). C's `grownups` is there already (`nethacked_data::object_tables::GROWNUPS`, from M4): use that one.
- `SHTYPES` in the same module: C `shtypes` (shknam.c:209), with each shop's name, class, share and its list of goods. C2 reads it for a mimic in a shop; shops themselves are M5c.
- `CIRCLE_DATA` and `CIRCLE_START` (C `circle_data`, vision.c:27; `circle_start`, vision.c:53) in a generated file of `nethacked-types`, beside `crates/nethacked-types/src/c_defines.rs`, because the dungeon crate reads them and does not depend on `nethacked-data`.

- [ ] Extend the extraction with `c_array`.
- [ ] Write the generator. It parses the macro's body: flag tests on `mflags1..3`, `msize`, `mlet`, comparisons with `&mons[PM_X]`, `attacktype` and `dmgtype`, calls of other macros, `&&`, `||`, `!`, `?:`. It stops with the macro's name on anything else; nothing is guessed.
- [ ] `--check` of each generator is a step of the CI workflow, from which `check-all.sh` and `check-lane.sh` read their steps.
- [ ] Tests (`m5_mondata.rs`): C's `mr` of a titan (70), a rock mole (20) and a grid bug (0); a grid bug resists shock and poison; `nohands` is true for a jackal and false for an orc; `tunnels` and `needspick` for a dwarf and a rock mole differ in `needspick`; `HWEP` starts with a corpse and ends with a worm tooth; `SHTYPES` starts with the general store; the circle of radius 1 is 1, 1. In the pack crate: a patch that adds `nohands` to a species changes `nohands()`, also after the pack is written and loaded again. X3 compares every predicate with C's own answers.
- **Report handoff:** the list of generated predicates, the macros left out, each table's name.

### Task X1: State, order and seams (Sonnet, lane `sim`, after X0)

X1 adds state and seams. Every default keeps today's behaviour; no golden moves. It ports no C logic.

**Files:**
- `crates/nethacked-arena/src/{lib,obj_state}.rs`, the new `crates/nethacked-arena/src/mon_state.rs`, and the 28 `ActorRecord {` literals (15 of them in `crates/nethacked-sim/tests/simulation_tests.rs`);
- `crates/nethacked-dungeon/src/level.rs`; in `crates/nethacked-sim/src/`: `{moveloop,turns,monster_turn,mkobj}.rs`, `actions/{doors,movement,hero_step,wand_legacy,stairs}.rs`, `actions/stairs/room_loot.rs`, `actions/stairs/fixed_object_tests.rs`, `throw/unicorn.rs`, `wield/split.rs`;
- `crates/nethacked-sim/src/world.rs` (two `split:` commits: `compute_perception` moves to the new `crates/nethacked-sim/src/sight.rs` with `canseemon`, `canspotmon`, `sensemon` and `tp_sensemon` from `crates/nethacked-sim/src/props/effects.rs`; the monsters of the first level move to the new `crates/nethacked-sim/src/makemon/first_level.rs`), `crates/nethacked-sim/src/lib.rs`;
- the new modules of every wave 1 and wave 2 card, with stubs;
- `crates/nethacked-data/src/roles.rs` (`CharacterConfig`), `scripts/plan/c_rust_map.toml`, the new `crates/nethacked-sim/tests/m5_seams.rs`.

**Interfaces produced:**
- `ActorRecord.mon: MonState`, with `Default`. C's fields of `struct monst` (monst.h:96) that the record lacks: `m_id`, `cham`, `mux`, `muy`, `mtrack` (4), `mappearance`, `m_ap_type`, `mintrinsics`, `mextrinsics`, `seen_resistance`, `minvis`, `invis_blkd`, `perminvis`, `mundetected`, `mcansee`, `mblinded`, `mspeed`, `permspeed`, `mrevived`, `mcloned`, `mavenge`, `mfleetim`, `msleeping`, `mstun`, `mfrozen`, `mcanmove`, `mconf`, `mtrapped`, `isshk`, `isminion`, `isgd`, `ispriest`, `iswiz`, `meverseen`, `mspotted`, `mwandexp`, `mgenmklev`, `mstrategy`, `mgoal`, `mtrapseen`, `mlstmv`, `mstate`, `migflags`, `mw`, `misc_worn_check`, `weapon_check`, `meating`, `mgivenname`, `mcorpsenm`, and `edog: Option<Edog>` with C's fields (mextra.h:172). `mcansee` and `mcanmove` default to true. Left out on purpose: `wormno` (M5b), `mleashed` (M7), `mburied` (M6), `mtemplit` and `mspare1` (not needed); `mnum` is the species. The types: `mintrinsics` and `mextrinsics` are `MResist`; `seen_resistance: u32` holds another set, C's `M_SEEN_FIRE` and its kind (monst.h:78); `misc_worn_check: u32` the bits of `WornMask`; `cham: Option<ActorSpecies>`; `mcorpsenm: Option<i32>` is C's number, because it is a species, a fruit or an altar mask (C `MCORPSENM`, makemon.c:2528); `mw: Option<ItemId>`, the weapon in its hand. What the record already has (`movement`, `tameness`, `is_peaceful`, `is_fleeing`, `is_cancelled`, `mspec_used`, `malign`, `sex`) is not copied.
- `EntityArena` gives each actor a birth number when it is spawned, as `next_link` does for items. The number, its counter and the order live in `mon_state.rs`. `spawn_initialized` in `actions/wand_legacy.rs` inserts into `arena.actors` directly, and every random monster comes that way until C1: it takes a birth number too. `SimulationWorld::fmon() -> Vec<ActorId>`: the monsters of the level, highest birth number first, the dead included until they are freed. A level that comes back from `stored_levels` keeps its order (`restore_stored_level` spawns the oldest birth first); a monster that arrives from elsewhere is newest (C `mon_arrive` puts it at the head).
- `ObjState.owornmask: u32` (default 0, not written when 0): the bits of `WornMask` of an object a monster wears or wields. It is a `u32` because the arena crate does not depend on `nethacked-data`. The hero's objects keep theirs in `worn`. The object loses it when it leaves the monster's pack. `restore_stored_level` sets `mon.mw` again from the object in the pack with `W_WEP` (restore.c:432), because restored objects get new ids. `SavedMonsterTraits::from_actor` clears `mw` (C `MON_NOWEP`, mkobj.c:2176) and `MON_DETACH` (mkobj.c:2192): the traits of a corpse hold no handle. `splitobj` sets the copy's `owornmask` to 0 (mkobj.c:472).
- `SimulationWorld.births: BTreeMap<MonsterSpeciesId, u8>` (C `mvitals[].born`) with C's extinct bit beside it (`G_EXTINCT`: a unique species gets it also from a birth that is not counted), `migrating` (C `migrating_mons`), `kickedloc: Option<Coord>` (C `gk.kickedloc`: set by `handle_kick`, cleared after the hero's step, hack.c:2708, and after any other command that takes time, cmd.c:3824), `startingpet_mid: u32` (0 until P1 makes the pet).
- `SimulationWorld.in_mklev: bool`. `birthplace()` (`crates/nethacked-sim/src/mkobj.rs`) reads it, so `mksobj` follows it. `unpack_or_generate_level` sets it while it makes a new level and clears it before `run_object_timers`; a level from the cache does not set it.
- `DungeonLevel.utrack`: C's ring of `UTSZ` squares (track.c:9) with its count and its place. C saves it with the level (save.c:553): empty on a new level, kept on one that is left and found again on return.
- `DungeonLevel::lit_at(c) -> bool`, C's `levl[x][y].lit`, over an optional light grid that is saved with the level. With a grid (a level staged from a trace) the grid answers. Without one: dark if `is_dark`; on a level with rooms lit only inside a room that is not dark, its walls included, so a corridor is dark; on a level without rooms lit. `is_dark_at` keeps today's answer, and nothing in play reads `lit_at` before S1.
- `SimulationWorld.vision: Vision`, not saved and stale by default: the squares that could be seen, are in sight and are lit for the moment, and C's flag `vision_full_recalc`. `vision_recalc()` is empty until S1. It is called where C calls it: after the hero's step (hack.c:2972), on arrival at a level and after a load, and when the flag is set before the hero's command and before each monster's move (allmain.c:470, mon.c:1258). `block_point(c)` and `unblock_point(c)` are called where a door, a boulder or digging changes a square. `Vision` remembers the hero's square and the level's change counter it was computed for. `DungeonLevel` has that counter (not saved), raised by `set_tile` and `get_tile_mut`. A view whose square or counter differs is stale, and every reader then computes afresh, so no test has to mark anything.
- `DungeonLevel` also keeps the set of squares with a remembered unseen monster (C's `GLYPH_INVISIBLE`), saved with it and empty until V3.
- `CharacterConfig.pettype: PetType { None, Dog, Cat, Any }`, default `None`, `#[serde(default)]`. Nothing reads it before P1. The 41 full literals of `CharacterConfig` in 23 files get the field. `crates/nethacked-agent/src/arena.rs` and `crates/nethacked-agent/src/bin/demo.rs` are over the cap: there `..Default::default()` replaces a field that equals the default.
- **Stubs.** Each lives in the module of the card in brackets and is replaced by it. "Today" means a thin call of the present code. Every stub is `pub`, as is every function that a card ports for another, because the tests are outside the crate. The first line of a stub's body is `self.entered_stub("<name>")`: with feature `oracle` it records the name in `replay`, without it it does nothing.

| Stub | Card | Body until then |
|---|---|---|
| `couldsee(c)`, `cansee(c)`, `m_cansee(mon, c)`, `m_canseeu(mon)` | S1 | today's field of view |
| `does_block(c) -> bool`, `block_point(c)`, `unblock_point(c)`, `vision_recalc()` | S1 | today's test of the tile; nothing |
| `monster_view(id) -> MonsterView`; in the i18n module `monnam`, `mon_nam`, `monnam_cap`, `a_monnam`, `y_monnam` over `&MonsterView` | N1 | today's `monnam` |
| `christen_monst(mon, name)` | N1 | sets `mgivenname` |
| `mfndpos(mon, flag) -> Vec<MonSquare>`, `mon_allowflags(mon)`, `onscary(c, mon)`, `settrack()` | W1 | empty, no flags, `false`, nothing |
| `can_carry(mon, item) -> i32`, `can_touch_safely(mon, item) -> bool`, `could_reach_item(mon, c) -> bool`, `cursed_object_at(c) -> bool` | W1 | the item's quantity, `true`, `true`, `false` |
| `mon_learns_traps(mon, ttyp)`, `mon_track_clear(mon)` | W1 | nothing; clears `mtrack` |
| `set_apparxy(mon)`, `m_move(mon, after, events) -> MMove`, `mon_would_take_item(mon, item) -> bool` | W2 | `mux`, `muy` are the hero's square; `MMove::Nothing`; `true` |
| `postmov(mon, from, mmoved, seen, can: DoorTools, events) -> MMove`, `m_postmove_effect(mon)`, `m_break_boulder(mon, at, events)` | T1 | returns `mmoved`; nothing |
| `dochugw(mon, chug, events)`, `msg_mon_movement(mon, from, events)` | T2 | nothing |
| `dogfood(mon, item) -> DogFood`, `tamedog(mon, item, givemsg, events) -> bool` | P1 | `MANFOOD`, `false` |
| `dog_move(mon, after, events) -> MMove`, `finish_meating(mon)` | P2 | `MMove::Nothing`; clears `meating` |
| `mdisplacem(attacker, defender, quietly, events) -> MAttk` | P3 | a miss: until gate 3 nobody is pushed aside |
| `makemon(species: Option<Mndx>, at: Option<Coord>, flags: MmFlags, events) -> Option<ActorId>` | C1 | today's creation |
| `set_mimic_sym(mon)`, `rndmonst() -> Option<Mndx>` | C2 | nothing; today's choice |
| `m_initweap(mon, events)`, `m_initinv(mon, events)` | C3 | nothing |
| `mpickobj(mon, item, events) -> bool` (true: merged and gone) | G1 | today's, moved from `throw/unicorn.rs` |
| `which_armor(mon, slot)`, `m_dowear(mon, creation, events)`, `mon_set_minvis(mon, cursed_potion)`, `mon_adjust_speed(mon, adjust, item: Option<ItemId>, events)`, `can_saddle(mon)`, `put_saddle_on_mon(saddle: Option<ItemId>, mon, events)` | G1 | `None`; `false`; nothing |
| `mon_wield_item(mon, events) -> bool`, `select_rwep(mon) -> (Option<ItemId>, Launcher)`, `autoreturn_weapon(item)` | G2 | `false`; nothing, none needed; `None` |
| `mpickstuff(mon, events) -> bool`; `meatmetal`, `meatobj`, `meatcorpse`, `meatbox` (C: 0, 1 or 2; 2 is a dead monster; meatbox takes the box) | G3 | `false` |
| `mondead(mon, events)`, `mondied(mon, events)`, `xkilled(mon, flags, events)`, `mongone(mon, events)` | D1 | today's death; today's removal |
| `healmon(mon, amt, overheal)` | D1 | adds up to the maximum |
| `newcham(mon, to: Option<Mndx>, flags, mon_moving, events) -> bool`, `grow_up(mon, victim, events)`, `pm_to_cham(species) -> Option<Mndx>` | D2 | `false`, nothing, `None` |
| `rloc(mon, flags, events) -> bool`, `mnexto(mon, flags, events)` | V1 | today's `teleport_theft_attacker` |
| `tele_restrict(mon, events) -> bool` | V1 | today's, moved from `throw/unicorn.rs` |
| `wakeup(mon, via_attack, events)`, `hideunder(mon, events) -> bool`, `maybe_unhide_at(c, events)` | V2 | today's anger; `false`; nothing |
| `mattacku(mon, events) -> bool` (true: the attacker is gone, mhitu.c:483), `mattackm(attacker, defender, events) -> MAttk` | M5b | today's attack code; `MAttk` has C's bits `M_ATTK_HIT`, `M_ATTK_DEF_DIED`, `M_ATTK_AGR_DIED`, `M_ATTK_AGR_DONE` (monattk.h:108) |
| `find_defensive(mon, tryescape) -> bool`, `find_misc(mon) -> bool` | M5b | `false` |
| `mintrap(mon, mintrapflags: u32, events) -> MTrap` (flags in the module mtrap::mintrapflags, C's NO_TRAP_FLAGS to TOOKPLUNGE) | M6 | not caught |
| `pick_nasty(difcap) -> Option<Mndx>` (wizard.c; needs `nasties[]` extracted) | Z1 | `None`, the caller takes its other form |
| `restrap(mon) -> bool`, `aggravate(events)`, `wake_msg(mon, interesting, events)`, `wake_nearto(c, distance, events)`, `seemimic(mon, events)` | V2 | `false`; nothing |
| `deal_with_overcrowding(mon, events)`, `rloc_to(mon, c, events)` | V1 | nothing |
| `decide_to_shapeshift(mon, events)`, `vamprises(mon, events) -> bool` | D2 | nothing; `false` |
| `killed(mon, events)`, `relobj(mon, show, is_pet, events)`, `relmon(mon, list: Option<MonList>)`, `mon_leaving_level(mon, events)`, `mdrop_special_objs(mon, events)` | D1 | nothing |
| `wary_dog(mon, was_dead, events)`, `growl(mon, events)`, `maybe_gasp(mon) -> Option<String>` | P1 | nothing; `None` |
| `unstuck(mon, events)`, `monflee(mon, fleetime, first, fleemsg, events)`, `bee_eat_jelly(mon, obj, events) -> i32` | T2 | nothing; -1 (C: it did not eat) |
| `mb_trapped(mon, canseeit, events) -> bool` | T1 | `false` |
| `best_target(mon, forced) -> Option<ActorId>`, `pet_ranged_attk(mon, forced, events) -> MMove` | P3 | `None`; `MMove::Nothing` |
| `gazemu(mon, mattk, events) -> MAttk` | M5b | a miss |

- `Mndx` is the index into the ruleset's monsters (`crates/nethacked-sim/src/mkobj/species.rs`), because a pack's monster has no C id. A C id becomes an index with `species_index`. Births and limits are kept only for species with a C id.
- `DoorTools { tunnel, unlock, open }`: C's `can_tunnel`, `can_unlock`, `can_open`. `Launcher`: an item, none needed, or needed and missing (C's three values of `propellor`, weapon.c:652).
- `MonsterView`, because `MonView` and `mon_view` are the names of the object view of M4. The new `mon_nam` is not re-exported at the root of the i18n crate until N1 removes the old one.
- `MmFlags`: C's `MM_*` and `GP_*` bits (hack.h:1148-1175). `MMove`: `Nothing`, `Moved`, `Died`, `Done`, `NoMoves` (hack.h:1322-1326).

- [ ] First commit, data only: `MonsterSound` gets all of C's `MS_*` (monflag.h:10-60), filled from the `sound` text that `data/nethack-5.0/monsters.toml` has already. `Other` stays for packs that name no sound. The generator of `mondata.rs` then makes `is_silent`. P1's noises, T2's shriekers and W2's `can_blow` read it.
- [ ] Two names give way. Today's `mpickobj` keeps its body and its three callers, and also returns whether the object merged. `mongets` of `actions/stairs/room_loot.rs` becomes `mongets_on_floor`, so that C3 can use the name.
- [ ] The state, the birth number, the stubs and the empty modules, in that order, each its own commit. `settrack()` is called where C calls it, once per turn after the hero's movement is allotted (allmain.c:242). `c_rust_map.toml`: an atom for each new field and each stub, under `[field."struct monst *"]`, so that the skeletons of wave 1 arrive mapped (`python3 scripts/tests/test_c_rust_map.py`).
- [ ] Tests (`m5_seams.rs`):
  - `new_monster_state_is_awake_and_sighted`;
  - `fmon_is_newest_first_also_after_a_slot_is_reused`;
  - `fmon_keeps_its_order_across_save_and_across_a_level_change`;
  - `a_wielded_weapon_survives_a_level_change`;
  - `the_traits_of_a_corpse_hold_no_weapon`;
  - `a_random_monster_is_first_in_fmon` (through `spawn_random_monster_at`);
  - `a_door_closed_with_set_tile_is_seen_by_compute_perception`;
  - `tracks_go_with_their_level`;
  - `a_corridor_is_dark_and_a_lit_room_with_its_walls_is_not` (`lit_at`);
  - `a_new_game_by_default_has_no_pet`.
- [ ] Goldens must not move.
- **Report handoff:** every field, stub and module with its file and signature. The briefs of wave 1 carry it.

### Task X2: The present walks in C's order (Sonnet, lane `sim`, after X1)

**Files:** `crates/nethacked-sim/src/{monster_turn,turns,occupation,world,sight}.rs`, `crates/nethacked-sim/src/identify/by_detect.rs`, `crates/nethacked-sim/src/combat.rs`, `crates/nethacked-sim/src/combat/kill_line.rs`, `crates/nethacked-sim/src/actions/{religion,items,wand_legacy}.rs`, `crates/nethacked-agent/src/session.rs`, `golden_determinism.rs`.

- [ ] Every loop over `arena.actors` that visits the level's monsters goes over `fmon()`. `by_detect.rs` reverses ids today to imitate C's order: it uses `fmon()` too. In `session.rs` the hero's entry stays first, then `fmon()`, which does not hold the hero. A lookup by square or id is not a walk and stays. So do the walks whose order has no effect: `peace.rs`, `actions/hero_step.rs`, `props/effects.rs` and the count in `monsters.rs`.
- [ ] Test: `two_jackals_act_newest_first`.
- [ ] Goldens: they move for this one cause. Show it: with `fmon()` sorted by id they return to the old values.
- **Report handoff:** any walk left over `arena.actors`, with the reason.

### Task O5: The kit records levels, monsters and calls (Sonnet, lane `oracle`)

**Files:** `crates/nethacked-sim/src/oracle.rs` (the first step only), `scripts/oracle/{rnglog.patch,driver.c,record.py,README.md}`, `scripts/oracle/scenarios/`, `tests/oracle/traces/`, the new `tests/oracle/mondata/`, the new `tests/oracle/sight/`, the new `tests/oracle/names/`, `tests/oracle/README.md`.

- [ ] **First commit:** the parser of `crates/nethacked-sim/src/oracle.rs` gets one event, `TraceEvent::State { tag, text }`, for the tags `level sq mon mongone hero vitals call poss ret`, with a parse test. `record.py` accepts the same tags. X3 gives them types.
- [ ] **A `level` block** when recording starts, and a whole new one when the hero arrives on another level. For each square its `typ`, light, C's whole `flags` field (`doormask`, `W_NONDIGGABLE`) and `seenv`; traps (`ttyp`, square, seen); engravings (square, text, type, `guardobjects`); rooms (type, bounds, light); floor objects with `o_id`, `otyp`, quantity, blessing, enchantment, erosion, corpse species, in pile order; stairs; the level's flags that the functions read (`noteleport`, `shortsighted`, `has_temple`, `rndmongen`). Rows of the map are packed, so that a block stays under 10 KB.
- [ ] **A `mon` line** per monster, in the order of `fmon`, with the fields X1 lists and those the record has already (species, square, hit points and maximum, level, `movement`, `mtame`, `mpeaceful`, `mflee`, `mcan`, `mspec_used`, `malign`, `female`), the pack as objects with their `owornmask`, and `edog`.
- [ ] **A `hero` line:** square, hit points, level, strength, luck, the alignment's type, record and abuse, `uhave.amulet`, `moves`, `ident` (the id counter), `umovement`, `utrap`, `uswallow`, `ustuck`, the properties the functions read (invisible, displaced, blind, conflict, stealth, protection from shape changers), the tracks, gold, and the pack as objects.
- [ ] **A `vitals <species> born=<n> died=<n> flags=<n>` line** for each species not at its default.
- [ ] **Changed lines.** All of these are written when recording starts. Later only what changed is written again: a `mon`, `hero` or `vitals` line, `mongone <m_id>` for a monster that left the list, and `sq <x> <y> ...` for a square whose `typ`, light, flags, trap, engraving or pile differs (not for `seenv`).
- [ ] **With `@log start`** nothing is written at process start, where no level exists. `rnglog_step` writes the whole state at the mark `makedog`, before the call, and the changed lines at the next mark. `KEEP_STEPS` of `record.py` gains `makedog`.
- [ ] **A scenario key `@turns`**: the changed lines each time C is about to take the hero's next command, in `moveloop_core` right before `rhack(0)` (allmain.c:536). They follow everything the last command caused. Such a scenario presses single keys, no counts.
- [ ] **A scenario key `@calls <function>...`**: before each call of the named C functions the changed lines, then `call <function> <m_id or -> <name=value>...` with every argument under its C name (a species as its number or `-`, squares as `x,y`, flags and booleans as numbers), as `call makemon - ptr=13 x=0 y=0 mmflags=0x0`. After the call the changed lines, then `ret <function> <value>` (a monster as its m_id; `-` for a void function). Calls nest like brackets: the outer call owns every draw, message and changed line up to its own `ret`. For `mon_arrive` the line of the arriving monster is written before the call, marked `offlevel`. Supported: `mfndpos` (its squares and their `info` follow as `poss` lines), `set_apparxy`, `m_move`, `postmov`, `dog_move`, `m_dowear`, `mon_wield_item`, `mpickstuff`, `onscary`, `makemon`, `newcham`, `mon_arrive`.
- [ ] **A scenario key `@pet dog|cat|none`**; today's `pettype:none` stays the default.
- [ ] **Tables.** `mondata`: every macro X0 generates over every species, one row per species. `sight`: on three maps (a lit room with a pillar and a door, a dark room with corridors, a maze), from ten squares each, the rows of `couldsee`, `cansee` and lit squares, and the same for a hero who is blind, in a pit, with a lamp, and next to a boulder. `names`: for each staged monster (seen, unseen, named, invisible, saddled, tame, peaceful, unique, disguised) one row per article (hack.h:1010), with and without an adjective, with the suppression bits of C's wrappers and with `called`, holding the string `x_monnam` returns, and one row per wrapper; the driver calls the C functions. A `sight` or `names` file starts with the `level` block of its map, and each group of rows with its `hero` and `mon` lines.
- [ ] **Traces** of the spec's Part 9. For wave 1 first: `walk-room`, `walk-corridor`, `walk-unseen` (the hero invisible, then displaced), `walk-doors`, `makemon-all` (one of every species, `@calls makemon`), `makemon-random` (300, company included), `startup-*` with a dog and with a cat, `items-wear`, `items-wield`, `items-pickup`. Then the others.
- [ ] Level setup takes `des.level_flags("noflip", "nomongen")`: with `mongen = false` the C code makes no monster at all (`scripts/oracle/README.md`).
- [ ] A trace stays under its scenario's cap (200 KB unless it names another). Old traces are not recorded again.
- [ ] If C cannot stage a scenario, say so in the report and the README, and record nothing for it.
- **Report handoff:** the format of each new line, each trace with what it covers, and what could not be recorded.

### Task X3: The loader of monster traces (Sonnet, lane `oracle`)

Starts after the commits of O5 and X1; the orchestrator merges X1's into the worktree.

**Files:** `crates/nethacked-sim/src/oracle.rs` (types for O5's events), the new `crates/nethacked-sim/src/oracle/{level,monsters,calls}.rs`, the new `crates/nethacked-sim/tests/oracle_loader.rs`, the new `crates/nethacked-data/tests/mondata_oracle.rs`.

**Interfaces produced:**
- `world_from_trace(&Trace) -> SimulationWorld`: the level, floor objects, hero and monsters with their packs and C ids, in C's order.
- `mon_diff(&SimulationWorld, &MonLine) -> Vec<String>`: the fields of a monster that differ from its trace line, by name.
- `replay_calls(&Trace, function, f) -> CallReport`: takes every call of `function`, whichever other recorded function encloses it, except one inside another call of the same function (a member of a company), which belongs to the outer one. It sets the state from the lines before the call (`sq`, `hero` and `vitals` lines included), attaches the draws, gives `f` the parsed arguments, then compares the return value, the draws used, the messages and the changed lines.
  Each call runs on a clone of the world. The first draw that does not match ends the call, not the test; the old tests keep the tape that panics. `CallReport` counts the calls that agreed, that differed, and that entered a stub (by its name), and for the last two gives the number of draws that agreed before.
- `replay_turns(&Trace) -> TurnReport`: plays the hero's commands and compares, when `step_player_action` returns, with the lines before the next `cmd`. The first difference gives its turn and monster. It has its own small table from the recorded keys to `ActionAst`, because the sim crate does not know the agent crate.
- `load_table(name)`: the world and the rows of a `sight` or `names` file.

- [ ] `world_from_trace` fills the light grid of the level.
- [ ] A field the engine cannot hold yet (`seenv` is one) is a line in the report's list of skipped fields, never a silent pass.
- [ ] Tests: a level and its monsters make the same block again when written back; `mon_diff` finds a planted difference in each field; every generated predicate of X0 equals the `mondata` table for all 383 species.
- [ ] Goldens must not move.
- **Report handoff:** how a card calls each function, with one example.

### Task O6: The same game twice, the looks of objects, the scenes of wave 2 (Sonnet, lane `oracle`, after X3)

Runs beside wave 1; merged at gate 1.

**Files:** `scripts/oracle/`, `tests/oracle/`, `crates/nethacked-sim/src/oracle/`.

- [ ] **The same game twice.** A scenario has a seed: `@seed <n>`, by default a number made from its name. The driver gives it to both generators (`init_random`, options.c:7161; `reseed_random`, rnd.c:290, must not break it), and the kit's clock stands at a fixed time (`getnow` of calendar.c), `@now` to choose another, so that the moon, the night and Friday 13 do not depend on the day of the recording. `@want` tries the next seeds and the trace keeps the one it used as `# seed:`. Test: two recordings of one scenario are the same bytes. `coverage.sh` uses the same seeds, so its table is about the stored traces and not about a sample.
- [ ] **The looks.** A `looks` line in the `level` block gives C's shuffled descriptions: each kind whose `oc_descr_idx` is not its own. The loader applies it. Found by lane `gear`: without it seven of 775 calls of `m_dowear` differ only in the name of a shuffled kind.
- [ ] All monster traces of O5 are recorded again with these. The old traces stay as they are.
- [ ] **Scenes for wave 2**, from the list of unreached lines in `tests/oracle/coverage.tsv`: the hero changes places with a pet; walks into and strikes a mimic, a hidden and an unseen monster, and searches beside one (V3); a hungry pet begs, a pet comes back after a long time away, a thrown treat tames (P1); a shrieker, a mind flayer, a killer bee with royal jelly, a leprechaun with gold (T2); hiders that are disturbed, sleepers woken by noise (V2); zombies and mummies of several kinds leave their corpse, a monster bursts its armor (D1, D2); arrival where there is no room (V1); `#name` with its refusals (N1). What C cannot stage stays out, with the reason in the README.
- **Report handoff:** the new lines of the format, the traces by card, the lines still unreached by card.

**Gate 0:** merge `sim` and `oracle`, `check-all.sh`, goldens with X2's cause, push, CI, tag, review.

---

## Wave 1

Each card replays its traces with X3's functions: the report gives the number of calls, how many agree and why the others do not. A call that enters a stub of another card is counted apart.

### Task S1: What the hero sees (Opus, lane `sight`)

**Ports** `clear_path`, `_q1_path`, `_q2_path`, `_q3_path`, `_q4_path`, `right_side`, `left_side`, `view_from`, `vision_recalc`, `does_block`, `howmonseen`, `block_point`, `unblock_point`, `recalc_block_point`, `do_light_sources`, `do_clear_area`.

**Files:** see *Lane ownership*; tests in the new `crates/nethacked-sim/tests/sight_tests.rs`.

- [ ] The dungeon crate gets the geometry over a grid of clear squares: the view, the clear path and C's circles (X0's `CIRCLE_DATA`, `CIRCLE_START`). `view_from` keeps its range and its function, because `do_clear_area` and P2's `dog_goal` use them. It knows no objects and no monsters.
- [ ] The sim fills the grid (walls, closed doors, boulders, a mimic that looks like a door or a boulder) and fills the bodies of X1's `vision_recalc`, `block_point` and `unblock_point`, which are called already where C calls them. `couldsee` and `cansee` read the stored squares; nothing else keeps a second copy of what blocks. Light comes from `lit_at`, never from `is_dark_at`.
- [ ] The recalculation for a seeing, blind and trapped hero. `couldsee` is computed also for a blind hero, because the monsters need it. Night vision reaches C's `u.nv_range`. A door or wall at the end of a dark corridor is seen only when the square before it is lit. The pit is an argument: the `sight` table passes it, the world passes `false` until M6 gives the hero `u.utrap`.
- [ ] Not modelled, with their comment: the Rogue level, clouds and water (M6), being engulfed (M5b), C's redraw of single squares, which the frontends do from the screen.
- [ ] `canseemon` asks for invisible and hidden (`mundetected`) monsters and infravision (display.h:92, display.h:117). `sensemon` asks only for detection and telepathy, so it finds hidden and invisible ones too. As in C (display.h:76), none of them looks at a disguise: `canseemon` is true for a disguised mimic in sight. C's callers test `m_ap_type` themselves, and what the map and `;` show of a mimic is the display's matter (gate 1, A1).
- [ ] `compute_perception` keeps its signature and computes afresh when the stored squares are stale.
- [ ] `throw/unicorn.rs` calls `compute_fov` for what C asks of `couldsee`; give it `couldsee` (your own lane's file).
- [ ] Tests: the `sight` table, all rows; `the_far_wall_of_a_lit_hall_is_seen`; `a_dark_room_shows_the_next_squares_only`; `a_blind_hero_is_still_seen`; `an_invisible_monster_is_not_seen_without_see_invisible`; `a_lamp_lights_its_circle`; `a_disguised_mimic_in_sight_is_seen`.
- [ ] Measure 1,000 recalculations on the largest map, before and after, in the report.
- [ ] Goldens move (sight). Other callers of `compute_fov`: move them or name them in the handoff.

### Task N1: A monster's name (Opus, lane `sight`, after S1)

**Ports** `x_monnam`, `l_monnam`, `mon_nam`, `noit_mon_nam`, `some_mon_nam`, `Monnam`, `noit_Monnam`, `Some_Monnam`, `noname_monnam`, `m_monnam`, `y_monnam`, `YMonnam`, `Adjmonnam`, `a_monnam`, `Amonnam`, `distant_monnam`, `mon_nam_too`, `monverbself`, `minimal_monnam`, `pmname`, `mon_pmname`, `obj_pmname`, `bogusmon`, `rndmonnam`, `do_mgivenname`, `alreadynamed`, `christen_monst`, `new_mgivenname`, `free_mgivenname`, `pronoun_gender`, `gender`.

**Files:** see *Lane ownership*; tests in the new `crates/nethacked-i18n/tests/monnam_tests.rs` and `crates/nethacked-sim/tests/monnam_tests.rs`.

- [ ] As for objects in M4: the sim builds a `MonsterView` of facts, and the i18n crate renders it. A new free function builds it from the record, the ruleset and whether the hero spots the monster; X1's new `monster_view(id)` calls it. `actions/wand/effects.rs` has no world and calls the free function with `session.unspotted`. The article, the adjective, the suppression bits and `called` are arguments of the renderer.
- [ ] The order of the branches decides. "It" comes first, but not for a tame monster asked with "your" (`y_monnam`), the steed, the engulfer, after the game, or with `SUPPRESS_IT`. Then priests and minions (their names are M5c: the type's name for now), a shopkeeper, adjectives, then the name.
- [ ] The article: a text that starts with a proper name (a given one, or a species with `type_is_pname`: Medusa, Orcus) takes none when it has no adjective or was asked with "your"; there only the Wizard of Yendor takes "the". Another unique species (the Oracle) takes "the" where "a" was asked.
- [ ] The bogus names draw. Hallucinatory names are M8: keep the calls out and mark them.
- [ ] Ukrainian from the same facts: cases and gender as the present names have them (`crates/nethacked-i18n/tests/coverage.rs`), "хтось" and "щось" for what the hero cannot see. No half-translated line.
- [ ] The places that name a monster by hand (in *Lane ownership*) call the new functions, and the old helpers go. A line about a monster the hero cannot see now says "It" (finding F78). A blow still prints one line in the terminal: `crates/nethacked-agent/src/messages.rs` finds the new lines by their templates, also with "It". The names in `monster_turn.rs` go with T2. The line of a polymorphed monster in `actions/wand.rs` is in a file of lane `create`: name it in the handoff, and F1 joins it.
- [ ] The naming command's rules and refusals are functions; A1 gives them their prompt.
- [ ] Tests: every row of the `names` table; `an_unseen_monster_is_it`; `a_named_dog_has_no_article`; `the_saddled_pony_and_the_poor_kitten`; `the_oracle_takes_the_and_medusa_does_not`; `an_unseen_pet_is_your_kitten`; `pronouns_follow_the_species`.
- [ ] Goldens may move (texts only). Say which.

### Task W1: Where a monster may go (Opus, lane `walk`)

**Ports** `mfndpos`, `mon_allowflags`, `mm_2way_aggression`, `mm_aggression`, `mm_displacement`, `m_poisongas_ok`, `m_in_air`, `monnear`, `monlineu`, `curr_mon_load`, `max_mon_load`, `can_touch_safely`, `can_carry`, `mon_track_add`, `mon_track_clear`, `monhaskey`, `m_can_break_boulder`, `onscary`, `closed_door`, `accessible`, `stuff_prevents_passage`, `can_ooze`, `can_fog`, `dissolve_bars`, `mon_knows_traps`, `mon_learns_traps`, `mons_see_trap`, `passes_bars`, `can_track`, `resist_conflict`, `locomotion`, `stagger`, `initrack`, `settrack`, `gettrack`, `hastrack`, `m_harmless_trap`, `zombie_maker`, `zombie_form`, `may_dig`, `may_passwall`, `bad_rock`, `cant_squeeze_thru`, `m_carrying`, `could_reach_item`, `cursed_object_at`.

Other cards use the last ten; they are written here once.

**Files:** the new `crates/nethacked-sim/src/monmove/{reach,flags,scary,track,traps,carry}.rs`; tests in the new `crates/nethacked-sim/tests/reach_tests.rs`.

- [ ] The squares come in C's order: the column outside, the row inside, both rising (mon.c:2207). Later draws depend on it. Each square keeps its `info` bits.
- [ ] Looking for squares also changes the monster: next to the hero it corrects `mux` and `muy` (mon.c:2292). An eel with no water near tries again on land (mon.c:2377).
- [ ] `ALLOW_MDISP` is cleared from the running `flag` at the first monster it cannot attack (mon.c:2311) and stays cleared for the squares after it.
- [ ] What the engine's `goodpos_onscary` lacks: a peaceful or blind monster ignores Elbereth, the engraving counts only under the hero, under the image, or with its `guardobjects`, and a shopkeeper or priest at home fears nothing. `goodpos_onscary` itself stays with creation, as in C.
- [ ] Not modelled, with their comment: gas clouds (M6), the sanctuary of a temple (M5c), worms crossing (M5b).
- [ ] Tests: every `mfndpos` and `onscary` call of the `walk-*` traces; `no_diagonal_through_a_doorway`; `a_giant_may_enter_a_closed_door`; `a_fog_cloud_may_too`; `a_grid_bug_has_four_squares`; `a_jackal_does_not_enter_water`; `it_avoids_a_trap_type_it_knows`; `tracks_are_kept_for_100_steps`; `tracks_stay_on_their_level`; `a_stealth_ring_leaves_no_track` (track.c:24).
- [ ] Nothing in play calls these before T2, except the tracks, which nothing reads, so no golden moves.

### Task W2: The step (Opus, lane `walk`, after W1)

**Ports** `m_move`, `m_move_aggress`, `m_search_items`, `m_balks_at_approaching`, `should_displace`, `undesirable_disp`, `m_digweapon_check`, `leppie_avoidance`, `m_avoid_kicked_loc`, `m_avoid_soko_push_loc`, `mon_would_take_item`, `mon_would_consume_item`, `set_apparxy`, `itsstuck`, `can_hide_under_obj`, `lined_up`, `m_lined_up`, `linedup`, `blocking_terrain`, `m_has_launcher_and_ammo`, `ranged_attk_available`, `searches_for_item`.

The last seven are in M5b's files (mthrowu.c, mhitu.c, muse.c), but the step asks them: M5b uses these and does not write them again. The small helpers they call (`can_blow`, `mcould_eat_tin`, `cures_stoning`, `get_atkdam_type`, `m_seenres`, `cvt_adtyp_to_mseenres`) come with them. The branch for a polymorphed hero in `m_lined_up` is M7.

**Files:** the new `crates/nethacked-sim/src/monmove/{step,goal,apparxy}.rs`; tests in the new `crates/nethacked-sim/tests/step_tests.rs`.

- [ ] Where it thinks the hero is (monmove.c:2211). A pet, the monster that holds the hero, and one whose `mux`, `muy` are the hero's square draw nothing and know it, seen or not. Of the others, one that sees the hero where the hero is draws nothing. One that cannot see draws `rn2(3)`, one that sees a displaced image `rn2(4)` (monmove.c:2239), and 0 gives the true square. Only otherwise it draws pairs until the square is one it could stand on and `couldsee` holds (monmove.c:2258).
- [ ] The step in C's order: caught in a trap, eating, under its object, then the aim, then pets, the covetous, shopkeepers and priests, the tengu, the approach (`appr`), tracks, objects, the squares, the choice. `appr` can be -2: keep a distance between two ranges.
- [ ] The choice: skip a square of its own track with `rn2(4 * (cnt - j))`; without a direction, `rn2(++chcnt)`; the first allowed square is taken even if it is worse.
- [ ] A step does not attack the hero: it ends with `mux`, `muy` set to the hero and `MMove::Nothing`, and `dochug` (T2) attacks. Another monster in the way is attacked through `mattackm`.
- [ ] Each call of `postmov` hands over `DoorTools` as they are at that point: the returns before monmove.c:1911 pass `can_tunnel` before it is narrowed, and the values are taken before `dog_move` runs, in which a pet may drop its key.
- [ ] The moves of shopkeepers, guards and priests are M5c: such a monster stays, as today. `find_defensive` is M5b's stub.
- [ ] Tests: every `set_apparxy` and `m_move` call of `walk-room`, `walk-corridor` and `walk-unseen`; `an_invisible_hero_is_looked_for_in_the_wrong_square` (the hero has moved since the monster last knew the square); `an_invisible_hero_who_stands_still_is_not_forgotten`; `a_dog_follows_tracks_around_the_corner`; `a_bat_flutters`; `two_monsters_never_share_a_square`; `a_dwarf_goes_for_gold`.
- [ ] No golden moves.

### Task C1: Making a monster (Opus, lane `create`)

**Ports** `makemon`, `m_initgrp`, `newmonhp`, `monhp_per_lvl`, `adj_lev`, `golemhp`, `mbirth_limit`, `makemon_rnd_goodpos`, `propagate`, `unmakemon`, `create_critters`, `is_home_elemental`, `wrong_elem_type`, `rndghostname`.

Of `fill_ordinary_room` (mklev.c:939) only its monster is ported here; M4 ported its objects, and the rest of it is M6.

**Files:** the new `crates/nethacked-sim/src/makemon.rs` and `src/makemon/{company,hp,place,first_level}.rs`, and the callers in *Lane ownership*; tests in the new `crates/nethacked-sim/tests/makemon_tests.rs`.

- [ ] The order of the draws is C's (makemon.c:1147). The place, the species (tried again up to 50 times while the place is not good for it), the id, hit points, sex, attitude, the case of its class (disguise, sleep), the shape, the sleep of some in a new level, company, weapons, belongings, armor, `rn2(100)` for a saddle. The attitude draws before the disguise.
- [ ] Births are counted before the monster exists (makemon.c:1233). At its limit (9 Nazgul, 3 Erinyes, else 120, makemon.c:1550) a species becomes extinct, unless it is never generated at random; a unique one becomes extinct at its first birth, except the high cleric (makemon.c:967). The random choice and the choice by class pass an extinct species over. `makemon` with that species still makes it: only genocide refuses (makemon.c:1206).
- [ ] Company: `rnd(n)` divided by 4, 2 or 1 by the hero's level; a member for whom the peaceful draw succeeds is not made; each member is made next to the one before, with `MM_NOGRP`.
- [ ] `next_ident` is the objects' counter (mkobj.c:509); the revival record's id, left over from M4, takes it too (finding F26).
- [ ] All creation goes through it: `maybe_generate_rnd_mon`, the create monster wand, the djinni, a monster's summoning, the cursed genocide scroll, the ghost of a bones file, a revived corpse, every monster of a new level, the first level. The create monster scroll and spell, the bag of tricks and the hatching of eggs are M7. `spawn_monster_near` and `spawn_monster_by_name` stay for tests and staging and say so. The report lists every caller of `create_monster_record` left in product code.
- [ ] The share of a room: one in three gets a monster, with `MM_NOGRP`, at a free place of the room. That holds for every room of the type `Normal`, also the first and the last (C skips none, mklev.c:1405). The engine skips those two today, in `world.rs` and in `stairs.rs`, and fills a shop and a temple, which C does not. The two tests of `crates/nethacked-sim/tests/monster_generation_tests.rs` that fix the skip follow. A monster on the square where the hero arrives moves away with `mnexto` (allmain.c:813, do.c:1433; V1's stub until gate 2). A giant spider also gets a web there (M6: mark it). The first level is filled after the world exists and before the kit, with `in_mklev` set, as for every new level. The placing of objects in rooms stays as it is (M6).
- [ ] The line "... appears" with its "suddenly", "next to you" and "close by" (makemon.c:1492).
- [ ] Not modelled, with their comment: worm tails (M5b), quest leaders (M7), the endgame's planes (M6), minions' extra record (M5b, M5c).
- [ ] Tests: every call of `makemon-all` and `makemon-random`, up to the shape (D2) and the belongings (C3, G1), which the report counts apart; `a_low_level_hero_meets_small_packs`; `the_first_level_has_one_monster_in_three_rooms` over 200 seeds; `a_genocided_species_is_not_made`; `a_named_tenth_nazgul_is_still_made`; `the_same_seed_makes_the_same_level`.
- [ ] Goldens move. Give the causes apart: the id draw, the first level, company.

### Task C2: Which monster (Opus, lane `create`, after C1)

**Ports** `rndmonst_adj`, `rndmonst`, `uncommon`, `align_shift`, `temperature_shift`, `mk_gen_ok`, `mkclass`, `mkclass_aligned`, `init_mongen_order`, `cmp_init_mongen_order`, `set_mimic_sym`, `clone_mon`, `get_shop_item`.

**Files:** `crates/nethacked-data/src/generation.rs`, the new `crates/nethacked-sim/src/makemon/{choice,mimic,clone}.rs`; tests in the new `crates/nethacked-sim/tests/choice_tests.rs`.

- [ ] The weighted choice exists in `generation.rs`: compare it line by line with the sheet, give it extinct species, and keep one copy. The quest's `rn2(7)` is M7's, the Rogue level M6's.
- [ ] The choice by class walks the class in C's order of difficulty and draws as C does. The engine has none yet. `crates/nethacked-sim/src/mkobj/species.rs` has the other readers of the common choice: `rndmonnum_adj` and `is_gone` take extinct species from the same place as `rndmonst`, because corpses, statues, tins and eggs read `G_GONE` too. `dead_species` stays: an extinct species does not kill eggs.
- [ ] A mimic's disguise in a shop, in a doorway, in a room, with its `MIMIC_SYMS`. The engine's shop has no kind yet: it is the general store, `SHTYPES[0]`; the others are M5c. It is `m_ap_type` and `mappearance`; what it looks like on the screen is joined at gate 1.
- [ ] A clone halves the hit points and stands next to the original. The handoff names the places in the engine that should call it (a gremlin in water, a pudding hit by iron).
- [ ] Tests: the choice in `makemon-random`; `near_the_surface_a_shop_mimic_is_mostly_a_strange_object` (depth 1, 9 in 10); `a_deep_shop_mimic_is_an_object_never_furniture`; `the_random_choice_never_returns_an_extinct_species`; `a_random_corpse_is_never_of_an_extinct_species`; `a_mimic_in_a_doorway_is_a_door`; `the_choice_by_class_never_returns_a_genocided_species`.

### Task C3: What a monster comes with (Opus, lane `create`, after C2)

**Ports** `m_initweap`, `m_initthrow`, `m_initinv`, `mongets`, `mkmonmoney`, `rnd_offensive_item`, `rnd_defensive_item`, `rnd_misc_item`.

**Files:** the new `crates/nethacked-sim/src/makemon/{weapons,belongings,rnd_items}.rs`, split by class of monster so that no function passes 60 lines; tests in the new `crates/nethacked-sim/tests/belongings_tests.rs`.

- [ ] Both big functions are tables written as a switch. Keep the switch's shape (one small function per class) and every draw; kinds are `ItemKindId`s, and numbers of C's `#define`s come from the generated constants.
- [ ] A soldier's armor: `mac` starts from the species and grows by what each piece gives, and each round asks `mac` again (makemon.c:607).
- [ ] `mongets` makes the object with `mksobj(otyp, TRUE, FALSE)`, then makes its own changes (a demon's blessed object becomes cursed, a prince's weapon is at least +1), then hands it to `mpickobj` (makemon.c:2224). A stack from `m_initthrow` does not pass through it, so a demon's darts may be blessed.
- [ ] The three random items (muse.c:1222, muse.c:2035, muse.c:2654) belong to creation. A result of 0 gives nothing and draws nothing more. The use of items stays M5b.
- [ ] Tests: the packs of `makemon-all`, object by object; `a_soldier_has_armor_and_a_weapon`; `what_mongets_gives_a_demon_is_never_blessed`; `gear_of_a_first_level_monster_may_be_eroded`; `a_leprechaun_carries_gold`; `a_stack_of_darts_is_one_object`.

### Task G1: Armor, the pack and the saddle (Opus, lane `gear`)

**Ports** `m_dowear`, `m_dowear_type`, `which_armor`, `find_mac`, `update_mon_extrinsics`, `mon_set_minvis`, `mon_adjust_speed`, `extract_from_minvent`, `m_lose_armor`, `racial_exception`, `extra_pref`, `mpickobj`, `can_saddle`, `put_saddle_on_mon`.

**Files:** the new `crates/nethacked-sim/src/mgear/{worn,props,saddle,pack}.rs`; tests in the new `crates/nethacked-sim/tests/mgear_tests.rs`.

- [ ] A worn object keeps its `owornmask` (X1), the monster its `misc_worn_check`.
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

- [ ] A monster takes one stack a turn, in pile order, and may split it. What it would take (`mon_would_take_item`, W2), may touch (`can_touch_safely`, W1), can reach (`could_reach_item`, W1) and can carry (`can_carry`, W1) are stubs until gate 1. A shop's goods are left 24 times in 25 (mon.c:1857).
- [ ] Eating: what it digests, what it leaves, what a meal gives, the line when the hero sees or hears it. A change of shape after a meal goes through `newcham`'s stub.
- [ ] Tests: what can be staged with the stubs (F1 replays `items-pickup` whole); `a_rock_mole_eats_the_dagger_and_leaves_the_apple`; `an_unseen_pick_up_says_nothing`; `the_hero_does_not_learn_what_was_picked_up`.

### Task F1: Gate 1 fixtures and cross-lane tests (Sonnet, main checkout)

F1 runs after the merges of gate 1. It ports nothing.

**Files:** test files of any crate, the new `crates/nethacked-sim/tests/m5_gate1.rs`, and the places the reports name as open seams.

- [ ] Take out every stub of X1 whose card is merged, and join what two lanes left open, the readers of a monster's armor class among them.
- [ ] Fix the tests that fail only because the hero sees farther, a level has other monsters or a name changed. A trace replay or a test of a ported mechanic is never changed: report it.
- [ ] Cross-lane tests: `items-pickup` replays whole, `makemon-all` and `makemon-random` except the calls that enter D2; a monster made with a pack wears and wields it; a mimic is drawn as its disguise; a monster picks up through `can_carry`; armor lowers the hero's chance to hit.
- [ ] `mintrap` takes C's `mintrapflags` (trap.c:3733), and its callers pass none (GR4-14).
- [ ] Lanes `gear` and `walk` ported a few helpers twice (`minvent`, `mon_hates_silver`, `is_vampshifter`, `mwelded`, `first_carried`/`m_carrying`, `mon_resists_elem`/`resists_elem`, `in_shop`/`in_rooms`): one of each stays. The recipe is in the handoff of lane `gear`. `find_mac` replaces `defender_ac` at its readers.
- [ ] Stubs for wave 2, in X1's manner (`entered_stub`, a row in the stub table), for each of these that no lane has made by then: `restrap`, `aggravate`, `wake_msg`, `wake_nearto`, `seemimic` (V2); `deal_with_overcrowding`, `rloc_to` (V1); `decide_to_shapeshift`, `vamprises` (D2); `killed`, `relobj`, `relmon`, `mon_leaving_level`, `mdrop_special_objs` (D1); `wary_dog`, `growl`, `maybe_gasp` (P1); `unstuck`, `monflee`, `bee_eat_jelly` (T2); `mb_trapped` (T1); `best_target`, `pet_ranged_attk` (P3); `gazemu` (M5b).
- [ ] If more than 60 test files need a change, stop and report.

**Gate 1:** merge, regenerate, F1, goldens, `check-all.sh`, rows, push, CI, tag, review. Then the orchestrator compares the cards of wave 2 with the merged code and dispatches them.

---

## Wave 2

The cards were written from C on 2026-12-13, before gate 1. At gate 1 the orchestrator compares their file names and signatures with the merged code and the handoffs of wave 1, and then dispatches.

Each card replays its traces as in wave 1. Coverage is measured: `tests/oracle/coverage.tsv` names the C lines of a function that no trace reaches, and each of those has a test written from C, or its reason in the report. Traces are recorded again by O6, so no test names a trace line, a monster's id or a number of calls.

**Between the lanes of wave 2.** The four lanes call each other through X1's stubs and share no function:
- `turn` calls `dog_move` (P2), `rloc`, `deal_with_overcrowding` (V1), `hideunder`, `restrap`, `aggravate`, `wake_msg`, `wake_nearto` (V2), `decide_to_shapeshift`, `newcham` (D2), `mondied`, `xkilled`, `killed` (D1).
- `death` calls `wary_dog` (P1), `rloc_to` (V1), `seemimic`, `hideunder` (V2), `unstuck` (T2), `mb_trapped` (T1).
- `pets` calls `wake_nearto` (V2), `bee_eat_jelly`, `unstuck` (T2), `relobj`, `mondied` (D1).
- `travel` calls `unstuck`, `monflee`, `dochugw` (T2), `relmon`, `mon_leaving_level`, `mdrop_special_objs`, `healmon` (D1), `growl`, `maybe_gasp` (P1), `finish_meating` (P2), `set_mimic_sym` (C2).
- A function in these lists that X1's table does not name gets its stub before the wave starts, from F1, and a row in the table. A lane does not write another lane's function.

### Task T1: After the step (Opus, lane `turn`)

**Ports** `postmov`, `mb_trapped`, `m_break_boulder`, `maybe_spin_web`, `holds_up_web`, `count_webbing_walls`, `soko_allow_web`, `m_postmove_effect`, `m_everyturn_effect`, `vamp_shift`, `mdig_tunnel`, `draft_message`.

**Files:** `crates/nethacked-sim/src/mturn/post.rs` and the new `mturn/{doors,dig,web}.rs`; the new `crates/nethacked-i18n/src/monster_lines/turn.rs`; tests in the new `crates/nethacked-sim/tests/postmov_tests.rs`.

- [ ] The order of `postmov` (monmove.c:1455) after a step: a vampire at a closed door turns to fog, `mintrap`, the door, the iron bars, digging. After a step or `MMOVE_DONE`: eating, picking up, the web, hiding. Each can end the move, so a test asks for the order and not only for the effects.
- [ ] The vampire is put back on its old square before `vamp_shift` and on the door after it, so that the line comes at the right place (monmove.c:1476). `postmov` takes both bits of `seenflgs`, seen and sensed (monmove.c:1757); only a seen monster gives the line (GR4-12).
- [ ] The door (monmove.c:1519), in this order: a monster with the Key disarms the trap without a line; one without a body flows or oozes under; one that can unlock opens a locked door; one that can open opens a closed one; a doorbuster breaks it. A broken locked door is gone on `rn2(2)` = 0, else broken, and a closed one draws nothing (monmove.c:1598). Each case has a line for a monster seen, for a door seen without its monster, and for a hero who only hears it.
- [ ] A door trap explodes: noise to distance 49, stun, `rnd(15)`, and a survivor learns the trap (monmove.c:54). The door is already changed when the monster dies.
- [ ] Iron bars: eaten through, the move is `MMOVE_DONE`; squeezed through, a line that C gives through `Norep` (monmove.c:1634).
- [ ] `mdig_tunnel` draws `rnd(12)` first, also when there is nothing to dig (dig.c:1418). Then a secret door becomes a door, a closed door is eaten (`rn2(3)`: "You feel an unexpected draft."), a secret corridor opens, a wall gives noise on `rn2(5)` = 0 and becomes room floor in a maze, corridor in a cavern, a doorway elsewhere; a tree gives fruit and rock gives a boulder (1) or a rock (2 to 4).
- [ ] The meals (G3) keep C's numbers: only 2 ends the move. Read in G3's report why `meatobj` and `meatcorpse` never give 2, so that `postmov` goes on with a monster that died of its meal (mon.c:1634, mon.c:1712), and keep C's behavior. Nothing may panic there: test it.
- [ ] The web (monmove.c:1270): the chance counts the walls around and every web of the level; `rn2(1000)`, then `d(4, 4)` turns until the next. Hiding draws `rn2(5)` only for a monster that is not hidden (monmove.c:1696).
- [ ] `m_break_boulder`: the spell's cost `rn1(20, 10)` is not paid by a Rider (monmove.c:157); the boulder becomes rocks.
- [ ] From wave 1: `m_move` reaches `postmov` through `after_step` (`monmove/step.rs`) with `seen: bool`; it passes C's two bits now. After `meatmetal` gives `EatResult::Died`, `postmov` ends with `MMOVE_DIED`; after `meatobj` and `meatcorpse` C goes on to `mpickstuff` even with a dead monster (finding F91): keep C's order. The test helper `eats` of lane gear (`mpickup_tests`) is that part of `postmov`, ready to copy.
- [ ] Not modelled, with their comment: gas clouds of a fog cloud, a hezrou and a steam vortex (M6; the two effect functions keep their place in the order), damage to a shop (M5c), Sokoban's rule for webs (M6), a swallowed hero carried along (M5b).
- [ ] Tests: every `postmov` call of the `walk-doors*`, `walk-dig-*`, `walk-boulder` and `items-meat-*` traces; `a_fog_cloud_flows_under_a_closed_door`; `an_orc_opens_a_door_and_a_giant_breaks_it`; `a_locked_door_needs_a_key`; `a_trapped_door_explodes_under_a_monster`; `a_dwarf_leaves_a_doorway_in_a_wall`; `digging_draws_even_on_open_floor`; `a_spider_spins_fewer_webs_where_there_are_many`; `the_unseen_door_is_heard`.
- [ ] No golden moves: nothing in play calls this before T2.

### Task T2: The turn (Opus, lane `turn`, after T1)

**Ports** `dochug`, `dochugw`, `m_arrival`, `disturb`, `distfleeck`, `monflee`, `release_hero`, `bee_eat_jelly`, `gelcube_digests`, `mind_blast`, `leppie_stash`, `mon_yells`, `watch_on_duty`, `mon_regen`, `find_pmmonst`, `msg_mon_movement`, `mcalcdistress`, `m_calcdistress`, `movemon`, `movemon_singlemon`, `mcalcmove`, `minliquid`, `minliquid_core`, `m_respond`, `m_respond_shrieker`, `m_respond_medusa`, `unstuck`, `set_ustuck`, `split_mon`, `domove_swap_with_pet`.

Also, of `do_attack`, the block for a safe monster (uhitm.c:462-509).

**Files:** `crates/nethacked-sim/src/mturn/chug.rs` and the new `mturn/{round,flee,liquid,special,swap}.rs`; `crates/nethacked-sim/src/{monster_turn,moveloop,turns}.rs`; `crates/nethacked-sim/src/actions/{movement,hero_step}.rs`; `crates/nethacked-i18n/src/monster_lines/turn.rs`; tests in the new `crates/nethacked-sim/tests/{dochug_tests,round_tests,swap_tests}.rs`.

- [ ] The round is C's `moveloop_core` (allmain.c:177): the monsters go while any of them has a move left and the hero has not; when nobody has, the new turn: `mcalcdistress`, then movement for every monster with `rn2(12)` each, then perhaps a new monster (which has no movement yet), the hero's movement, the tracks, the turn counter. Compare with the merged `after_hero_turns` and `hero_turn`, and give the report the list of what stood elsewhere.
- [ ] `movemon` walks a snapshot, removes the dead at its end (mon.c:1326), and stops when the hero leaves the level. `movemon_singlemon` in C's order (mon.c:1214): the dead and those off the map, the effect of every turn, its movement, the liquid, armor to put on (a hostile only when farther than three squares from where it thinks the hero is), hiders (`restrap`), eels (`rn2(4)`), conflict, `dochugw`.
- [ ] `mcalcmove` rounds the speed with `rn2(12)` only for the new turn (mon.c:1155); slow and fast have C's two formulas (mon.c:1138). It replaces every other speed of a monster in the engine.
- [ ] `m_calcdistress` (mon.c:1183): liquid for those that never move, regeneration, the shape (D2's `decide_to_shapeshift`), blindness, paralysis and flight by one each.
- [ ] `dochug` in C's order of draws (monmove.c:690): confusion `rn2(50)`, stun `rn2(10)`, flight by teleport `rn2(40)`, courage `rn2(25)`, `set_apparxy`, `distfleeck`, the weapon, the bee, the cube, the condition of a step, the step, `distfleeck` again, the attack, the curse `rn2(5)`. The condition of a step draws from left to right and stops at the first that holds (monmove.c:882): `rn2(3)`, `rn2(2)`, `rn2(4)`, `rn2(4)`.
- [ ] `distfleeck` draws `rn2(5)` always and first (monmove.c:538); a scared monster flees `rnd(10)` turns, or `rnd(100)` in one of seven. A monster with no way out that is scared attacks (`MMOVE_NOMOVES`, monmove.c:920).
- [ ] A monster that moved may still strike from afar when it was not near before (`nearby` of the second `distfleeck`). It wields a weapon only within distance 8 of where it thinks the hero is, and that costs the move (monmove.c:840).
- [ ] `disturb` (monmove.c:328): its draws `rn2(10)`, `rn2(50)`, `rn2(7)` happen only when the earlier conditions hold. A sleeping monster wakes only in sight and within ten squares.
- [ ] `monflee`: times add up to 127, a flight without end is not shortened, and "turns to flee" comes only for a monster that was not fleeing, is seen and has no disguise (monmove.c:466).
- [ ] Liquid (mon.c:967): a gremlin divides (`rn2(3)`), an iron golem rusts (`rn2(5)`), lava burns, water drowns or the monster teleports away, an eel on land loses points. A death by the hero's doing is `xkilled`, else `mondied`.
- [ ] Changing places (uhitm.c:462, hack.c:2099): one step in seven stops before the pet and the pet flees `rnd(6)`; a peaceful one is not made to flee; a frozen or sleeping one "doesn't seem to move!"; then the refusals in C's order: a pit with a boulder, the diagonal of a grid bug, a boulder under the hero, a narrow gap, a trap, a square it may not have. `displace_pet` and `bump_peaceful` become one function. A swap into a deadly place counts as the hero's kill, with `rn2(4)` for the guilt (hack.c:2213).
- [ ] `dochugw` stops an occupation when a threat comes into view (monmove.c:226). It replaces the engine's own test for that where one exists.
- [ ] The present attacks go through the stubs `mattacku` and `mattackm`; find out whether `monster_turn.rs` has an attack path of its own and name it in the report. Then the old turn of `monster_turn.rs` goes, in the commit that switches to the new one, with `Phase` and its distance field.
- [ ] From wave 1: the lines of `pet_defends_hero` and `pet_whimpers_at_cursed` in `monster_turn.rs` get the pet's name from its field; they take it from `self.monster_view(id)` and the wrappers of `nethacked_i18n::monnam` (lane sight). Who holds the hero is `w.plight` (`ustuck`, `uswallow`, `uundetected`).
- [ ] Not modelled, with their comment: `tactics` of the covetous, the undirected spells, `find_defensive`, `find_misc`, `find_offensive`, Medusa's gaze, lycanthropy (M5b); demons that ask for money, the watch, quest speeches, the vault guard, the sanctuary (M5c); the cloud of a vrock and of a fog cloud, buried zombies (M6); steeds (M7). `m_respond_medusa` calls a stub of `gazemu`.
- [ ] Tests: every `dochug`, `distfleeck` and `mcalcmove` call of the `walk-*`, `sleep-*` and `flee-*` traces; `the_round_gives_moves_only_when_nobody_has_one`; `a_fast_monster_moves_twice_in_some_turns`; `a_sleeping_monster_behind_the_wall_sleeps_on`; `a_scared_monster_in_a_corner_attacks`; `a_fleeing_one_regains_its_courage`; `an_orc_draws_its_weapon_before_it_strikes`; `an_invisible_hero_is_struck_at_in_the_wrong_square`; `a_gremlin_divides_in_water`; `a_shrieker_shrieks_next_to_the_hero`; `one_step_in_seven_stops_before_the_pet`; `a_sleeping_pet_does_not_move`; `a_big_pet_does_not_fit_through`; `a_threat_in_view_stops_the_search`.
- [ ] Measure 100 monsters over 100 turns before and after, in the report.
- [ ] Goldens move: monsters walk, wait and strike as in C. Give each family's cause.

### Task D1: Death (Opus, lane `death`)

**Ports** `mondead`, `m_detach`, `mondied`, `mongone`, `monkilled`, `xkilled`, `killed`, `corpse_chance`, `mon_leaving_level`, `relmon`, `dmonsfree`, `lifesaved_monster`, `mlifesaver`, `set_mon_min_mhpmax`, `undead_to_corpse`, `healmon`, `dead_species`, `relobj`, `mdrop_obj`, `mdrop_special_objs`, `thiefdead`.

**Files:** `crates/nethacked-sim/src/mdeath/die.rs` and the new `mdeath/{xkilled,detach,drop,save}.rs`; today's deaths in `crates/nethacked-sim/src/`: `combat.rs` (`on_actor_killed`), `combat/kill_line.rs`, `end.rs` (`record_monster_death`), `progress.rs` (`award_kill_experience`), `mkobj/{species,corpstat}.rs` (`undead_to_corpse`, the corpse of a kill), `actions/wand/effects.rs` and `actions/wand_legacy.rs` (only the killing); the new `crates/nethacked-i18n/src/monster_lines/death.rs`; tests in the new `crates/nethacked-sim/tests/death_tests.rs`.

- [ ] First list every place of the engine where a monster dies today, with what each does that C does elsewhere. All of them end in one of C's five doors: `xkilled` (the hero), `killed`, `mondied`, `monkilled` (a monster or a trap), `mongone` (it leaves). The list goes into the report.
- [ ] `mondead` (mon.c:3088): life saving, a vampire that rises (D2's `vamprises`; a stub until D2), then the true species of a shapeshifter and a were creature, and only then the count of the dead. So a chameleon killed as a dog counts as a chameleon. A dead Kop may come back (`rnd(5)`, mon.c:3151).
- [ ] The belongings fall after the monster is off the map and before the corpse (`m_detach`, mon.c:2741). The monster itself stays in `fmon()` with no points until `dmonsfree`.
- [ ] `xkilled` in C's order (mon.c:3495): the line with "destroy" for what is not alive and "poor" for a pet; the pet remembers its killer; the death; the gift, `rn2(6)`, with no food and nothing big from a small one; the corpse, `corpse_chance`; then murder, luck (`rn2(2)` for a peaceful one), a unicorn, experience, alignment. "Maybe not..." comes only when an unseen monster was saved.
- [ ] `corpse_chance` (mon.c:3189): a lich and Vlad crumble; a gas spore explodes; a big monster, a lizard, a golem and a Rider always leave one; else `rn2(tmp)` with 2, one more for a rare species and one more for a very small one.
- [ ] A saved life (mon.c:2844): the lines, the amulet gone and known, a pet grows wary, at least ten maximum points. A species that is genocided dies again.
- [ ] `undead_to_corpse` exists in `mkobj/species.rs`: one copy stays. `death-corpses` shows the corpse's species and its age.
- [ ] The traits saved with a corpse lose `MON_DETACH` (mkobj.c:2192), with a test of a monster that died, was saved and came back (GR4-11).
- [ ] `healmon` raises the maximum only with C's `overheal`. `mdrop_obj` gives its line only when asked and seen.
- [ ] From wave 1: a monster already taken off the level is named through `self.view_of_record(&rec)` (lane sight), never by the field `name`.
- [ ] Not modelled, with their comment: statues of `monstone`, engulfed kills and their expulsion, exploding spores beyond the call (M5b); the guard, shopkeepers, priests, quest leaders (M5c); gas clouds and buried corpses (M6); artifacts' own rules and the steed (M7).
- [ ] Tests: every `mondead` and `xkilled` call of the `death-*` traces; `the_pack_falls_before_the_corpse`; `a_dead_monster_stays_in_the_walk_until_the_round_ends`; `a_killed_chameleon_counts_as_a_chameleon`; `a_zombie_leaves_an_old_corpse_of_its_kind`; `an_amulet_saves_a_monster_once`; `a_killed_pet_costs_luck_and_alignment`; `killing_a_peaceful_human_is_murder`; `a_small_monster_leaves_no_big_gift`.
- [ ] Goldens move: the draws of the gift and the corpse now stand in C's order. Say which did so before.

### Task D2: Growth and shape (Opus, lane `death`, after D1)

**Ports** `grow_up`, `little_to_big`, `big_to_little`, `set_mon_data`, `newcham`, `select_newcham_form`, `decide_to_shapeshift`, `pickvampshape`, `pick_animal`, `mgender_from_permonst`, `accept_newcham_form`, `isspecmon`, `validspecmon`, `validvamp`, `valid_vampshiftform`, `pm_to_cham`, `rescham`, `restartcham`, `m_restartcham`, `restore_cham`, `normal_shape`, `mon_animal_list`, `vamprises`, `mon_break_armor`.

**Files:** `crates/nethacked-sim/src/mdeath/shape.rs` and the new `mdeath/{grow,form,vampire,burst}.rs`; `crates/nethacked-i18n/src/monster_lines/death.rs`; tests in the new `crates/nethacked-sim/tests/{growth_tests,shape_tests}.rs`.

- [ ] `grow_up` (makemon.c:2059): after a kill `rnd(level of the victim + 1)` to the maximum, cut at the threshold, then `rn2` of that for the points, drawn only when it is more than 1; after a potion or a wraith `rnd(8)` for both. One level at a time, a limit of one and a half times the species' level, and a new species when the level allows it, with "grows up into" or "becomes".
- [ ] It returns the species, or none when the monster died of it because the bigger species is genocided (makemon.c:2051, GR4-10). `mgear/meal.rs` calls it already.
- [ ] `little_to_big` and `big_to_little` read the generated table of growth (`grownups[]`, X0), never a list.
- [ ] `select_newcham_form` (mon.c:5157): the draws differ by shifter: a chameleon `rn2(3)` for an animal, a doppelganger `rn2(7)`, `rn2(3)`, `rn2(3)`, a sandestin `rn2(7)`; dragon armor decides for an ordinary one; else up to 50 draws over all species.
- [ ] `newcham` (mon.c:5293): 20 tries; the new sex (`rn2(10)`, drawn also for a vampire that then keeps its own, mon.c:5269); the new points keep the share of the old; light, invisibility, hiding, then the armor that bursts, falls off or stays, and the weapon it can no longer hold. `false` when nothing changed.
- [ ] `decide_to_shapeshift` (mon.c:4879): a shifter `rn2(6)`, then 3 to 12 turns of rest; a vampire by its points and only out of the hero's sight or far away.
- [ ] `vamprises` (mon.c:2899): a vampire killed as a bat, a wolf or fog rises with at least ten points, and breaks the closed door it was under.
- [ ] `mon_break_armor` (worn.c:1184): a big form bursts armor, cloak and shirt; a small one slips out of them; then gloves, shield, helmet and boots for hands, horns and feet. A mummy wrapping stays on where C lets it. The steed's part is M7.
- [ ] Every writer of a monster's species goes through `set_mon_data`. Name the ones that do not in the report.
- [ ] From wave 1: `grow_up` and `newcham` already have callers: `m_consume_obj` in `mgear/meal.rs` (G3; `grow_up` sets the species before `mondied`, as C) and `makemon/nature.rs` with `pm_to_cham` (C1). When they are real, take `OTHERS` out of `makemon_tests.rs`, the rule "pm_to_cham" out of its `waits_for`, and the `#[ignore]` of each test that names D2. The engine's own line of a polymorphed monster (`actions/wand.rs`, "The monster turns into a {name}!") gives way to `newcham`'s lines of C.
- [ ] From gate 1: `step_tests.rs` excuses `set_apparxy` call 8 of `walk-doors-stuff`: the chameleon's `female` is C's 1 and the engine's 0 (`newcham`, `mgender_from_permonst`). Take the excuse out.
- [ ] Not modelled, with their comment: an engulfer that changes shape around the hero, were creatures (M5b); the Rogue level (M6); long worms (M5b); the steed and the leash (M7).
- [ ] Tests: every call of the `shape-*`, `death-growup`, `death-vampire` and `death-wraith` traces; `a_kitten_grows_into_a_housecat`; `a_pet_grows_one_level_at_a_time`; `a_genocided_adult_kills_the_young_one`; `a_chameleon_changes_and_keeps_its_share_of_points`; `a_vampire_rises_from_its_bat`; `armor_bursts_on_a_giant_and_falls_off_a_mouse`; `protection_from_shape_changers_shows_the_true_form`; and the two ignored tests of `mpickup_tests` that wait for this card.
- [ ] Goldens may move where pets and shifters live long enough. Give the cause.

### Task P1: Pets: made, tamed, abused (Opus, lane `pets`)

**Ports** `newedog`, `free_edog`, `initedog`, `makedog`, `pet_type`, `tamedog`, `wary_dog`, `abuse_dog`, `dogfood`, `growl_sound`, `growl`, `yelp`, `whimper`, `beg`, `maybe_gasp`, `same_race`.

Also, of `domonnoise` (sounds.c:689), its head, its tail and the sounds of animals; speech is M5c. A familiar (the figurine and the spell) is M7.

**Files:** `crates/nethacked-sim/src/pets/tame.rs` and the new `pets/{make,food,sounds,race}.rs`; `crates/nethacked-sim/src/world.rs` (`new_with_character_and_ruleset` and `startingpet_mid` only); `crates/nethacked-data/src/roles.rs` (`spawn_starting_pet` only); `crates/nethacked-sim/src/monsters.rs` (only tameness); the new `crates/nethacked-i18n/src/monster_lines/pets.rs`; tests in the new `crates/nethacked-sim/tests/tame_tests.rs`.

- [ ] The pet of a new game (dog.c:222): the role's own, else the player's choice, else `rn2(2)`; `makemon` with no pack of its own, a saddle for the pony, the dog's name by role, `initedog`. Of the four roles with a name only the Barbarian is in the engine; the other names come with their roles (M7). "No pet" draws nothing. The choice comes in through A2; until then the engine keeps today's default.
- [ ] `initedog` (dog.c:46): tameness 10 for a domestic animal and 5 for others, never less than it had; training is the hero's charisma; hunger in 1,000 turns at the earliest.
- [ ] `dogfood` (dog.c:995) gives C's eight values in C's order (mextra.h:162), and a lower one is better. It draws through `obj_resists`, also for plain food, so each question about an item may cost a draw: no caller asks twice or stores the answer.
- [ ] `tamedog` (dog.c:1143): half of a sleep is taken, it wakes, becomes peaceful whatever follows, and stops fleeing. A tame one catches its food and eats it, or grows tamer (`rnd(10)`, two more with a blessed scroll). Humans, demons, minions and the covetous refuse. Thrown food is put on the floor before it is eaten. The moon is X1's clock and not the day of the test.
- [ ] Today's ways to tame (scroll, spell, thrown food, the role's pet) end in `tamedog`; list them in the report.
- [ ] `abuse_dog`: one less, or half with aggravation or conflict; `rn2(mtame)` chooses between a yelp and a growl; a pet that is leaving the level is silent.
- [ ] `wary_dog` (dog.c:1291): a pet killed by its master or abused more than twice comes back wild, `rn2(abuse + 1)` = 0 peaceful; any other draws `rn2(mtame + 1)`.
- [ ] The sounds: a sleeping monster makes none; the hallucinated verbs draw from C's list. The verbs are C's words, and the Ukrainian ones have their own gender and form.
- [ ] `same_race` asks X0's predicates and walks the table of growth for relatives (mondata.c:849).
- [ ] Tests: every `tamedog` and `dogfood` call of the `pet-*` and `startup-pet-*` traces; `a_new_game_has_its_pet_beside_the_hero`; `the_barbarians_dog_is_idefix`; `the_knights_pony_has_its_saddle`; `a_thrown_treat_tames_a_dog`; `a_tame_dog_catches_its_treat`; `a_human_is_not_tamed_but_grows_peaceful`; `poison_is_not_food_unless_it_resists`; `a_beaten_pet_turns_wild`; `a_pet_its_master_killed_comes_back_hostile`.
- [ ] From wave 1 (lane create): no function gives a new game its pet today. `makedog` goes into `new_with_character_and_ruleset` (`world.rs`), between `fill_first_level` and `u_init_inventory` (allmain.c:814), and calls `makemon` with `MmFlags::EDOG`; it sets `startingpet_mid`, which is always 0 now. `nethacked_data::spawn_starting_pet` makes a raw record and nothing calls it: it goes.
- [ ] Goldens may move: the first level's pet and its fields.

### Task P2: Pets: their turn (Opus, lane `pets`, after P1)

**Ports** `dog_move`, `dog_goal`, `dog_invent`, `dog_eat`, `dog_hunger`, `dog_starve`, `droppables`, `dog_nutrition`, `can_reach_location`, `wantdoor`, `finish_meating`, `max_passive_dmg`, `mon_reflects`.

`best_target` and `pet_ranged_attk` are P3's and have stubs until then.

**Files:** `crates/nethacked-sim/src/pets/dogmove.rs` and the new `pets/{goal,pack,eat,hunger}.rs`; `crates/nethacked-i18n/src/monster_lines/pets.rs`; tests in the new `crates/nethacked-sim/tests/dogmove_tests.rs`.

- [ ] The order of `dog_move` (dogmove.c:1004): hunger, what it carries and what lies here, the goal, the squares, the choice, the ranged attack, the step, the meal.
- [ ] `dog_invent`: the drop draws `rn2(udist + 1)`, then `rn2(apport)` only if that was not 0, then `rn2(10)`; each drop makes it less eager. Picking up draws `rn2(20)`, `rn2(udist)`, `rn2(apport)` in the same way (dogmove.c:416).
- [ ] `dog_goal` (dogmove.c:495): objects within five squares, in the order of the floor list of the level and not square by square, because `dogfood` and `rn2(8)` draw for each. Then the hero: closer, away, or -2 for "stay". Food in the hero's pack draws it nearer, and here `dogfood` draws again for each item until one fits. Out of sight it follows the tracks, then its last goal, then a door (`wantdoor`, S1's `view_from`).
- [ ] `dog_eat`: one of a stack of food, all of anything else; the apport grows only from food the hero handled (`invlet`); tameness grows to 20; the meal takes its turns in `meating`. `m_consume_obj` (G3) gives the effects.
- [ ] Hunger (dogmove.c:361): after 500 turns the maximum falls to a third and the line or the begging comes; after 750 it starves. Both numbers come from C's defines.
- [ ] The choice (dogmove.c:1087): a fight with another monster stands inside the loop, by the levels and the share of points, with `rn2(10)` for a floating eye and a cube, and the other strikes back on `rn2(4)`. Then displacing, the trap the hero knows (`rn2(40)`), food under the paw, the cursed thing (`rn2(13 * uncursedcnt)`), its own track when it is more than five squares away, and the distance with its three draws (`rn2(++chcnt)`, `rn2(3)`, `rn2(12)`, dogmove.c:1255).
- [ ] A step onto a cursed object says "steps reluctantly". The line names the top of the pile.
- [ ] `max_passive_dmg` asks the resistances of the attacker for each of the defender's passive attacks. `mon_reflects` names what reflects.
- [ ] `mattackm` is M5b's stub: the pet fights as far as today's code goes. Say in the report which calls of the traces stop there.
- [ ] Not modelled, with their comment: the leash and the steed (M7), a guardian angel (M5c), the price of eaten goods (M5c), regions (M6).
- [ ] Tests: every `dog_move` and `dog_goal` call of the `pet-*` traces; `a_dog_fetches_and_drops_near_its_master`; `a_hungry_dog_goes_for_food_before_its_master`; `a_dog_steps_reluctantly_on_a_cursed_thing`; `a_starving_pet_weakens_then_dies`; `a_full_kitten_eats_for_its_turns`; `a_pet_leaves_a_stronger_monster_alone`; `a_pet_does_not_touch_a_floating_eye_often`; `a_pet_in_the_next_room_comes_through_the_door`.
- [ ] No golden moves before T2 is merged; F2 answers for the ones that move then.

### Task V1: Other levels and other places (Opus, lane `travel`)

**Ports** `keepdogs`, `losedogs`, `mon_arrive`, `mon_leave`, `keep_mon_accessible`, `migrate_to_level`, `discard_migrations`, `mon_catchup_elapsed_time`, `set_mon_lastmove`, `update_mlstmv`, `m_into_limbo`, `migrate_mon`, `mnexto`, `maybe_mnexto`, `mnearto`, `ok_to_obliterate`, `deal_with_overcrowding`, `rloc`, `rloc_to`, `rloc_to_core`, `rloc_to_flag`, `rloc_pos_ok`, `tele_restrict`, `control_mon_tele`, `levl_follower`.

**Files:** `crates/nethacked-sim/src/mtravel/teleport.rs` and the new `mtravel/{levels,arrive,elapsed}.rs`; `crates/nethacked-sim/src/mon_types.rs` (`MigratingMon` only); `crates/nethacked-sim/src/actions/stairs.rs` (what the hero takes along, and the arrival); `teleport_theft_attacker` in `crates/nethacked-sim/src/world.rs`; the new `crates/nethacked-i18n/src/monster_lines/travel.rs`; tests in the new `crates/nethacked-sim/tests/travel_tests.rs`.

- [ ] Who comes along (dog.c:811): next to the hero, a pet or a stalker that does not flee (`levl_follower`), not helpless and not still waiting for the hero. One that eats or is trapped stays, with its line. A monster that leaves has `mx` 0 and the turn of its leaving.
- [ ] `MigratingMon` names its fields after C: `mux`, `muy` the level it goes to, `mtrack[2]` the one it left, `mtrack[1]` the square, `mtrack[0]` the code and flags (dog.c:917, GR4-15). Saves need no compatibility.
- [ ] `losedogs` in C's order (dog.c:303): those that wait for their own square, the companions, the other migrants, and those without room go back to wait for this level.
- [ ] A companion arrives on the hero's own square when it is free and `rn2(10)`, `rn2(5)` or `rn2(2)` gives 0 (tame, peaceful, hostile), else beside (dog.c:475). `goto_level` decides afterwards who keeps the square.
- [ ] A steed that comes along stands first in `fmon()`, before the monsters of the level (dog.c:431, GR4-7), with a test down and up again. Riding itself is M7.
- [ ] A migrant that was away longer than a turn wanders up to eight squares from its mark: inside a room a random square of it, outside two draws (dog.c:582).
- [ ] The time away (dog.c:635): blindness, sleep and flight end one turn short; a trap, confusion and stun each draw `rn2(turns + 1)`; tameness falls by one for 150 turns and at the end `rn2(wilder)` decides between wild and hostile; a starved pet is hostile; points return, one in 20 turns without regeneration. It runs for the monsters of a level the hero comes back to and for the migrants, and nowhere else is time away computed.
- [ ] `rloc` (teleport.c:1849): 50 random squares with `rnd(79)` and `rn2(21)`, then all the free ones shuffled by `rn2`. Refused squares are C's `rloc_pos_ok`. `rloc_to_core` gives C's lines with "next to you", "close by", "closer to you", "farther away" and, when the wand did it, names the wand; it clears the track, aims again and ends a hold. The hero's work is interrupted through `dochugw` without a move.
- [ ] `mnearto` can push another monster away, once. `mnexto` without room goes to `deal_with_overcrowding`, which sends the monster to wait.
- [ ] `tele_restrict` keeps its line. `throw/unicorn.rs` and the thefts call `rloc`, and `teleport_theft_attacker` goes.
- [ ] From wave 1: the note at `makemon.rs:114` gives `deliver_obj_to_mon` to V1, but it is dokick.c's (objects that travel between levels) and not on this card: change the note's milestone to M6.
- [ ] Not modelled, with their comment: the Wizard's stairs and tower, shopkeepers and their Kops, priests (M5c); the endgame (M8); the debug choice of a place, whose two functions keep C's `false`; the leash and the steed's own teleport (M7); long worms (M5b).
- [ ] Tests: the `mon_arrive` calls of the `pet-*` traces; `the_pet_beside_the_hero_comes_along_and_the_far_one_stays`; `a_chasing_orc_follows_down_the_stairs`; `a_pet_at_its_meal_stays_behind`; `a_pet_left_for_a_hundred_turns_is_less_tame`; `a_pet_left_for_two_thousand_turns_is_hostile`; `what_a_monster_carries_goes_with_it`; `a_crowded_stair_sends_the_last_one_away`; `a_teleported_monster_forgets_its_track`.
- [ ] Goldens move on the levels after the first. Give the cause.

### Task V2: Waking and hiding (Opus, lane `travel`, after V1)

**Ports** `wakeup`, `wake_nearby`, `wake_nearto_core`, `wake_nearto`, `wake_msg`, `seemimic`, `hide_monst`, `restrap`, `hideunder`, `maybe_unhide_at`, `see_monster_closeup`, `see_nearby_monsters`, `setmangry`, `peacefuls_respond`, `notice_mon`, `notice_all_mons`, `aggravate`, `big_little_match`.

**Files:** `crates/nethacked-sim/src/mtravel/wake.rs` and the new `mtravel/{hide,anger,notice}.rs`; the present anger of a struck monster in `crates/nethacked-sim/src/`: `peace.rs`, `uhitm.rs` and `throw/` (only those lines); every source of noise that wakes nobody today, listed in the report; `crates/nethacked-i18n/src/monster_lines/travel.rs`; tests in the new `crates/nethacked-sim/tests/wake_tests.rs`.

- [ ] `wakeup` (mon.c:4332): the line, awake, a disguise dropped (not one that looks like a monster), the meal ended, and only after an attack the growl of one that slept and `setmangry`.
- [ ] Noise (mon.c:4373): within the distance, 0 for the whole level; paralysis is not sleep and stays; a pet hears its master's call, and not while monsters move.
- [ ] `setmangry` (mon.c:4265): striking from an Elbereth costs five of alignment, or `rnd(5)` when it is low, and the engraving goes. A tame one is not angered. A peaceful one turns hostile with its line, or a growl when it has no speech, and the others who see it respond.
- [ ] `peacefuls_respond` (mon.c:4164) draws in C's order: a gasp `rn2(5)`, flight by `rn2(10)` against its level with `rn2(50)` turns, else anger; animals of one family `rn2(3)`, `rn2(4)`, `rn2(6)`, `rn2(25)`. `big_little_match` walks the table of growth.
- [ ] `restrap` draws `rn2(3)` only when the monster is out of sight and has no disguise (mon.c:4667). A mimic must be awake; `set_mimic_sym` (C2) chooses its look. The others hide only on room floor.
- [ ] `hideunder` (mon.c:4727): not while it holds the hero, is trapped, or stands on a trap that is no pit; an eel in water, a snake under an object that can hide it, a pet not under a cursed one; "You see" comes when a seen monster hides.
- [ ] `seemimic` opens the view when the disguise was a door or a boulder (S1's `does_block`).
- [ ] `aggravate` wakes the level and frees the frozen with `rn2(5)`; T2's shrieker calls it (mon.c:4104); its other callers (a potion, a spell, prayer) are named in the report if the engine has them. `hide_monst` runs for each monster of a level the hero comes back to, with its square taken out of the hero's sight for that call, and a mimic tries twice (mon.c:4806).
- [ ] The notices of `notice_mon` depend on an option that is off by default (`a11y.mon_notices`). The two functions stand behind it; the option itself is M8.
- [ ] From wave 1: a hero who hides is `w.plight.uundetected` (lane walk). Who moves a door, a boulder or a mimic calls `block_point`, `unblock_point` or `recalc_block_point` (lane sight): `seemimic` does.
- [ ] From gate 1: `step_tests.rs` excuses `m_move` call 17 of `walk-angry`: C's `mfndpos` gives 5 squares there and the engine 8 (`rn2(20)` at monmove.c:1963 against `rn2(32)`). Find whether the anger of this card explains it; then take the excuse out, or report the call.
- [ ] Not modelled, with their comment: priests and shopkeepers that pursue, guards and the watch, the quest guardians (M5c); buried zombies (M6); the camera (M7); the hero who hides (M7).
- [ ] Tests: the traces `sleep-noise`, `sleep-room`, `walk-hider` and those of O6 for hiders and sleepers; `a_struck_sleeper_wakes_and_growls`; `noise_wakes_the_near_and_not_the_far`; `paralysis_is_not_sleep`; `striking_from_elbereth_costs_alignment_and_the_engraving`; `a_peaceful_gnome_flees_when_its_friend_is_struck`; `a_snake_hides_under_a_rock_and_is_found_when_it_is_taken`; `a_mimic_takes_its_shape_again_unseen`; `a_found_door_mimic_no_longer_blocks_the_view`.
- [ ] Goldens may move: sleepers wake by noise. Give the cause.

### Task F2: Gate 2 fixtures and cross-lane tests (Sonnet, main checkout)

Every `walk-*`, `sleep-*`, `flee-*`, `items-*`, `shape-*`, `death-*` and `pet-*` trace replays by turns. The stubs left are those of M5b and M6.

- [ ] `the_minimal_name_is_for_debugging` (`monnam_tests.rs`) makes its tail case itself again, without depending on which monster `actor_at` finds first (F96).

## Wave 3

Written at gate 2 from the C sheets and the handoffs of wave 2. The lanes `turn`, `agent`, `terminal`, `browser`, `sim` and `tools` share no file: P3, V3 and A1 run one after the other in `turn`; A2 needs A1's commit; T3 and B1 need A2's; Z1, U1, K1, K2 and K3 run beside them (lanes guard, metrics and integrate: scripts and docs only; K3's `brief.py` and U1's touch different parts). From wave 3 on, one agent runs one card: P3, V3 and A1 are three agents one after the other, each with the report of the one before; the agent commits and reports, and the orchestrator runs `check-lane.sh` and sends back what fails (the owner, 2026-12-14: a batch agent of two cards grew to 870k tokens of context and wrote its whole cache again after each wait).

### Task P3: Whom a pet attacks, and monsters against monsters (Opus, lane `turn`)

**Ports** `score_targ`, `best_target`, `find_targ`, `find_friends`, `pet_ranged_attk`, `fightm`, `mdisplacem`.

**Files:** `crates/nethacked-sim/src/pets/dogmove.rs` (the stubs of `best_target` and `pet_ranged_attk` that F1 made) and the new `pets/target.rs`; `crates/nethacked-sim/src/mturn/fight.rs` (the stub of `mdisplacem`, and `fightm`); the new `crates/nethacked-i18n/src/monster_lines/fight.rs`; tests in the new `crates/nethacked-sim/tests/target_tests.rs`.

- [ ] `score_targ` (dogmove.c:738): the score of each case is C's, in C's order: the quest leader and guardians -5000; a peaceful of the pet's own faith; a target next to the pet; the hero or a tame monster; a friend behind the target (`find_friends` with 15); then the level and attack modifiers, the vampire shifter's level with its draw `rn2(m_lev / 2 + 1)` (dogmove.c:813), `rnd(5)` (830). A confused pet draws `rn2(3)` at the start (748) and again at the end (832); a pet that is not confused draws neither.
- [ ] `find_targ` (dogmove.c:663) walks C's line from the pet and stops where C stops: off the map, out of the pet's sight, at the square where the pet believes the hero is, at a monster it can see (not invisible unless it perceives, not hidden). `find_friends` (706) walks past the target the same way.
- [ ] `best_target` (845): none for a blind pet; every direction, the best score; with `forced` false a best score below 0 gives none.
- [ ] `pet_ranged_attk` (889): a hungry pet attacks one time in five (`rn2(5)`, 907; a minion is never hungry); the hero is attacked through `mattacku`, a monster through `mattackm` (both stubs of M5b: their answers decide only `MMOVE_DIED`, `MMOVE_DONE`, `MMOVE_NOTHING`); the target answers back if hit and alive, `rn2(4)` and it can see (934-948); a forced pet that missed makes its noise (`domonnoise`, 965).
- [ ] `fightm` (mhitm.c:106): under conflict, after `resist_conflict` and `itsstuck`, the first neighbour that is alive is attacked; the holder lets the hero go one time in four ("%s releases you!", 135); a second blow if the first hit, `rn2(4)` and the defender has more movement than `rn2(NORMAL_SPEED)` (156).
- [ ] `mdisplacem` (mhitm.c:179): fails one time in seven (`rn2(7)`, 199) and for a grid bug on a diagonal; a hider is uncovered, a mimic's disguise dropped (`seemimic`), and the one pushed wakes, stops waiting and stops eating (mhitm.c:206-214); a cockatrice turns the one who pushes to stone unless it wears gloves (`mon_to_stone`, `monstone`: stubs of M5b where they are not real); "%s moves %s out of %s way!" when seen; the two swap squares as C does.
- [ ] Every `dog_move` call of the `pet-*` traces that stopped at `best_target` or `pet_ranged_attk` (P2's report) now goes further; those that stop at `mattackm` or `mattacku` name M5b. The two `m_move` calls held back by `mdisplacem` (W2's report) agree.
- [ ] Not modelled, with their comment: the attacks themselves (M5b); a quest leader's anger (M7); the Astral Plane's priests (M8).
- **Tests:** `a_pet_scores_targets_as_c_does`, `a_pet_never_picks_the_quest_leader`, `a_confused_pet_draws_twice`, `a_hungry_pet_attacks_from_afar_one_time_in_five`, `conflict_makes_neighbours_fight`, `a_monster_fails_to_push_past_one_time_in_seven`, `a_cockatrice_cannot_be_pushed_bare_handed`, and the replays above.
- **Goldens:** may move, if a game of the goldens has a pet with a ranged attack or conflict. Prove the cause.

### Task V3: What the hero finds (Opus, lane `turn`, after P3)

**Ports** `attack_checks`, `stumble_onto_mimic`, `that_is_a_mimic`, `map_invisible`, `unmap_invisible`, `mfind0`, `warnreveal`.

**Files:** `do_attack` in `crates/nethacked-sim/src/actions/doors.rs`, `search_spot` in `crates/nethacked-sim/src/actions/mod.rs`, `crates/nethacked-sim/src/{moveloop,pager}.rs`, `crates/nethacked-sim/src/identify/by_detect.rs`; the new `crates/nethacked-sim/src/uhit/checks.rs`; `crates/nethacked-i18n/src/monster_lines/fight.rs`; tests in the new `crates/nethacked-sim/tests/find_tests.rs`.

- [ ] `attack_checks` (uhitm.c:189), in C's order: no attack from inside an engulfer; `F` fights whatever is there; a monster the hero cannot spot: "Wait! There's %s there you can't see!" (233), the remembered mark is set and the turn is spent, a sticky mimic holds her; a disguised monster is uncovered (`stumble_onto_mimic`); a hidden one: "Wait! There's a hidden monster there!" (290), or "Wait! There's %s hiding under %s!" (292), or the hallucinated line (286); a peaceful one asks "Really attack %s?" when `confirm` is set (uhitm.c:318, `paranoid_query`). Each `return` of C is a return here.
- [ ] `stumble_onto_mimic` (uhitm.c:6284) and `that_is_a_mimic` (6201): the line of C for each kind of disguise (furniture, an object, a trapped chest, a monster), blind or not, invisible or not; a sleeping or frozen mimic is named "a sleeping %s" (uhitm.c:6259-6264, which C marks BUG for a paralyzed one: keep C's text).
- [ ] `map_invisible` (display.c:380) and `unmap_invisible` (390): the remembered `I` is set where a monster was felt and cleared where none is; the hero's own square never has one.
- [ ] `mfind0` (detect.c:1965) and `warnreveal` (2114): searching beside a hidden monster or a mimic finds it ("You find %s.", 2008; "You feel an unseen monster!", 2005); a warning finds it with "Your danger sense causes you to take a second %s." (1985); each call of C's `exercise` is made.
- [ ] The traces `walk-mimic`, `walk-hidden`, `walk-unseen-bump` and `pet-swap` (O6) replay by turns.
- [ ] Not modelled, with their comment: the steed (M7); the hero who hides or is polymorphed (M7); a displaced image (M5b).
- **Tests:** `walking_into_a_mimic_names_it_and_costs_the_turn`, `an_unseen_monster_leaves_its_mark`, `searching_finds_a_hidden_monster`, `attacking_a_peaceful_asks_first`, `a_hidden_monster_under_an_object_is_named`, `the_mark_goes_when_nothing_is_there`.
- **Goldens:** may move (a search that finds a monster). Prove the cause.

### Task A1: What the hero is told about a monster (Opus, lane `turn`, after V3)

**Ports** the monster parts of pager.c: `look_at_monster` (pager.c:422) and the monster branch of `lookat` (657), what `;` and `:` say; the lines and refusals of naming a monster that N1's `mgivenname_prompt` and `do_mgivenname` do not give yet.

**Files:** `crates/nethacked-sim/src/pager.rs`; `crates/nethacked-i18n/src/monnam/` (lines only); `crates/nethacked-agent/src/look.rs` (only to call the engine instead of its own text); tests in the new `crates/nethacked-sim/tests/pager_tests.rs`.

- [ ] `look_at_monster` gives C's text in C's order (pager.c:433-475): "tail of " for a long worm's tail, the health word of `monhealthdescr`, "tame " or "peaceful ", the name from N1's `x_monnam`, then ", swallowing you" or ", engulfing you", ", being held" or ", holding you", ", can't move (paralyzed or sleeping or busy)", ", asleep", ", meditating", ", leashed to you", ", trapped in %s"; and `monbuf`, how the hero perceives it (pager.c:489-552): "normal vision", "see invisible", "infravision", "telepathy", "astral vision", "monster detection", "paranoid delusion", "warned of %s". Read it in C (`sed -n 422,560p NetHack-5.0.0/src/pager.c`): the function is static and has no card in the logic index.
- [ ] `lookat` for a monster's square, for the remembered mark `I` ("remembered, unseen, creature") and for a warning; `;` (farlook) and `:` use them through the engine. Every text in English and Ukrainian.
- [ ] The rest of naming: the refusals and lines of `docallcmd`'s monster row that N1 did not port (A2 wires the key).
- **Tests:** `farlook_tells_a_tame_monster`, `farlook_tells_how_the_hero_sees_it`, `farlook_on_the_mark_of_an_unseen_monster`, `naming_a_unique_monster_is_refused`.
- **Goldens:** none move (text only).

### Task A2: Monsters in the API (Sonnet, lane `agent`, after A1's commit)

**Files:** `crates/nethacked-agent/src/` (`command.rs`, `arms/naming.rs`, `stage.rs`, `status.rs`, the new-game parameters), its tests.

- [ ] `#name` and `C` reach `do_mgivenname` and N1's prompt from the agent API and its JSON and GraphQL forms; a refusal comes back as the engine's line.
- [ ] A new game takes the pet: `CharacterConfig.pettype` (dog, cat, horse, none, or C's choice, the default since P1) from the API; the names of the pet (`dogname`, `catname`, `horsename`) are not options yet.
- [ ] `stage` can place a monster sleeping, tame, peaceful, hidden, disguised as an object or furniture, armed (a weapon from the item list) or fleeing (with its turns), for the tests of T3 and B1.
- [ ] The first status line gives way in Ukrainian before it passes 80 columns (finding F90).
- [ ] The screen draws C's `I` (GLYPH_INVISIBLE) where the level remembers an unseen monster, in `crates/nethacked-agent/src/screen.rs` (the handoff of V3 and A1), so `;` on it names the remembered, unseen creature; a test in `crates/nethacked-agent/tests/`.
- **Tests:** in `crates/nethacked-agent/tests/`, one for each step; `scripts/plan/api_map.py --flow Call` lists every arm.

### Task T3: The terminal (Sonnet, lane `terminal`, after A2's commit)

**Files:** `crates/nethacked-tui/src/` and its tests.

- [ ] A tame monster is drawn as C's `hilite_pet` draws it (an inverse or underlined glyph, as the terminal can); the remembered `I`; a disguised monster as its disguise.
- [ ] The pet's choice at a new game: a command-line argument `--pet dog|cat|horse|none|random`, by default C's choice.
- [ ] `C` and `#name` with the engine's prompt and refusals.
- **Tests:** `flow_tests.rs` (a tame monster's glyph, `--pet none`, naming).

### Task B1: The page (Sonnet, lane `browser`, after A2's commit)

**Files:** `web/play/`, `crates/nethacked-wasm/src/`, `scripts/web-smoke/steps.mjs`.

- [ ] A tame monster is drawn as C's `hilite_pet` draws it (an inverse or underlined glyph, as the page can); the remembered `I`; a disguised monster as its disguise.
- [ ] The pet's choice at a new game: a row of the new-game form, by default C's choice.
- [ ] `C` and `#name` with the engine's prompt and refusals.
- [ ] `scripts/web-smoke.sh` gains steps for the pet and for naming it. Every browser run is `--headless=new` with its own `--user-data-dir`; never a window, never the owner's Chrome.
- **Tests:** the page tests and the smoke test.

### Task Z1: Cleanup (Sonnet, lane `sim`)

- [ ] Every `(M5)` mark in `crates/` answered: done, or a later milestone (M5b, M5c, M6, M7; the hatching of eggs is M7; in `hero_turn` the sounds of a level M5c and M6, lycanthropy M5b, polymorph M7); leashes re-labelled M7.
- [ ] Hand-written species tests (`has_flag`, glyph comparisons) replaced by X0's predicates; the old spawn helpers gone if nothing calls them (`can_see_tile` went with T19).
- [ ] `nasties[]` (wizard.c:31) extracted into the generated tables, and D2's `pick_nasty` reads it instead of its fallback (D2's gap).
- [ ] Fixtures of one hero: the test helpers that build a world for a hero alone (`world()`, `room()`, `arena_world` and the like in `crates/nethacked-sim/tests/`) take `PetType::None` from one shared helper in `tests/support/`, so a change to the new game's draws does not move them (gate 2: about ten tests moved by `makedog`).
- [ ] `find-data-copies.py --check`, `check-no-static-tables.sh` pass.

### Task U1: A new version of NetHack (Sonnet, lane `tools`)

The owner asked for it on 2026-12-13: when NetHack releases a new version, the work to follow it should come as a list, not as a search. The port keeps C 5.0.0's behaviour until the owner decides to move; this card only makes the move cheap.

- [ ] **One place names the C version.** About twenty scripts name `NetHack-5.0.0` or `data/nethack-5.0` (`c_logic.py`, `c_tables.py`, `gen_rust.py`, `gen_mondata.py`, `engine_map.py`, `call_clusters.py`, `brief.py`, `sheet_skeleton.py`, `check-plan-refs.py`, `find-data-copies.py`, `behaviour-coverage.py`, the oracle's `build.sh`, `mkpatch.sh`, `coverage.py`, `coverage.sh`, `record.py`, `check-lane.py`, `regen-generated.sh`). They take it from one module (the C tree from `$NETHACK_SRC`, else the default; the data folder from the version in the tree's `include/patchlevel.h`). Nothing else changes: on today's tree every generated file is the same bytes.
- [ ] **`scripts/plan/upstream_diff.py <old C tree> <new C tree>`.** It diffs `src/` and `include/`, maps each changed hunk to the functions of the logic index (line ranges in each tree, so renamed and moved functions are matched by name), and prints a work list in Markdown, grouped by the cards of the plans that ported each function: the C functions changed, added and removed; for each the Rust files that cite it (`rust_src`), its tests (`rust_test`), the oracle traces that reach it (`tests/oracle/coverage.tsv`), the parity rows whose evidence names those files; the changed texts (a diff of `logic-messages.tsv` made from each tree); the changed data (each generator run on both trees, the tables compared); the macros of `include/` whose values changed, with the functions that use them. It never edits the repository.
- [ ] **The kit says where its patch stops.** `scripts/oracle/build.sh` on a new tree names each hunk of `rnglog.patch` that does not apply, with its C function, instead of failing as a whole.
- [ ] Tests (in `scripts/tests/`): on a copy of `NetHack-5.0.0` with one planted change (the fix of NetHack#1787 in `mpickstuff`: `distant_name(otmp3, doname)`), `upstream_diff.py` lists `mpickstuff`, `crates/nethacked-sim/src/mgear/pickup.rs`, the test `mpickup_tests`, the traces that reach the line, and the changed text; on two equal trees it prints nothing to do. A copy where a function moves inside its file lists no change for it.
- [ ] `docs/workflow.md` gains a short section *A new version of NetHack*: the steps (new tree, `upstream_diff.py`, the kit, the generators, a wave of repair cards from the list, the traces recorded again, goldens with the version as their cause) and the owner's rule that the port moves to a new version only by the owner's decision, in one release.
- [ ] Report: the list for the commits of NetHack's `NetHack-5.0` branch since 5.0.0 that touch `src/` (read-only from GitHub, `gh api`), as a measure of what a 5.0.1 would cost: changed functions in ported areas, by milestone.

### Task K1: Guards that hold for any agent (Sonnet, lane `guard`)

Gate 2 showed what an agent outside the plan does to a red tree: it deleted three tests, ignored three more, commented out an assert, pushed `feat/m5` with CI red and pushed a gate tag (`8e10a501` took it back). A brief binds only the agents we start; these checks bind every commit.

- [ ] **`scripts/check-test-weakening.py --base <rev> [--head <rev>]`.** For each commit in the range it finds, in `*.rs` files: a `#[test]` function that is gone (by name, per file; a test moved to another file is not gone), a new `#[ignore`, an `assert*!`/`prop_assert*!` line removed or turned into a comment, and an `assert_eq!`/`assert_ne!` whose expected side changed in a test function. Each one must be named in a trailer of the commit that made it: `Test-change: <test name>: <reason>` (one per test). Exit 1 with `<commit> <file>:<line> <test>: <what>` for each one that is not named. A merge commit is checked against its first parent. Standard library and `git` only.
- [ ] **Hooks.** `scripts/hooks/commit-msg` runs it on the staged diff with the message being written (`--staged --message-file <path>`); `scripts/setup-hooks.sh` installs it beside `pre-commit`. `scripts/hooks/pre-push` refuses: a push of any `refs/tags/m5-gate-*` or `refs/tags/v*` (tags are the owner's and the orchestrator's, made by hand with `NETHACKED_TAG_PUSH=1`), and a push to `refs/heads/feat/*` or `main` whose new head has no stamp of a passed `check-all.sh` (below), unless `NETHACKED_PUSH_UNCHECKED=1`. Both hooks print how to pass them; both warn and pass on a fault of their own, as `pre-commit` does.
- [ ] **The stamp.** `scripts/check-all.sh`, when every step passed on a clean tree, writes `<git common dir>/nethacked-checked/<sha>` (the date and the steps); `--fast` writes none.
- [ ] **CI.** The test step of `.github/workflows/lean_action_ci.yml` runs with `--no-fail-fast` (so CI and `check-all.sh` show every failing test in one run), and a new step runs `check-test-weakening.py --base <merge base with origin/main>` on a push and a pull request. Hooks can be skipped with `--no-verify`; CI cannot.
- [ ] Tests in `scripts/tests/test_check_test_weakening.py` on a temporary repository: a deleted test, a test moved to another file (passes), a new `#[ignore]`, a commented assert, a changed expected value, each with and without its trailer; a merge commit. `scripts/tests/test_hooks.py` gains the two new hooks (the tag push refused, the unchecked push refused, the stamp accepted, both variables).
- [ ] `docs/workflow.md`, section *Guards*: what each check refuses and the trailer; `CLAUDE.md` is not touched (the owner's).

### Task K2: Metrics that answer the questions (Sonnet, lane `metrics`)

At gate 2 the answers came from reading transcripts by hand: cache rewrites after every wait, 62% idle of unknown cause, 21 failures that one change explained. `pipeline_metrics.py` should print them.

- [ ] **Tokens per agent:** input, cache read, cache write, output; the peak context of one request; the number of full cache rewrites (a request whose cache write is more than half its context) and the gap before each (`pipeline_metrics.py`, new columns and the JSON fields; one assistant message is counted once, by its id).
- [ ] **Idle by cause:** a usage limit (a gap that ends at or after a line of the harness about the limit, or a run of `rate_limit`/`overloaded` errors), waiting on its own background command, waiting on a coordinator message, unexplained. The table keeps `idle` and adds one column per cause.
- [ ] **Every agent, not only the batches:** the main session's own transcript (`<session>.jsonl` beside `subagents/`) as one row `orchestrator`, and the agents of workflows (`subagents/workflows/*/agent-*.jsonl` or wherever the harness keeps them: find them, do not guess), each with its workflow's name.
- [ ] **`scripts/plan/gate_metrics.py <previous gate tag> <head> [--test-log <file>]`:** tests at both refs (count of `#[test]`, `#[ignore`), tests removed and ignored in between (by name, with the commit); from a `cargo test` log: failing tests grouped by binary, the ten slowest binaries with their time and test count, the total time; from the stamps of K1 (if present) the `check-all.sh` runs and their times. Markdown on stdout.
- [ ] **Outcome per card:** tokens per C line (the card's lines from `engine_map.py --size --card`), the agreement lines that trace tests print (`N calls, M agreed`, collected from a test log by a pattern the tests already use), the stubs left per card (`stubs.py`).
- [ ] Tests in `scripts/tests/test_pipeline_metrics.py` and a new `test_gate_metrics.py` on small hand-made transcripts and logs: a rewrite after a 12-minute gap, a limit gap, a background wait, a workflow agent, a removed and an ignored test.
- [ ] `docs/pipeline-metrics.md` gets a short *How to read* header naming each column; the table of gate 2 is written with the new columns.

### Task K3: Integration before the gate (Sonnet, lane `integrate`)

At gate 2, 21 tests failed after the merges; about ten were one seed shift (every game got a pet), five were `dmonsfree`, two asserted a stub that another lane had made real. All were visible the moment the lanes were done.

- [ ] **`scripts/plan/trial_merge.sh <base> <lane>...`:** a temporary worktree at `<base>`, merges the lanes' heads in the order given (stops and names the first conflict), runs `cargo test --workspace --no-fail-fast` and prints the failing tests by binary, then removes the worktree (also when stopped). The orchestrator runs it when two or more lanes of a wave are done, before the gate.
- [ ] **`stubs.py --tests`:** for each stub of the plan's table, the tests that assert it was entered (`take_entered_stubs().contains(&"<name>")` and the like) with file:line; `brief.py` lists, for each card, the tests that assert its stubs: the card must change them to assert what the port does.
- [ ] **`apply_rows.py` refuses a row that two reports of one call write** (`<row>: written by <a>:<line> and <b>:<line>`), exit 1, unless `--later-wins` (today's behaviour). A gate writes such a row itself, from both.
- [ ] **`brief.py`:** the batch rhythm ends with the commit and the report; the agent does not run `check-lane.sh` (the orchestrator runs it and sends back what fails). The report goes to `<worktree>/.reports/<card ids>.md` (git-ignored through the common `info/exclude`, which the script adds), not to the home folder, which one agent could not write.
- [ ] **Measure, then decide:** (a) the link time of the 129 test binaries of `nethacked-sim` against one binary made of them as modules, on a copy, timed cold and after a one-line change in `nethacked-sim`; (b) why the compiler cache has no hits (`sccache --show-stats` before and after a build of one worktree, with and without `CARGO_INCREMENTAL=0`). Report both with numbers; change nothing for (a) or (b) in this card.
- [ ] Tests in `scripts/tests/` for `trial_merge.sh` (two toy lanes in a temporary repository: one clean, one in conflict), `stubs.py --tests`, `apply_rows.py` (two reports on one row, with and without `--later-wins`), `brief.py` (the new rhythm and report path).

### Task K4: One test binary for the engine (Sonnet, main checkout, at gate 3)

K3 measured it on a copy (2026-12-15): the 141 test binaries of `nethacked-sim` against one binary with a module per file: a cold build 33.6 s against 19.1 s, a rebuild after a one-line change in the crate 12.8 to 13.8 s against 2.7 s, the build folder 2.9 GB against 0.87 GB; no test needed a change. Every agent rebuilds the crate's tests after each edit, so this is the largest saving of the pipeline. It moves every test file, so it runs at gate 3, after the lanes that add tests to the crate (P3, V3, A1, Z1) are merged and before the next wave branches.

- [ ] `crates/nethacked-sim/tests/*.rs` move into `crates/nethacked-sim/tests/all/` as modules of one new main file in that folder (the folder `support/` stays a module they share); the names of the tests stay as they are, so a test is found by `cargo test -p nethacked-sim --test all <file>::<test>`.
- [ ] Every tool and document that names a test file or runs `--test <file>` follows: `scripts/check-lane.py`, `brief.py` (its test commands), the paths that `c_logic.py --join`, `behaviour-coverage.py`, `find-name-tests.py`, `check-parity-evidence.py` and the parity tables read (a test named by its file keeps working), `docs/workflow.md`, `tests/oracle/README.md`. `grep -rn -- '--test ' docs scripts` names nothing that no longer exists.
- [ ] Measured on the merged tree, before and after: `cargo test -p nethacked-sim --no-run` cold and after a one-line change in `crates/nethacked-sim/src/lib.rs`, the size of `target/debug`, and the whole `cargo test --workspace` time. In the report and in `docs/pipeline-metrics.md`.
- [ ] `check-all.sh` passes; the number of tests that run is the same before and after (`gate_metrics.py`).

### Task K5: What a card costs (Sonnet, lane `metrics`, after K2)

K2's tables rank agents by output tokens, and output is 13% of what the session of waves 2 and 3 cost at list prices: cache reads are 63% and cache writes 24% (measured 2026-12-18, `docs/pipeline-metrics.md`). A session that is continued in a new one copies its transcripts, so the same agents are counted twice. `pipeline_metrics.py` should print what a run costs and why.

- [ ] **Dollars per agent**, at list prices, as input, cache write, cache read and output. One table in `pipeline_metrics.py` holds the prices per model family, in dollars per million tokens (input, 5-minute write, 1-hour write, cache read, output): Opus 5.5 4 / 5 / 8 / 0.20 / 20; Sonnet 5.5 2 / 2.50 / 4 / 0.10 / 10; Fable 5.2 8 / 10 / 16 / 0.20 / 40; Haiku 5.5 0.10 / 0.125 / 0.20 / 0.01 / 0.50, and five times that for a request whose prompt (input plus cache read plus cache write) is over 100,000 tokens. The two kinds of cache write are in the request's `usage.cache_creation` (`ephemeral_5m_input_tokens`, `ephemeral_1h_input_tokens`); a request without that object is all 5-minute. The model is `message.model` of each request, not the launch parameter. A request of a model the table does not know stops the run with the model's name and exit 2; a message without usage (the harness writes some, with the model `<synthetic>`) is skipped.
- [ ] **What made the cost, per agent:** the model (each one, if it changed), the effort (the `effort` field of the request's line, where the harness writes one), requests, tool calls per request, the context of the first request, the mean and the peak context, compactions (a request whose context is under 70% of the one before it), the share of thinking in the output (`usage.output_tokens_details.thinking_tokens`), and the dollars of full rewrites by the gap before them: under 5 minutes, 5 to 60, over 60.
- [ ] **No message twice:** one set of message ids for the whole run; a request whose id an earlier transcript already gave is skipped. The script takes several session directories, and the earlier one keeps the message. The output says how many requests were dropped as copies.
- [ ] **A total line** under the table: dollars and the four shares. `--by-model` prints the same total per model.
- [ ] **`gate_metrics.py`:** dollars per 1,000 C lines beside the tokens per C line of each card, from the same price table (imported, no second copy).
- [ ] Tests in `scripts/tests/test_pipeline_metrics.py` and `scripts/tests/test_gate_metrics.py` on small hand-made transcripts: a 1-hour and a 5-minute write priced apart, a Haiku request over 100,000 tokens, an unknown model (exit 2), the same message id in two sessions counted once, a compaction, two tool calls in one request.
- [ ] The *How to read* header of `docs/pipeline-metrics.md` names the new columns. The dated section with the numbers is the orchestrator's.

### Task K6: The map answers what a porter searches for (Sonnet, lane `tools`, after K5)

V3, the first card run as `porter`, spent 243 of its 287 tool calls searching and printing code (`docs/pipeline-metrics.md`, 2026-12-18): the map named no engine counterpart for any of its seven functions. Three holes made the searches. For `attack_checks` the index gives one callee, `paranoid_query`, while the C body calls 29 names. A callee that no Rust line cites is dropped from the list, though the engine has a function of that name (`canseemon`, `glyph_at`). And the map does not say who calls a function in C (`attack_checks` is called at uhitm.c:521, dokick.c:138 and apply.c:3493), which is where a new function is wired in. `~/.cache/nethacked-m5a/k6/v3-lookups.txt` lists the 179 Rust function names and the 8 C functions that V3 looked up by search.

**Files:** `scripts/plan/engine_map.py`, `scripts/plan/c_rust_map.toml`, `scripts/plan/brief.py`, `scripts/tests/test_engine_map.py`, `scripts/tests/test_brief.py`; the *Report* section of `docs/workflow.md` (one line).

- [ ] **Every callee.** The callee list of a function takes its names from the C body (a name followed by `(` that is a C function or a function-like macro of `include/*.h`), not only from the index's `calls`. Each one is printed and none is dropped: with the Rust lines that cite it; else with the Rust function of the same name in `crates/*/src`, marked `by name`; else `none`. A macro is marked as one, with its header and line. Sorted, at most 40, then the count of the rest. The message and RNG functions that the map leaves out today stay out, and so do the string functions of C (`Sprintf`, `Strcpy`, `strcmp`).
- [ ] **C callers.** A new section after the counterparts: every C function whose body calls this one, found in the C source so that a caller the index lacks is seen, each with the C file and line of its calls and with its engine counterpart, printed as a callee's is. At most 15 callers, then the count of the rest.
- [ ] **Candidates for an unmapped name.** Under the `unmapped:` line, one line for each unmapped name that `crates/*/src` has an item for under the same name up to case and underscores (a function, a constant, an enum variant, a field): at most three places each, marked `by name`. `Detect_monsters`, `Underwater` and `S_EEL` are V3's cases. A candidate is a place to look and not a mapping; the section says so in one line.
- [ ] **What V3 found goes into the map file.** For each name the map leaves unmapped for V3's seven functions (`attack_checks`, `stumble_onto_mimic`, `that_is_a_mimic`, `map_invisible`, `unmap_invisible`, `mfind0`, `warnreveal`), read what V3's code uses for it (V3 is on `lane/turn` and not in this lane: `git diff --stat 484bac05 lane/turn` lists its files, `git show lane/turn:<path>` prints one) and add the entry to `c_rust_map.toml` when the Rust it names is in this lane's tree (`scripts/tests/test_c_rust_map.py` greps it). A name with no engine expression yet stays unmapped, and the report lists it.
- [ ] **The report line `map:`.** The report of a brief (`brief.py`) and of `docs/workflow.md` gets a section `map:` between `gaps:` and `strings:`: one line for each C name the worker had to find by search, as `- <C name> -> <Rust expression> (<file> <symbol>)`, or `map: none`. The orchestrator adds the lines to `c_rust_map.toml` at the gate. `apply_rows.py --check` passes on a report that has the section (a test).
- [ ] **The measure.** This lane's tree does not have V3. Run the map for V3's seven functions on it and count how many of the 179 Rust names of `v3-lookups.txt` the output holds, before the change and after. The report gives both counts, and the names still missing by reason: made by V3 itself, a test, not a callee or caller of the seven, other.
- [ ] Tests in `scripts/tests/test_engine_map.py` on its small tree: a callee that only the C body shows, a callee found by name, a macro callee, a caller the index lacks, a candidate for an unmapped name, each cap. `sheet_skeleton.py` prints the new sections at the head of a skeleton with no change of its own; its tests pass.
- [ ] The map stays deterministic. The time of `engine_map.py --card V3` before and after goes into the report.

### Task Q1: The kit after the gate 1 review (Sonnet, lane `oracle`, after A1's commit)

The gate 1 review (GR5 in `docs/findings.md`) found two scenes that do not show their subject, one that does not reach its branch, and faults of the recorder, the coverage table and the loader. The C lines and the repro of each finding are in the saved review result; the launch names the file.

**Files:** `scripts/oracle/`, `tests/oracle/`, `crates/nethacked-sim/src/oracle/looks.rs`, the replay support and the tests of the three scenes in `crates/nethacked-sim/tests/`, `crates/nethacked-i18n/src/monster_lines/create.rs`.

- [ ] **GR5-14, `death-undead`.** The scene makes the mummies and zombies its README names by C's own species numbers (the order of `include/monsters.h`, which `data/nethack-5.0/monsters.toml` keeps), not by 192 to 199; each dies and leaves its corpse, and the README and the trace agree.
- [ ] **GR5-15, `pet-nowhere`.** The stairs stand on floor: placed after `des.finalize_level()` or by the level's own coordinates (sp_lev.c `lspo_map`). The trace records `u_collide_m` and the `mnexto` of the gnome, and a `@calls` line asserts both.
- [ ] **GR5-20, `pet-away-long`.** The hero stays away long enough for `mon_catchup_elapsed_time` to turn the pet wild (dog.c:691), and `@calls mon_arrive` asserts the record. If C cannot be staged so, the README says what the scene shows.
- [ ] **GR5-17.** `record.py` gives C a HOME of its own, so no file of the account enters a recording: with NETHACKOPTIONS that is not a file name C still reads the default file, found through HOME (cfgfiles.c:309). The test of two recordings stays.
- [ ] **GR5-21.** Only a failed `@want` takes the next seed. Any other `RecordError`, the driver's watchdog among them, fails the recording with its reason.
- [ ] **GR5-18.** `coverage.sh` merges the profile of the attempt whose trace is stored, not of every attempt; `tests/oracle/coverage.tsv` is made again.
- [ ] **GR5-19.** `apply_looks` gives a shuffled kind C's toughness and color with its description, and its material where C shuffles the material of the class (o_init.c:131-146); the `looks` line carries what the loader needs. A test with a kind whose material differs.
- [ ] **F107.** The replay applies the kit's `monset tame`, so the pets of a scene are tame in the replay.
- [ ] **GR5-10**, beside the kit: the Ukrainian line of a new monster takes the plural verb when the name is plural (makemon.c:1493-1498, `vtense`), with a test.
- [ ] The three scenes are recorded again. Every other stored trace stays the same bytes, or the report names each that changed and why. The replay tests that read the three scenes (`death_tests.rs`, `dochug_tests.rs`) give their new counts; a call that now differs is not excused without its C line.
- **Report handoff:** for each scene recorded again, the calls recorded and how many agree; each call that differs, with its function and C line, for the engine repair.

### Task Q2: The engine after the gate 1 review, and `pick_nasty` (Opus, lane `turn`, after A1's commit)

The engine findings of the gate 1 review (GR5 in `docs/findings.md`) and the one body Z1 left a stub (F103). The C lines and the repro of each finding are in the saved review result; the launch names the file. Each repair has a test that fails before it.

**Files:** `crates/nethacked-sim/src/sight/`, `crates/nethacked-sim/src/monnam.rs`, `crates/nethacked-sim/src/monmove/`, `crates/nethacked-sim/src/makemon/`, `crates/nethacked-sim/src/mgear/`, `crates/nethacked-sim/src/mdeath/form.rs`, `crates/nethacked-sim/src/oracle/rooms.rs`, `crates/nethacked-arena/src/lib.rs`, `crates/nethacked-sim/tests/`.

**Ports:** `pick_nasty`.

- [ ] **`pick_nasty`** (wizard.c:538-581) over the generated `NASTIES`, in C's order with its draws: the second roll on the Rogue level for a species whose letter is not a capital; `big_to_little` for a species that is genocided, at or above `difcap`, or on the wrong side of Gehennom; the substitute only when it is not genocided and not a juvenile ("baby ", " hatchling", " pup", " cub"). `select_newcham_form` and `doppelganger_form` lose their fallback, and `every_recorded_newcham_agrees` gives its new count.
- [ ] **Sight.** GR5-1: lights are placed only in `vision_recalc` (light.c:169 `do_light_sources`, called at vision.c:703), so a monster that moves with a light does not rebuild the view by itself. GR5-2: `note_point` does not take a tile change nobody announced for its caller's own (vision.c:865-907). GR5-3: the `saddled` of `view_of` follows do_name.c:943.
- [ ] **Walk.** GR5-4 and GR5-16: the loader takes `rtype >= SHOPBASE` for a shop (`include/mkroom.h:66`), and the replays of `mpickstuff`, `m_move` and `mfndpos` in a general store give their new counts. GR5-7: the four Sokoban tests read the level's `sokoban_rules` (`include/rm.h:538`, cleared at trap.c:7082); if the engine keeps no such flag, each carries the `not modelled` note that `pickup/lift.rs` has. GR5-6: `rock()` reads the trace's `flags` plane and excuses only a square whose wall nobody digs (`may_dig`, hack.c:923).
- [ ] **Create.** GR5-8: after `unmakemon` the artifact can be made again (makemon.c:1535, mkobj.c:2525 `discard_minvent`). GR5-9: `first_level.rs` passes RLOC_NOMSG (allmain.c:813).
- [ ] **Gear.** GR5-11: `mon_givit` calls `should_givit` for the giant's strength too (mon.c:1817-1823, eat.c:961). GR5-12: `mpickstuff` reads the shopkeeper's own state, C's `isshk` and `inhishop` (mon.c:1853). GR5-13: `STUBS` of `mpickup_tests.rs` lists only what is still a stub, so `every_recorded_meal_agrees` can fail for a meal.
- **Report handoff:** the replay counts that moved, by test; what stays excused and why.

### Task Q3: What the repairs left (Sonnet, lane `oracle`, after the merge of Q1 and Q2)

Three small things that the repairs Q1 and Q2 and card B1 found: F123, F128 and F129 of `docs/findings.md`.

**Files:** `crates/nethacked-sim/src/oracle/monsters.rs`, the pet replay test in `crates/nethacked-sim/tests/`, `crates/nethacked-sim/src/makemon/appears.rs`, `crates/nethacked-i18n/src/monster_lines/create.rs`, `scripts/check-all.sh`, `scripts/check-lane.py`, `scripts/tests/`.

- [ ] **F128.** The loader replaces the line of a monster with the kit's line after a call; it does not merge it onto the line of the monster off the level. A field the line leaves out is zero, as the kit writes it. `mon_arrive` clears `mstate` (dog.c:448) and the replay sees it, so the hand excuse of `every_mon_arrive_of_the_pet_traces` for `pet-away-long` goes. A test of the loader with a line that leaves a field out.
- [ ] **F129.** `mimic_object` passes whether the name is plural to the line of a new monster, and the Ukrainian line takes the plural verb by that flag, not by the name of the coins (makemon.c:1495, `vtense`). The test of the coins stays, and one more has another plural name.
- [ ] **F123.** The page flow tests are a step of `check-all.sh`: `web/pkg` is built by `scripts/build-web.sh` and `node --test web/play/flows.en.test.mjs web/play/flows.uk.test.mjs` runs; where `node` or `wasm-pack` is absent the step says so, as the lane check does. The lane check runs the page tests also when a crate the page is built from changed, not only when `web/` did. The tests of the two scripts cover both.
- **Report:** each count of a replay test that moved, with the test.

### Task Q4: The checks after the gate 2 review (Sonnet, lane `turn`, after K4's merge)

The findings of the gate 2 and gate 3 reviews (GR6 and GR7 in `docs/findings.md`) that are a test, a table of excuses, the kit or a parity row. The repro and the refuter's evidence of each are in the saved review result; the launch names the file. Q5 starts from this task's commit, so that it reads true counts.

**Files:** the turn replay test `dochug_tests` and `equipment_occupation_tests` of `crates/nethacked-sim/tests/`, `crates/nethacked-sim/src/oracle/turns.rs`, `crates/nethacked-sim/src/oracle/monsters.rs`, `scripts/oracle/oraclestate.h`, `tests/oracle/traces/`, `crates/nethacked-types/src/coord_iter.rs`.

- [ ] **GR6-1.** `the_turns_of_the_traces` fails a trace whose replay stopped (`TurnReport.stopped`), unless the stop is listed with its owner, and counts draws only up to the last played command. `replay_turns` gets the action of each first key of the seven traces (`E`, `w`, `t`, `a`, `q`) that the engine already has; a key whose action is a later milestone's is a listed stop. The test prints its new totals.
- [ ] **GR6-15 and GR7-8, the table.** Every entry of `STOPS` names the later task that owns it or a row of `docs/findings.md`, and `owner()` excuses at a listed command only the kind of difference the entry names: the entries of the gate commit and the four Q1 wrote (lines 339, 342, 343, 348 at 444b14e3) alike; the burying of `leppie_stash` is M6's (special.rs:274). The engine's part of these entries is Q5's.
- [ ] **GR7-6.** The wrapper of `u_collide_m` in `scripts/oracle/oraclestate.h` writes its monster as one on the map (third argument 0): C calls it only for the monster on the hero's square (do.c:1416). The traces that hold `call u_collide_m` are recorded again, and the loader's branch for it (`oracle/monsters.rs:66-74`) goes unless a trace still needs it.
- [ ] **F131.** A check fails when a file of `crates/nethacked-sim/tests/all/` is not named by a `mod` line of its `main.rs`, so a new test file of the engine cannot go unbuilt.
- [ ] **GR6-14.** The two ignored tests of `equipment_occupation_tests` (lines 851 and 1007 at 444b14e3): the flight of dochug (monmove.c:745-759) is checked in C's order or the test goes where `dochug_tests` already has the check; the teleport after a theft is M5b's `mattacku` (uhitm.c:4681) and its ignore says so. No ignore names work that is done.
- [ ] **GR6-17.** The test of `neighbor_iter` compares with the eight squares written out in the order of `Direction::all_compass()`, and with the squares of a corner.
- [ ] **GR6-16.** A `rows:` line makes row 31 of `docs/parity/monsters-combat.md` partial with its open parts: `disturb_buried_zombies` (mon.c:4398), the hider that `wakeup` uncovers under `forcefight` (mon.c:4344-4348), the priest and the shopkeeper of `wakeup`'s tail, the Wizard's Tower in `aggravate` (wizard.c:497-503).
- **Report:** the totals of the turn replay before and after; each trace that now stops, with its owner.

### Task Q5: The engine after the gate 2 review (Opus, lane `turn`, after Q4's commit)

The engine findings of the gate 2 review (GR6 in `docs/findings.md`). The C lines and the repro of each are in the saved review result; the launch names the file. Each repair has a test that fails before it.

**Files:** `crates/nethacked-sim/src/turns.rs`, `crates/nethacked-sim/src/mdeath/`, `crates/nethacked-sim/src/mtravel/`, `crates/nethacked-sim/src/mturn/liquid.rs`, `crates/nethacked-sim/src/pets/`, `crates/nethacked-sim/tests/`.

- [ ] **The turn.** GR6-2: `allot_movement` calls `mcalcmove` for every monster still on `fmon`, the one that died in `mcalcdistress` too (allmain.c:228-234; mon.c:1154-1164 draws `rn2(12)`).
- [ ] **Death.** GR6-3: no corpse of a genocided species: the corpse path reads the genocide registry (mon.c:892-893; read.c:2964 sets `G_NOCORPSE`), also for the death of `grow_up` (makemon.c:2125-2132). GR6-4: `minliquid` sets the sad feeling for a tame monster the hero does not see (mon.c:951-955), and `mondead` and `xkilled` say it (mon.c:3088, 3495). GR6-5: `vamprises` calls `mb_trapped` with its lines off (mon.c:2968-2974). GR6-6: the sounds of `mon_break_armor` and of `vamprises` go through `you_hear()` (pline.c:442; worn.c:1199-1295; mon.c:2957). GR6-8: `vamprises` passes the turn's `mon_moving` to `newcham` (mon.c:2933, 5522-5533). GR6-7: `a_pet_that_kills_grows` kills through the engine's own path and asserts max hp + 1 (makemon.c:2095).
- [ ] **Other levels.** GR6-9: `restore_cham` is called at C's two sites, for each monster of a level the hero returns to and in `mon_arrive` (restore.c:1214-1216, dog.c:459-463). GR6-10: `migrating` keeps C's order, the newest first (mon.c:2586-2589 `relmon`; dog.c:364-400 `losedogs`), and a test with two migrants for one level gives C's order of `mon_arrive`. GR6-11: `rloc_to_core` sets `mstate` to MON_FLOOR as `place_monster` does (steed.c:929-931), so the monster `mnearto` pushed away moves again (mon.c:4046-4051). GR6-12: `exclaimed` of `peacefuls_respond` is whether the growl was the last line (mon.c:4245-4254; sounds.c:415-420). GR6-13: `mon_arrive` for `Wiz_arrive` with no room sends the monster into limbo (dog.c:615-621).
- [ ] **F134.** `w -` at the first command of the trace `pet-abuse` leaves a pack slot worn in C (wield.c:355 `dowield`) and not in the engine's `wield.rs`: find which slot and why, and make the engine do what C does; the entry of `STOPS` goes when the trace passes it.
- [ ] **GR7-8, the engine's part.** `mdamagem` draws `d(damn, damd)` as C does (mhitm.c:1025), not `rnd`; `dogfood` draws `obj_resists` for each object it rates (dog.c:1004).
- [ ] **Pets, the engine's part of GR6-15.** `dog_move` draws `rn2(12)` per square as C does (dogmove.c:1257); `dog_goal` draws its apport `rn2(8)` before `dogfood`'s `obj_resists` (dogmove.c:554, dog.c:1004). Each `STOPS` entry of the turn replay that this repairs goes, or moves to the next difference with its owner. The revive timer of a troll corpse (mkobj.c:1389-1420 `start_corpse_timeout`) is set if the engine has the timer; else its entry names the milestone that owns it.
- **Report handoff:** the replay counts that moved, by test; what stays excused and why.

### Task Q6: The guards after the gate 3 review (Sonnet, lane `tools`, beside K4)

The findings of the gate 3 review on the guards (GR7-7, GR7-9, GR7-10 in `docs/findings.md`). The repro of each is in the saved review result; the launch names the file. K4 moves 143 test files of the engine; the guard must still pass a pure move, so this task is merged after K4 and the new guard is run over K4's range at the merge.

**Files:** `scripts/check-test-weakening.py` and its tests in `scripts/tests/`, `scripts/check-all.sh`, `.github/workflows/lean_action_ci.yml`. Nothing under `crates/`.

- [ ] **GR7-7.** The guard sees an assert removed from a helper that a test calls, `#[cfg_attr(..., ignore)]`, `#[cfg(...)]` on a test that compiles it out, an added `#[should_panic]`, and a test moved and emptied in one commit (its asserts are compared across files). A pure move of files, as K4's, still passes. A test of the guard for each case.
- [ ] **GR7-9.** `check-all.sh` reads HEAD and the clean state before its first step and writes the stamp only if both are the same at the end.
- [ ] **GR7-10.** CI's check of weakened tests takes the push's before-sha as its base on a push (`github.event.before`), and the merge base with `origin/main` on a pull request; a new branch, whose before-sha is all zeros, takes the merge base.
- **Report:** each case with the guard's answer before and after.

### Task Q7: The screen after the gate 3 review (Sonnet, lane `agent`, beside K4)

The findings of the gate 3 review on what the frontends show and say (GR7-1 to GR7-5 in `docs/findings.md`). The repro of each is in the saved review result; the launch names the file.

**Files:** `crates/nethacked-agent/src/screen.rs`, `crates/nethacked-agent/src/look.rs`, `crates/nethacked-agent/src/arms/naming.rs`, `crates/nethacked-i18n/src/monnam/look.rs`, `web/play/draw.js`, the tests of `nethacked-agent` and `nethacked-i18n`. Nothing under `crates/nethacked-sim/tests/`.

- [ ] **GR7-3, first.** The screen takes what it shows for a monster from the engine's `glyph_at` (uhitm/checks.rs). That has C's `sensed` test with `sensemon` (display.c:521-523, 588): a mimic the hero senses is drawn as the monster, and the screen and `;` agree.
- [ ] **GR7-1.** A mimic shown as the strange object (`mappearance` 0) is drawn as the strange object `]` (display.c:564-575; defsym.h:466 `S_strange_obj`), not as its species.
- [ ] **GR7-2.** The cell of a mimic shown as its disguise has the kind of what it shows, terrain or object, and the page colours it so (`web/play/draw.js`). On it `;` gives the terrain's explanation ("closed door") or the object's name ("dagger"), as for the real door or object, the way C's `lookat` (pager.c:657) names a glyph.
- [ ] **GR7-4.** `#name` of a monster refuses with "You would never recognize it anyway." before it asks for a square when the hero hallucinates (do_name.c:207-210).
- [ ] **GR7-5.** The Ukrainian parts of the look line for being held and for a monster that cannot move agree with the gender of the name (look.rs:197, 207), from the noun data the line already has or a neutral wording.
- **Report:** each repro before and after; the page checked headless (`scripts/check-page.sh`).

### Task Q8: The engine after the review of the whole branch (Opus, lane `turn`, after R)

The engine findings of task R (GR8-1, GR8-2 in `docs/findings.md`). The C lines and the repro of each are in the saved review result; the launch names the file. Each repair has a test that fails before it. New tests go into existing files of `crates/nethacked-sim/tests/all/`: Q10 changes `main.rs` beside this task.

**Files:** `crates/nethacked-sim/src/worn.rs`, `crates/nethacked-sim/src/oracle/`, `crates/nethacked-sim/src/pets/`, `crates/nethacked-sim/src/mgear/`, `crates/nethacked-sim/src/fmon.rs`, `crates/nethacked-sim/tests/all/` (not `main.rs`).

- [ ] **GR8-1.** No object keeps a worn mask the hero's slots do not give it. C clears it when a slot is emptied, in `setworn` (worn.c:92 `oobj->owornmask &= ~wp->w_mask`) and `setnotworn` (worn.c:171). Either the engine keeps `obj.owornmask` as C does, or nothing reads it and the loader stops writing it; the readers today are `droppables` (pets/pack.rs:121), mgear/worn.rs and fmon.rs. After `w -` and a drop in the trace `pet-abuse`, the floor line of the spear has no mask.
- [ ] **GR8-2.** `peacefuls_respond` reads whether the last line is still a growl (mon.c:4244 `exclaimed = (iflags.last_msg == PLNMSG_GROWL)`), and a growl that prints nothing leaves that state as it was (sounds.c:406 `helpless`). A paralysed kin after the struck animal's growl (mon.c:4308) gets "And then starts to flee." as in C.
- **Report:** each repair with its test; what the turn replay counts did.

### Task Q9: Mimics after the review of the whole branch (Opus, lane `agent`, after R, beside Q8)

The findings of task R on what a mimic gives away (GR8-4, GR8-7, GR8-8, GR8-9) and on `meverseen` (GR8-14), in `docs/findings.md`. The repro of each is in the saved review result; the launch names the file. Each repair has a test that fails before it; engine tests go into existing files of `crates/nethacked-sim/tests/all/`.

**Files:** `crates/nethacked-sim/src/pager.rs`, `crates/nethacked-sim/src/pager/`, `crates/nethacked-sim/src/memory.rs`, `crates/nethacked-sim/src/display/` or wherever the engine draws a monster, `crates/nethacked-agent/src/look.rs`, `crates/nethacked-sim/tests/all/` (not `main.rs`), the tests of `nethacked-agent`.

- [ ] **GR8-4.** A mimic's disguise is shown and named only when the mimic is seen as C sees it (display.c:532 `PHYSICALLY_SEEN`); an invisible door mimic is the floor on the screen and to `;`.
- [ ] **GR8-7.** A mimic in sight writes its disguise into the map memory, as C does (display.c:527-528; the furniture at display.c:555 `levl[x][y].glyph`, an object through `map_object` at display.c:574): out of sight the door or dagger stays on the map.
- [ ] **GR8-8.** A mimic posing as an altar is named with the alignment of its `MCORPSENM`, as a real altar is (pager.c:745 `altarmask_at`; pray.c:2499).
- [ ] **GR8-9.** The made-up object of `look_at_mimic_object` is observed next to a hero who is not blind (pager.c:369 `observe_object`), and while she hallucinates the disguise is a random object, as C draws it.
- [ ] **GR8-14.** The engine sets `meverseen` wherever it draws a monster, as `display_monster` does (display.c:620 `meverseen`; muse.c:261 reads it). Then the fallback arm of `owner()` in `dochug_tests.rs` that excuses `meverseen` goes; a trace that still stops gets a `STOPS` entry with its owner.
- **Report:** each repair with its test; the turn replay counts if they moved.

### Task Q10: The guards after the review of the whole branch (Sonnet, lane `tools`, after R)

The findings of task R on the guards (GR8-3, GR8-5, GR8-6 in `docs/findings.md`). The repro of each is in the saved review result; the launch names the file. Each case gets a test of the guard in `scripts/tests/`.

**Files:** `scripts/check-test-weakening.py` and its tests in `scripts/tests/`, `crates/nethacked-sim/tests/all/main.rs` (the F131 check only).

- [ ] **GR8-3.** A test that loses its `#[test]`, or gets `#[allow(dead_code)]` or `#[cfg_attr(any(), test)]` in its place, is reported as gone, as before Q6; a helper of the same name does not excuse it.
- [ ] **GR8-5.** The F131 check fails when a `mod` line of `main.rs`, or the top of a module file, carries a `cfg` that is false, and when the line sits in a comment.
- [ ] **GR8-6.** A removed assert is excused only by the same assert in a test, or in a helper that a test calls; an assert parked in dead code is reported.
- **Report:** each case with the guard's answer before and after; the guard over the range of Q4 and Q5 still passes.

### Task Q11: Parity rows and both frontends before the release (Sonnet, lane `browser`, after R)

The findings of task R on the parity rows and the agent's view (GR8-10, GR8-11, GR8-12, GR8-17, GR8-18 in `docs/findings.md`), and the headless run that the design's "Done when" asks for. The repro of each finding is in the saved review result; the launch names the file.

**Files:** `docs/parity/monsters-combat.md`, `docs/parity/flow-ui.md`, `docs/parity/hero.md`, `docs/parity/objects-dungeon.md` (only through the report's `rows:` lines), `crates/nethacked-agent/src/session.rs`, `crates/nethacked-agent/src/screen.rs`, `crates/nethacked-tui/`, `scripts/web-smoke/`, the tests of `nethacked-agent` and `nethacked-tui`.

- [ ] **GR8-11, GR8-12 and the exit rows.** For each of the 36 rows of the design's Exit table: every item a row lists as open is still missing in the code, and names its milestone (M5b, M5c, M6, M7, M8); an item a done task delivered leaves the list, with its test as evidence. Rows 29, 30 and 32 are checked against the code and C and written anew. A row whose list is empty becomes ✅ with its evidence. The rows go in the report's `rows:` lines; nothing is lowered.
- [ ] **GR8-17.** An observation lists no monster the hero does not know is there: a disguised mimic she has not found is not in `visible_actors`, as C tells nothing of it (display.c:532 `PHYSICALLY_SEEN`).
- [ ] **GR8-18.** The pet is marked on the screen only when the hero does not hallucinate (display.c:599 `mtame && !Hallucination`).
- [ ] **The headless run.** Both frontends are played headless with a pet, a closed door and a sleeping monster: the page through `scripts/web-smoke.sh` (its steps gain the door and the sleeper), the terminal through its own test harness. Headless only, never a visible window. The run is a step of the release.
- **Report:** the rows with their old and new status; each repair with its test; the headless steps and their output.

### Task Cw: Gate chore (Haiku, main checkout, at each gate)

As in the M4 plan: `apply_rows.py` with the wave's `rows:` lines, the four generators, the commit `docs: parity rows after gate <n>`.

### Close

**R** (orchestrator): a short find-then-refute pass over `main...feat/m5`, `check-all.sh`, the checks it does not cover (docs, `cargo check -p nethacked-py`, page tests, Linux clippy), the pull request with the exit rows, the moved goldens with their causes and the review results; merge when CI is green.

**Release v0.8.0** as v0.7.0 was: versions, roadmap, status, release pull request, tag, notes, Cloudflare with the headless smoke test, hub note, worktrees and local tags cleaned.
