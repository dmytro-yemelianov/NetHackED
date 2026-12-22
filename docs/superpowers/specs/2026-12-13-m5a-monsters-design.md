# M5a: monsters that move, appear and grow, and the pet

Status: design, 2026-12-13, on `feat/m5` at `eeeafcce`. Plan: `docs/superpowers/plans/2026-12-13-m5a-monsters.md` (new).
Roadmap: [M5 — Living monsters](../../roadmap.md#m5--living-monsters--xl), part M5a, release v0.8.0.

## Intent

Today every monster knows where the hero is, walks straight there, and carries
nothing. Doors stop all of them. They never sleep, heal, pick anything up or
grow, and the hero starts alone.

After M5a a monster acts on what it sees and remembers. It may sleep until the
hero wakes it. It opens, unlocks or breaks a door, or flows under it. Jackals
come in packs, orcs come armed, and what they carry falls when they die. The
hero starts with a pet that follows on the stairs, eats, fetches, fights, grows
up, and turns wild when it starves.

The owner's standing goal is a game indistinguishable from NetHack 5.0, with
each mechanic checked against C. The way of working is that of M3 and M4.

**What M5a leaves as it is.** The attacks themselves, monsters' use of items and
the Wizard are M5b (v0.9.0). Shops, vaults and temples are M5c (v0.10.0). M5a
calls the engine's present attack code at the places where C calls `mattacku`
and `mattackm`, and M5b replaces what is behind those two calls.

## What was measured (2026-12-13, `feat/m5` at `eeeafcce`)

**Size.** The roadmap gave M5a 7,834 C lines, M5b 5,242 and M5c 4,794. Those
counts came from the call clusters, which hold only functions that draw, print
or ask, and which drop a function as soon as Rust code cites it. Counted over
whole functions in the C source:

| Part | Roadmap said | Counted |
|---|---:|---:|
| M5a, 20 cards (the functions are in the plan) | 7,834 | 16,239 |
| M5b: `mhitu.c`, `mhitm.c`, `mcastu.c`, `mthrowu.c`, `muse.c`, `wizard.c`, `minion.c`, `steal.c`, `were.c` (11,260) and the 48 damage functions of `uhitm.c` (3,654) | 5,242 | 14,914 |
| M5c: `shk.c`, `shknam.c`, `vault.c`, `priest.c` | 4,794 | 7,874 |

M4 is 11,580 lines by the same count and M3 was 11,164. The M5b and M5c figures
are whole files, so they include a few functions that M5a ports (`relobj`,
`mpickobj`, `mdisplacem`, `fightm`, `aggravate`, the line-up tests of `mthrowu.c`, and from `muse.c` the
three random items of creation and `searches_for_item`). M5a is two fifths larger than M4.
It stays one release: its parts need each other, and a game with C's movement
but the old creation would be released for nobody.

**Engine:**
- **The monster record.** `ActorRecord` (`crates/nethacked-arena/src/lib.rs:145`) has species, hit points, level, speed, movement, alignment, `tameness`, `is_fleeing`, `is_cancelled` and `mspec_used`. Of C's `struct monst` (monst.h:96) it lacks `m_id`, `cham`, `mux` and `muy` (where the monster thinks the hero is), `mtrack`, the disguise of a mimic, the timers and flags for sleep, fear, blindness, stun, confusion and paralysis, invisibility, hiding, `mstrategy`, `mtrapseen`, `mlstmv`, the worn mask, the given name and everything of `struct edog`.
- **Movement.** `step_monsters` (then in crates/nethacked-sim/src/monster_turn.rs, which M5b's H1 removed) built one distance field to the hero for the whole level. Every hostile descends it, whether or not it could see the hero. A monster with a third of its hit points or less climbs it.
- **The order of monsters.** C walks the list `fmon`, newest first, because `makemon` puts each new monster at its head. The engine walks its storage in slot order, and a slot is reused after a death. So two monsters act in another order than in C, and every draw after that differs.
- **Creation.** `make_monster_at` (`crates/nethacked-sim/src/placement.rs`) makes a record with hit points and an attitude. It draws no id and gives no weapon, armor, disguise, sleep or company. The first level puts one goblin into each inner room (`crates/nethacked-sim/src/world.rs`).
- **The pet.** `spawn_starting_pet` (`crates/nethacked-data/src/roles.rs:293`) exists and nothing calls it.
- **Sight.** The engine's field of view (`fov.rs` of the dungeon crate, replaced by S1 with `vision.rs`) casts its own rays with a radius of 8. C's `vision_recalc` has no radius, and `couldsee` decides in `m_move`, `disturb`, `set_apparxy` and `m_canseeu` whether a monster draws at all. With another field of view no recorded trace of a moving monster can be replayed.
- **What is already C's:** `mcalcmove`'s rounding and the split of movement (`crates/nethacked-sim/src/turns.rs`), `maybe_generate_rnd_mon`, `rndmonst_adj` by difficulty, `goodpos`, `enexto_core`, `collect_coords`, `peace_minded`, `set_malign`, `setmangry`, `make_corpse`, object creation (`mksobj`) and names.
- **Parked.** crates/nethacked-sim/src/owner_persistence/ (removed by M5c D0) holds its own copy of a monster turn. The feature is off and does not build with `--all-features` (finding T16). M5a leaves it alone, as M3 and M4 did.

**Data.** `data/nethack-5.0/monsters.toml` has C's `mr`, `resists`, `conveys`, the three flag words, generation flags, sound and color of all 383 species. `MonsterDef` (`crates/nethacked-data/src/ruleset.rs:33`) carries flags as strings and has no `mr`, `resists`, `conveys` or color. C asks a species questions through about 110 macros of `include/mondata.h` (`nohands`, `is_flyer`, `can_teleport`, ...); the engine writes each test by hand.

**Parity.** Of the 121 rows of [monsters-combat.md](../../parity/monsters-combat.md), 36 belong to M5a: 3 ✅, 11 🟡, 22 ❌. 162 lines of engine code outside the tests name M5 as the owner of something left out.

**C facts the plan rests on** (each read in the source):
- `moveloop_core` (allmain.c:177) lets monsters move until the hero can act. When neither side has movement left, it runs `mcalcdistress` (mon.c:1174), gives every monster its movement, may make a new monster, gives the hero movement, and only then counts the turn.
- `movemon` (mon.c:1326) goes over a snapshot of the list, so a monster born during the pass waits for the next one.
- `movemon_singlemon` (mon.c:1214) spends the movement, then tries in order: water and lava, putting armor on, hiding, conflict, and last `dochugw`.
- `dochug` (monmove.c:690) draws for courage, teleport, confusion and stun before it decides anything. `set_apparxy` (monmove.c:2198) draws only for a monster that cannot see the hero or sees an image, and calls `couldsee` in its loop.
- `m_move` (monmove.c:1715) walks over the squares `mfndpos` (mon.c:2140) returns, and the order of those squares decides which draws follow. It sends a pet to `dog_move` (dogmove.c:977).
- `makemon` (makemon.c:1147) draws in a fixed order: the place, the species, the id from `next_ident` (mkobj.c:509), hit points, sex, attitude, disguise or sleep, shape, company, weapons, inventory, saddle. The id counter is the objects' one.
- `makedog` (dog.c:219) runs after the first level and before the kit, so a pet moves every later draw of a new game.
- `fill_ordinary_room` (mklev.c:939) makes a monster in one room of three, with no company (`MM_NOGRP`).
- `mon_arrive` (dog.c:420) puts a follower next to the hero, and `mon_catchup_elapsed_time` (dog.c:627) lets a monster heal, forget and starve for the time the hero was away.

**The oracle kit.** It records with `pettype:none` (`scripts/oracle/record.py:31`), so the step `makedog` of every startup trace holds no draw. No trace dumps the map or a monster. `mongen = false` stops `makemon` for a named species too; the level flag `nomongen` does not (`scripts/oracle/README.md`).

## Decisions already made (by the owner)

- M5 ships in three releases, each with its own specification, plan, branch review and pull request (2026-12-13).
- A lane's agent checks only the crates it changed and those that depend on them (a new `scripts/check-lane.sh`, being built on lane `tools`). The full check runs once after each merge.
- No agent kills a process by name (a hook refuses it). The C tree is read-only.
- No browser with a window: checks of the pages run headless.
- Opus ports C. Sonnet does tools, wiring, frontends and mechanical work. Haiku does chores. Reviews run on Opus until 2026-12-18 and on Fable from then on.
- A review runs after every gate, on that gate's diff. Command cards are split into C logic and wiring. Briefs come from `scripts/plan/brief.py`.
- Saves need no backward compatibility during development.
- Naming a monster (`do_mgivenname`) is M5 (2026-12-12). Nine roles; the other four are M7.
- The orchestrator merges its own pull requests once CI is green.

## Calls made in this design

The owner may overrule any of them.

1. **C's sight goes into M5a** (1,194 lines of `vision.c` and `light.c`). No milestone had it. Without it no monster trace replays, and the hero keeps seeing eight squares in a lit hall.
2. **Leashes and whistles go to M7** (312 lines of `apply.c`), with the other tools. The clusters already put `use_leash` there. The comments that say "leashes, M5" are re-labelled.
3. **Traps do not act on monsters until M6.** `mintrap` (trap.c:3733) leads into every trap effect, and the traps are M6. M5a ports what a monster knows of traps and how it avoids them, with the draws.
4. **Long worms' tails are M5b** (`worm.c`), next to `cutworm`. In M5a a long worm moves as its head.
5. **A new game has a pet, as in C.** The choice is C's own draw. `CharacterConfig` gains a field with C's `pettype` values (dog, cat, none, or C's choice). The terminal and the page take it as an argument; the question on screen waits for the options menu of M8. C asks no question either.
6. **Rooms that are zoos, courts, barracks and hives are M6**, with the level generator.

## Goals, non-goals, anti-goals

**Goals:**
1. **C's monster record**, with one state for each field M5a's functions read.
2. **C's sight:** what the hero could see, what is lit, and whether a monster sees a square.
3. **C's movement:** the turn of a monster from `movemon` down to the step, with doors, digging, webs, tracks, fear and scaring squares.
4. **Sleep, waiting, waking and hiding**, with the noises that wake.
5. **C's creation:** species, company, hit points, weapons, armor and belongings, disguises and sleep, on the level and over time.
6. **Belongings in use:** picking up, wearing, wielding, eating; what a monster carries falls when it dies.
7. **Death, growth and shape:** corpses, life saving, growing up, shapeshifters and vampires.
8. **The pet:** the starting one, taming by food, hunger, goals, fetching, fighting, abuse, following to other levels.
9. **Names:** `x_monnam` and its family in both languages, `C` `m` to name a monster, and the lines for monsters the hero cannot see (finding F78).
10. **Both frontends** show what is new: a disguised, hidden or remembered monster, a tame one, and the lines.

**Non-goals** (milestone in brackets):
- Damage types, ranged attacks, spells, engulfing, theft, use of items, demons' talk, `tactics`, `cuss`, were creatures. (M5b)
- Shopkeepers, guards and priests as C moves them. They stay where they are, as today. (M5c)
- Trap effects on monsters, water and lava levels, special rooms, the placement of `mklev.c`. (M6)
- Steeds, polymorph of the hero, leashes, whistles, taming magic. (M7)
- Hallucinatory names. (M8)

**Anti-goals.** M5a fails, even with green tests, if:
- a monster still finds the hero without seeing, tracking or remembering;
- two implementations of movement or creation live side by side after gate 2;
- a species test reads a name or a hand-written list instead of C's flags;
- a replay passes because the harness skips what differs.

## Approaches considered

**How the new movement replaces the old.**
- **A. Grow `monster_turn.rs`** branch by branch, with the distance field still under it. Always playable, but each step mixes two rules and no trace can be replayed until the end.
- **B. Port C's functions beside the old code and switch at one gate.** Wave 1 ports the parts that stand alone; the old turn keeps running. Wave 2 ports `dochug`, and the old turn is deleted in the same commit.

**Pick B.** Each function is tested by itself in wave 1, and the switch has one cause in the goldens.

**How a monster trace is replayed.**
- **A. Build each level by hand in the Rust test**, as the door traces do. Every new scenario then needs its map twice.
- **B. The trace carries its level.** The kit writes the map, the floor objects and every monster when recording starts, and one line per monster each turn. The test harness stages the world from the trace and compares every turn.

**Pick B.** One loader serves M5a, M5b and M5c, and a difference shows on the turn where it starts.

**Species questions.**
- **A. Write each test as a Rust function by hand** when a card needs it.
- **B. Generate them from `mondata.h`.**

**Pick B.** The macros are simple expressions over flags, size, class and a few species. The generator refuses a macro it cannot read, and those few are written by hand with a test over all 383 species against a table recorded from C.

## Design

### Part 1. Extraction, state and seams (lane `sim`, Sonnet)

- **X0** extracts. `MonsterDef` gains `mr`, `resists`, `conveys` and color. The flags become bit words. The predicates of `mondata.h` are generated. The static tables M5a reads come from C: `rwep`, `pwep` and `arwep` (weapon.c:498-514), `hwep` (weapon.c:691), `syms` and `furnsyms` (makemon.c:2385, makemon.c:2491) and `ghostnames` (do_name.c:759).
- **X1** adds state and seams. Its defaults change no golden:
  - one grouped field `mon` on `ActorRecord` with C's fields listed above, and `edog` inside it as an option;
  - a birth number on each actor, and one function `fmon()` that returns the level's monsters newest first;
  - births per species (C `mvitals`), the tracks of the hero, and the list of monsters on their way to another level;
  - the trap bit of a door is already there (`Tile::Door`);
  - `mattacku(mon)` and `mattackm(attacker, defender)`, two functions around today's attack code, with C's result flags;
  - `find_defensive` and `find_misc` as stubs that find nothing (M5b), and a `mintrap` stub that does nothing (M6);
  - empty modules for every card, so that lanes edit separate files.
- **X2** sends the present walks over monsters through `fmon()`. It moves the goldens for that one cause, at gate 0, before anything else changes.

### Part 2. Sight and names (lane `sight`)

- **S1** ports `vision_recalc` (vision.c:512), `view_from`, `clear_path` and the light sources. The hero's `cansee` and `couldsee` come from it, `m_cansee` is `clear_path`, and `canseemon` takes invisible and hidden monsters and infravision into account. As in C it does not look at a disguise: a disguised mimic in sight is seen. `compute_perception` keeps its signature and reads the new result.
- **N1** ports `x_monnam` (do_name.c:827) and its family, `christen_monst`, `do_mgivenname` and the pronouns. The sim builds one view of a monster, and `nethacked-i18n` renders it, as M4 did for objects. The old `monnam` helpers and the places that build a monster's name by hand become calls of it.

### Part 3. Movement (lane `walk`, then `turn`)

- **W1** what a monster may enter: `mfndpos`, `mon_allowflags`, `onscary`, tracks, known traps, what it can carry.
- **W2** the step: `m_move`, `m_search_items`, `set_apparxy`, keeping a distance.
- **T1** after the step: `postmov` (monmove.c:1455) with doors, boulders, webs and tunnels.
- **T2** the turn: `movemon`, `dochug`, `disturb`, `distfleeck`, `monflee`, healing, water and lava. It deletes `monster_turn.rs`'s old turn.

### Part 4. Creation (lane `create`)

- **C1** `makemon`, company, hit points, births, the random place. The first level and the other callers go through it. The goblin of each inner room becomes C's one chance in three for every ordinary room, the arrival room and the last one included.
- **C2** the choice: `rndmonst_adj` with births and order, `mkclass`, disguises, clones.
- **C3** weapons and belongings: `m_initweap` (makemon.c:161), `m_initinv` (makemon.c:589).

A monster's belongings are arena items at `ItemLocation::CarriedBy(actor)`, as the hero's are. `stored_levels` already moves them with their owner.

### Part 5. Belongings in use (lane `gear`)

- **G1** armor: `m_dowear` (worn.c:757), what worn armor gives, `find_mac`, speed and invisibility, taking an object into the pack, a saddle.
- **G2** weapons: `select_hwep`, `select_rwep`, `mon_wield_item` (weapon.c:801).
- **G3** what lies on the floor: `mpickstuff` (mon.c:1847), gold, and eating metal, objects and corpses.

### Part 6. Death, growth, shape (lane `death`)

- **D1** `mondead` (mon.c:3081), `m_detach`, `xkilled` (mon.c:3477), life saving, dropping the pack. The engine's present kill code moves behind these names.
- **D2** `grow_up` (makemon.c:2051), `newcham` (mon.c:5278) and the shapes of chameleons and vampires.

### Part 7. The pet (lanes `pets` and `travel`)

- **P1** `makedog`, `initedog`, taming by food, what a pet thinks of a food, abuse, its noises.
- **P2** hunger, eating, fetching, goals and steps: `dog_move` and what it calls.
- **P3** whom a pet attacks, monsters that fight each other under conflict, and monsters that push past others (`fightm`, `mdisplacem`).
- **V1** other levels: `keepdogs` (dog.c:789), `losedogs`, `mon_arrive`, and moving a monster to a random or near place (`rloc`, `mnexto`).
- **V2** waking and hiding: `wakeup` (mon.c:4333), noises, mimics, hiding under objects, peaceful witnesses.
- **V3** what the hero finds: walking into a mimic or an unseen monster, the mark it leaves on the map, searching (`attack_checks`, `map_invisible`, `mfind0`).
- Swapping places with the pet is C's too (`domove_swap_with_pet`, hack.c:2098, in T2): one step in seven stops before it, and it does not fit everywhere.

### Part 8. Commands and frontends

- `C` `m` and `#name` a monster: Opus ports the prompts and refusals, Sonnet wires them.
- `stage` places a monster asleep, tame, hidden, disguised, armed or fleeing.
- The terminal and the page show tame monsters as C highlights pets, remembered and disguised ones, and take the pet as an argument.
- `look` and `;` describe a monster as C does: tame, peaceful, trapped, disguised.

### Part 9. Oracle (lane `oracle`, Sonnet)

The kit gains four things: the state at the start and what changes in it (a `level` block with map, light, doors, engravings, rooms and floor objects, one line for each monster, one for the hero, the births), the same before each command of the hero, a scenario key for the pet, and a record of single calls with their arguments.

A call record holds the state before and after one call of a C function, with its draws between. So a function ported in wave 1 is compared with C at once, not only when the new turn calls it after wave 2.

| Trace | What it records | Replayed by |
|---|---|---|
| `startup-*` with a pet | the step `makedog` for a dog and a cat | P1 |
| `makemon-all` | one monster of every species, with its pack and state | C1, C2, C3, G1, G2 |
| `makemon-random` | 300 random ones, company included | C1, C2 |
| `mondata` (a table) | every predicate of `mondata.h` over every species | X0 |
| `sight` (a table) | `couldsee`, `cansee` and lit squares from many places on three maps | S1 |
| `walk-*` | hostiles in a room, in corridors, at doors, with the hero unseen, displaced and tracked | W1, W2, T1, T2 |
| `sleep-*` | sleepers, waiters, noises | V2, T2 |
| `flee-*` | fear, scaring squares, courage | T2 |
| `items-*` | pick up, wear, wield, eat | G1, G2, G3 |
| `shape-*` | a chameleon and a vampire for 200 turns | D2 |
| `death-*` | kills with belongings, life saving, growing up | D1, D2 |
| `pet-*` | a dog for 300 turns with food, objects and enemies; stairs; starvation; abuse | P1, P2, P3, V1 |
| `names` (a table) | `x_monnam`'s forms and C's wrappers, seen and unseen, named, saddled, tame | N1 |

A replay compares messages, draws and every `mon` line. The first difference names its turn and monster.

### Part 10. Order of work

| Wave | Opus (C lines) | Sonnet |
|---|---|---|
| 0 | | X0 extraction → X1 state and seams → X2 order of the walks; O5 oracle; X3 the loader of traces |
| 1 | Sight: S1, N1 (1,876) · Walk: W1, W2 (2,091) · Create: C1, C2, C3 (2,172) · Gear: G1, G2, G3 (1,715) | F1 fixtures at gate 1 |
| 2 | Turn: T1, T2 (1,877) · Death: D1, D2 (2,007) · Pets: P1, P2 (1,972) · Travel: V1, V2 (1,753) | F2 fixtures at gate 2 |
| 3 | Fight and commands: P3, V3 (776), naming a monster | wiring, terminal, page, cleanup of marks |

The wave totals are 7,854, 7,609 and 776. No batch is over 2,200 lines: in M3 a batch of 4,300 took four times as long as one of 2,000.

Where a lane calls another lane's function in the same wave, X1 leaves a stub with a fixed signature, and the test of the pair is written at the gate.

## Exit

The targets marked *moved on* were ✅ until the review of the whole branch (GR8-10). Q11 checked each row against the code: every open item belongs to a later milestone, and the owner moved them on (2026-12-18).

| Row | Target |
|---|---|
| monsters-combat 8, 9, 22, 25, 69, 84 | ✅ |
| monsters-combat 6 `rndmonst`, `mkclass` | 🟡, moved on: quest monsters M7; Oracle, Medusa and the Rogue level M6 |
| monsters-combat 7 spawns | 🟡, moved on: one in 25 after the Wizard is killed, M7 |
| monsters-combat 10 `m_initweap`, 11 `m_initinv` | 🟡, moved on: a minion's god M5b; shopkeeper's gold M5c; the Rogue level and the Plane of Earth M6; a candle burning down M7 |
| monsters-combat 14 `grow_up` | 🟡, moved on: a monster's potion (muse.c) M5b; the elemental planes M7 |
| monsters-combat 16 "Corpse on death" | 🟡, moved on: dragon, unicorn, golem, pudding and long worm drops M5b; burying and graveyards M6 |
| monsters-combat 19 `relobj` | 🟡, moved on: the vault guard's gold M5c |
| monsters-combat 20 `newcham` | 🟡, moved on: smell, engulfers, long worms and `mon_moving` M5b; the Rogue level M6; the steed M7 |
| monsters-combat 21 `mcalcmove`, 23 `mpickstuff` | 🟡, moved on: a galloping steed M7; Mines and Sokoban prizes M6 |
| monsters-combat 27 `m_move`, 28 `monflee` | 🟡, moved on: covetous tactics, spells, stoning and long worms M5b; sanctuary M5c; gas clouds M6; the gremlin and Sunsword M7 |
| monsters-combat 29 Elbereth | 🟡, moved on: an unfinished engraving, a headstone and sanctuary M5c; guard objects M6; the elemental planes and `flees_light` M7 |
| monsters-combat 30 doors, 31 disturb, 32 peaceful wandering | 🟡, moved on: the hider under a forced fight M5b; a shop's broken door, priests and shopkeepers in `wakeup`, `shk_move`, `gd_move`, `pri_move` M5c; iron bars, buried zombies and the Wizard's Tower M6 |
| monsters-combat 34 invisible or displaced | 🟡, moved on: under water M6 |
| monsters-combat 59 `fightm` | 🟡, moved on: `mattackm` and the answers to a pet's blow M5b; the row's M5c and M7 items |
| monsters-combat 78, 80–83, 85–87 (pets) | 🟡, moved on: ranged blows, long worms, `abuse_dog` of a pet caught or sent away, the hero's blow, kick and a revived corpse M5b; the Wizard and shopkeepers who follow, eaten goods, the guardian angel, EMIN and EPRI M5c; under water, Mines and Sokoban prizes M6; the leash, the steed, god's anger and `is_home_elemental` M7; `dogname`, `catname`, `horsename` M8 |
| flow-ui "Name a monster / pet" | 🟡, moved on: a shopkeeper's name M5c; the bones ghost M7 |
| flow-ui "Starting pet", hero "Starting pet" | 🟡, moved on: the name options M8 |
| objects-dungeon "Vision / line of sight" | 🟡, moved on: a worm's tail M5b; water, gas clouds and the Rogue level M6 |
| monsters-combat 3 "MR %" | 🟡: the data is there; `resist` is M7 |
| monsters-combat 26 "Lifesaving, vampire shifting, stoning" | 🟡: `monstone` is M5b |
| monsters-combat 33 "digging, tunneling, ..." | 🟡: the water and lava levels are M6 |
| monsters-combat 79 "Taming by thrown food or scroll" | 🟡: the scroll and the spell are M7 |
| flow-ui "Main turn loop" | 🟡: the monsters' side is C's; the sounds of a level come with its rooms (M5c, M6), lycanthropy is M5b, polymorph M7 |
| objects-dungeon "Light sources" | 🟡: burning objects on the floor are M7 |
| objects-dungeon "Teleporting monsters" | 🟡: the wand is M7 |

## Done when

- Every row above has its target, with a test or a replayed trace as evidence (`scripts/check-parity-evidence.py`).
- Every trace of Part 9 is replayed without a skip that the report does not list.
- `monster_turn.rs`'s distance field is gone, and no product code makes a monster outside `makemon`.
- `scripts/check-all.sh`, the docs check, the page tests, the Linux clippy and `cargo check -p nethacked-py` pass.
- Each gate's review has no open confirmed finding.
- Both frontends were checked in a headless run with a pet, a closed door and a sleeping monster.
- v0.8.0 is released, and the pages serve it.

## Risks

- **The field of view changes what the hero sees.** Most goldens move at gate 1, and tests that rely on the radius of 8 break. S1 lands first in its lane, and F1 mends the fixtures.
- **A pet in every new game moves every later draw.** Tests that build a world directly keep no pet: the field's default in the simulation is none, and only the session that starts a real game asks for C's choice.
- **The game gets harder between releases.** Packs, armed orcs and opened doors arrive in v0.8.0, and monsters' items arrive in v0.9.0. This is closer to C than today, but the release notes must say it.
- **Attack code called from new places.** Today's attack code expects an adjacent hostile. The `mattacku` seam keeps that contract; its callers check the range as `dochug` does.
- **Speed.** C's `mfndpos` per monster replaces one field per turn, and sight is recomputed more often. The walk of 100 monsters over 100 turns is measured at gate 2 and compared with today.
- **More work than measured.** The counts hold C lines, not the old Rust that must go. If wave 2 slips, P3 and the shapes of D2 can move to M5b without breaking the rest.

## Left to the builder

- The names of Rust types and modules, within the file sizes the code rules allow.
- How `fmon()` keeps its order, as long as a reused slot cannot change it.
- The order of commits inside a batch.
- The format of the `level` and `mon` lines, once it is written down in `tests/oracle/README.md`.
