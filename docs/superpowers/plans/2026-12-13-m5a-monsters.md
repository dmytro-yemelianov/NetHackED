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

F1 runs at gate 1 and F2 at gate 2 (Sonnet, main checkout). Cw runs at every gate.

**Lanes of wave 1 share no function.** X1 makes that so: it splits sight and the first level's monsters out of `world.rs`, and gives every card its own modules. Two files have two owners, each for the functions its list names: `world.rs` and `monsters.rs`.

## Lane ownership

- `sim` (X0, X1, X2, Z1): the files those cards list.
- `oracle`: `scripts/oracle/`, `tests/oracle/`, `crates/nethacked-sim/src/oracle.rs` and the new `crates/nethacked-sim/src/oracle/`.
- `sight`: the new `crates/nethacked-dungeon/src/vision.rs`, `crates/nethacked-dungeon/src/fov.rs`, the new `crates/nethacked-sim/src/sight.rs` and `src/sight/`, the new `crates/nethacked-sim/src/monnam.rs`, the new `crates/nethacked-i18n/src/monnam/`. For N1, also every place that names a monster by hand: the `monnam` helper of `crates/nethacked-i18n/src/lib.rs`, `crates/nethacked-i18n/src/{weapons,equipment,hero,discoveries}/`, and in `crates/nethacked-sim/src/`: `throw/`, `ad_effects.rs`, `ad_effects/`, `mhitu_effects.rs`, `combat/kill_line.rs`, `uhitm/`, `actions/{movement,wish}.rs`, `actions/wand/effects.rs`, `wear/delay.rs`, `identify/by_theft.rs`, `peace.rs` (its `monnam_article` only), `{combat,uhitm}.rs` (only the lines that name a monster), `world.rs` (only the thefts), `monsters.rs` (not `summon_skeletons`, which is lane `create`'s), `actions/hero_step.rs` (`displace_pet` only); and `crates/nethacked-agent/src/messages.rs` (the templates of `attack_hit`, `attack_miss`, `you_kill`).
- `walk`: the new `crates/nethacked-sim/src/monmove.rs` and `src/monmove/`, the new `crates/nethacked-i18n/src/monster_lines/walk.rs`.
- `create`: the new `crates/nethacked-sim/src/makemon.rs` and `src/makemon/`; `crates/nethacked-sim/src/{placement,monster_generation}.rs`, `crates/nethacked-sim/src/actions/wand/creation.rs`, the two spawn functions, the room filling and every spawn call of `unpack_or_generate_level` in `crates/nethacked-sim/src/actions/stairs.rs`, `spawn_random_at` in `crates/nethacked-sim/src/actions/wand_legacy.rs`, `crates/nethacked-data/src/generation.rs`, `crates/nethacked-sim/src/mkobj/species.rs` (`rndmonnum_adj` and `is_gone` only), the new `crates/nethacked-i18n/src/monster_lines/create.rs`. Also, in `crates/nethacked-sim/src/`, the creation branch of `actions/wand.rs`, a `Disclosure` for it in `actions/wand/ports.rs` and its handling in the zap route of `actions/wand_legacy.rs` (as `Disclosure::Wishing`); the cursed genocide scroll in `actions/items.rs`; the whole of `summon_skeletons` in `monsters.rs`; `spawn_bones_ghost` in `bones.rs`; `corpse_revival.rs`, `revival_law.rs`, and `create_revival_record_from_def` in `crates/nethacked-data/src/ruleset.rs`; the call in `world.rs` that fills the first level. `creation::birth_context` stays: lane `sight` uses it.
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
| `newcham(mon, to: Option<Mndx>, flags, events) -> bool`, `grow_up(mon, victim, events)`, `pm_to_cham(species) -> Option<Mndx>` | D2 | `false`, nothing, `None` |
| `rloc(mon, flags, events) -> bool`, `mnexto(mon, flags, events)` | V1 | today's `teleport_theft_attacker` |
| `tele_restrict(mon, events) -> bool` | V1 | today's, moved from `throw/unicorn.rs` |
| `wakeup(mon, via_attack, events)`, `hideunder(mon, events) -> bool`, `maybe_unhide_at(c, events)` | V2 | today's anger; `false`; nothing |
| `mattacku(mon, events) -> bool` (true: the attacker is gone, mhitu.c:483), `mattackm(attacker, defender, events) -> MAttk` | M5b | today's attack code; `MAttk` has C's bits `M_ATTK_HIT`, `M_ATTK_DEF_DIED`, `M_ATTK_AGR_DIED`, `M_ATTK_AGR_DONE` (monattk.h:108) |
| `find_defensive(mon, tryescape) -> bool`, `find_misc(mon) -> bool` | M5b | `false` |
| `mintrap(mon, events) -> MTrap` | M6 | not caught |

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
- [ ] If more than 60 test files need a change, stop and report.

**Gate 1:** merge, regenerate, F1, goldens, `check-all.sh`, rows, push, CI, tag, review. Then the cards of wave 2 are written in full against the merged code.

---

## Later waves

Only the function lists are fixed here. The full cards are written at the gate before them.

### Task T1: After the step (Opus, lane `turn`)

**Ports** `postmov`, `mb_trapped`, `m_break_boulder`, `maybe_spin_web`, `holds_up_web`, `count_webbing_walls`, `soko_allow_web`, `m_postmove_effect`, `m_everyturn_effect`, `vamp_shift`, `mdig_tunnel`, `draft_message`.

Doors opened, unlocked, broken and flowed under, with their lines and noises; digging; webs; what a step leaves behind.

From the review of gate 0: `postmov` takes both bits of `seenflgs`, seen and sensed (monmove.c:1757); only a seen monster gives the line of `vamp_shift` (GR4-12). The meat functions return C's 0, 1 or 2, and only 2 ends the move.

### Task T2: The turn (Opus, lane `turn`, after T1)

**Ports** `dochug`, `dochugw`, `m_arrival`, `disturb`, `distfleeck`, `monflee`, `release_hero`, `bee_eat_jelly`, `gelcube_digests`, `mind_blast`, `leppie_stash`, `mon_yells`, `watch_on_duty`, `mon_regen`, `find_pmmonst`, `msg_mon_movement`, `mcalcdistress`, `m_calcdistress`, `movemon`, `movemon_singlemon`, `mcalcmove`, `minliquid`, `minliquid_core`, `m_respond`, `m_respond_shrieker`, `m_respond_medusa`, `unstuck`, `set_ustuck`, `split_mon`, `domove_swap_with_pet`.

Also, of `do_attack`, the block for a safe monster (uhitm.c:462-509): one step in seven stops before the pet, and the pet flees. The lane owns `crates/nethacked-sim/src/actions/{movement,hero_step}.rs` in wave 2; `displace_pet` and `bump_peaceful` become one function. Tests: `one_step_in_seven_stops_before_the_pet`, `a_sleeping_pet_does_not_move`, `a_big_pet_does_not_fit_through`.

Deletes the old turn of `crates/nethacked-sim/src/monster_turn.rs` in the commit that switches to the new one. Measures 100 monsters over 100 turns before and after.

### Task D1: Death (Opus, lane `death`)

**Ports** `mondead`, `m_detach`, `mondied`, `mongone`, `monkilled`, `xkilled`, `killed`, `corpse_chance`, `mon_leaving_level`, `relmon`, `dmonsfree`, `lifesaved_monster`, `mlifesaver`, `set_mon_min_mhpmax`, `undead_to_corpse`, `healmon`, `dead_species`, `relobj`, `mdrop_obj`, `mdrop_special_objs`, `thiefdead`.

From the review of gate 0: the traits saved with a corpse lose `MON_DETACH` (mkobj.c:2192), with a test of a monster that died, was saved and came back (GR4-11).

### Task D2: Growth and shape (Opus, lane `death`, after D1)

**Ports** `grow_up`, `little_to_big`, `big_to_little`, `set_mon_data`, `newcham`, `select_newcham_form`, `decide_to_shapeshift`, `pickvampshape`, `pick_animal`, `mgender_from_permonst`, `accept_newcham_form`, `isspecmon`, `validspecmon`, `validvamp`, `valid_vampshiftform`, `pm_to_cham`, `rescham`, `restartcham`, `m_restartcham`, `restore_cham`, `normal_shape`, `mon_animal_list`, `vamprises`, `mon_break_armor`.

From the review of gate 0: `grow_up` returns the species, or none when the monster died of it (makemon.c:2051, GR4-10).

### Task P1: Pets: made, tamed, abused (Opus, lane `pets`)

**Ports** `newedog`, `free_edog`, `initedog`, `makedog`, `pet_type`, `tamedog`, `wary_dog`, `abuse_dog`, `dogfood`, `growl_sound`, `growl`, `yelp`, `whimper`, `beg`, `maybe_gasp`, `same_race`.

Also, of `domonnoise` (sounds.c), its head, its tail and the sounds of animals; speech is M5c. A familiar (the figurine and the spell) is M7.

### Task P2: Pets: their turn (Opus, lane `pets`, after P1)

**Ports** `dog_move`, `dog_goal`, `dog_invent`, `dog_eat`, `dog_hunger`, `dog_starve`, `droppables`, `dog_nutrition`, `can_reach_location`, `wantdoor`, `finish_meating`, `max_passive_dmg`, `mon_reflects`.

### Task V1: Other levels and other places (Opus, lane `travel`)

**Ports** `keepdogs`, `losedogs`, `mon_arrive`, `mon_leave`, `keep_mon_accessible`, `migrate_to_level`, `discard_migrations`, `mon_catchup_elapsed_time`, `set_mon_lastmove`, `update_mlstmv`, `m_into_limbo`, `migrate_mon`, `mnexto`, `maybe_mnexto`, `mnearto`, `ok_to_obliterate`, `deal_with_overcrowding`, `rloc`, `rloc_to`, `rloc_to_core`, `rloc_to_flag`, `rloc_pos_ok`, `tele_restrict`, `control_mon_tele`, `levl_follower`.

From the review of gate 0: a steed that comes along stands first in `fmon()`, before the monsters of the level (dog.c:431, GR4-7), with a test down and up again. `MigratingMon` names its fields after C: `mux`, `muy` the level it goes to, `mtrack[2]` the one it left, `mtrack[1]` the square, `mtrack[0]` the code and flags (dog.c:917, GR4-15).

### Task V2: Waking and hiding (Opus, lane `travel`, after V1)

**Ports** `wakeup`, `wake_nearby`, `wake_nearto_core`, `wake_nearto`, `wake_msg`, `seemimic`, `hide_monst`, `restrap`, `hideunder`, `maybe_unhide_at`, `see_monster_closeup`, `see_nearby_monsters`, `setmangry`, `peacefuls_respond`, `notice_mon`, `notice_all_mons`, `aggravate`, `big_little_match`.

### Task F2: Gate 2 fixtures and cross-lane tests (Sonnet, main checkout)

Every `walk-*`, `sleep-*`, `flee-*`, `items-*`, `shape-*`, `death-*` and `pet-*` trace replays by turns. The stubs left are those of M5b and M6.

### Task P3: Whom a pet attacks, and monsters against monsters (Opus, lane `turn`)

**Ports** `score_targ`, `best_target`, `find_targ`, `find_friends`, `pet_ranged_attk`, `fightm`, `mdisplacem`.

### Task V3: What the hero finds (Opus, lane `turn`, after P3)

**Ports** `attack_checks`, `stumble_onto_mimic`, `that_is_a_mimic`, `map_invisible`, `unmap_invisible`, `mfind0`, `warnreveal`.

Walking into a mimic or an unseen monster, the mark it leaves on the map, and finding a hidden one by searching. Its places in the engine: `do_attack` in `crates/nethacked-sim/src/actions/doors.rs`, `search_spot` in `crates/nethacked-sim/src/actions/mod.rs`, `crates/nethacked-sim/src/{moveloop,pager}.rs`, `crates/nethacked-sim/src/identify/by_detect.rs`. Tests: `walking_into_a_mimic_names_it_and_costs_the_turn`, `an_unseen_monster_leaves_its_mark`, `searching_finds_a_hidden_monster`.

### Tasks A1, A2, T3, B1, Z1

- **A1** (Opus): the prompt, refusals and lines of naming a monster (`C` `m`), what `look` and `;` say of a monster.
- **A2** (Sonnet, lane `agent`): `#name` and `C` in every interface, the pet as an argument of a new game, `stage` for a sleeping, tame, hidden, disguised, armed or fleeing monster; the status line that gives way in Ukrainian (finding F90).
- **T3** (Sonnet, `crates/nethacked-tui`) and **B1** (Sonnet, `web/play`, `crates/nethacked-wasm`): tame, remembered and disguised monsters on the map, the pet's choice, the headless smoke test.
- **Z1** (Sonnet, lane `sim`): every `(M5)` mark answered (done, M5b, M5c, M6, M7; the hatching of eggs is M7; in `hero_turn` the sounds of a level M5c and M6, lycanthropy M5b, polymorph M7); leashes re-labelled M7; hand-written species tests (`has_flag`, glyph comparisons) replaced by X0's predicates; `fov.rs` and the old spawn helpers gone if nothing calls them.

### Task Cw: Gate chore (Haiku, main checkout, at each gate)

As in the M4 plan: `apply_rows.py` with the wave's `rows:` lines, the four generators, the commit `docs: parity rows after gate <n>`.

### Close

**R** (orchestrator): a short find-then-refute pass over `main...feat/m5`, `check-all.sh`, the checks it does not cover (docs, `cargo check -p nethacked-py`, page tests, Linux clippy), the pull request with the exit rows, the moved goldens with their causes and the review results; merge when CI is green.

**Release v0.8.0** as v0.7.0 was: versions, roadmap, status, release pull request, tag, notes, Cloudflare with the headless smoke test, hub note, worktrees and local tags cleaned.
