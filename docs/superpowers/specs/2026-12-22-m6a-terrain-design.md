# M6a: traps and terrain

Status: design, 2026-12-22, on `feat/m6a` from v0.10.0's close (`58394458`). Plan: `docs/superpowers/plans/2026-12-22-m6a-terrain.md` (new).
Roadmap: [M6 — Dungeon breadth](../../roadmap.md#m6--dungeon-breadth--xl), part M6a, release v0.11.0.

## Intent

After M5c an ordinary level has C's rooms, doors and corridors, and the ground
is empty. No level of normal play has a trap, a fountain, a sink, a grave or an
altar. A staged trap prints a line and moves nobody. A monster walks over every
trap (`mintrap` is a stub). The hero cannot dig, pick a lock, sit, or fall
through a hole.

After M6a the ground is C's. `mktrap` lays every trap type an ordinary level
can have, and each does to the hero, to a monster and to an object what C's
does. Water, lava and ice behave. Fountains, sinks, thrones and graves are on
the levels and can be used. The hero digs, falls, teleports, unlocks, forces
and untraps. Gas clouds drift and expire.

The owner's standing goal is a game indistinguishable from NetHack 5.0, with
each mechanic checked against C. The way of working is that of M5c.

## M6 is cut in three

M6 owns 615 unported C functions with 25,806 lines; M5c had 14,600. One release
of that size would keep `main` closed for weeks and make one review of
everything. As M5 was, M6 is cut in three:

| Part | Release | What | C files |
|---|---|---|---|
| M6a | v0.11.0 | traps and terrain, on the levels the engine has | `trap.c`, `dig.c`, `region.c`, `teleport.c`, `lock.c`, `fountain.c`, `sit.c`, the rest of `mklev.c` |
| M6b | v0.12.0 | C's level language and the dungeon: the special rooms, themed rooms, the Mines, Sokoban, the Oracle, the Big Room, the quest, Medusa | `sp_lev.c`, `selvar.c`, `mkmap.c`, `mkroom.c`, `dungeon.c`, `extralev.c`, `dat/*.lua` |
| M6c | v0.13.0 | the Castle, Fort Ludios, Gehennom, the towers, the invocation, the planes | `mkmaze.c`, `dbridge.c`, the guardian angel |

M6a comes first because the special levels of M6b are full of what it brings:
C's `dat/*.lua` place 794 traps and 603 doors.

## What was measured (2026-12-22, `feat/m6a` at `58394458`)

**Size.** The plan's cards hold what `scripts/plan/engine_map.py --size` prints
for them; the plan's *Batching* has the numbers.

**The engine:**
- **Tiles.** `Tile` (`crates/nethacked-types/src/lib.rs`) has 15 variants and is
  named 1,209 times in 258 files. C has 37 types (`levl_typ_types`, rm.h:55).
  There is no fountain, sink, throne, grave, tree, iron bars, ladder or secret
  corridor. Ice is `Pool { frozen: true }`. `Tile::Pit` is a tile, and a pit in
  C is a trap.
- **Traps.** `TrapType` has 13 of C's 23. `TrapRecord` has a type, a state and a
  square; C's `struct trap` also has the launch point and object, the teleport
  destination, the note of a squeaky board, the conjoined pits, `madeby_u`,
  `once` and `tseen`.
- **Entry points.** `spring_trap_on_hero` and `trap_springs`
  (`crates/nethacked-sim/src/actions/hero_step.rs`) are the engine's own.
  `mintrap` (`crates/nethacked-sim/src/mtrap.rs`) and `maketrap`
  (`crates/nethacked-sim/src/muse/escape.rs`) are stubs that ported code calls.
- **Timers.** `ObjectTimerQueue` (`crates/nethacked-sim/src/object_timers/queue.rs`)
  holds two kinds, a corpse that rots and one that revives. C has one queue for
  objects and the level (`timeout.c`), and ice that melts is a timer of the level.
- **Regions.** None.
- **Markers.** About 385 comments name M6, 241 of them on a call that is not modelled.

**Oracle.** Five scenarios place traps with `des.trap`. The kit's Lua level
language places every trap type, water, lava, ice, a fountain and a sink. Two switches
are added: rooms filled on a plain level, and wizard mode off in the recorded
part, where C takes other branches.

## Decisions already made (by the owner)

- Port C, function by function, checked by traces; no approximation where C has a rule.
- No backward compatibility: no old save is migrated.
- The guardian angel is M6 (M5c's call 5); it goes to M6c with its only maker.
- The kick is M7 (M5c's call 10).
- Three releases per large milestone, narrow lane checks, the C tree read-only.

## Calls made in this design

They follow from the measurements and the decisions above. The owner may change
any of them; calls 1 and 6 change the roadmap.

1. **M6 becomes three releases**, as above.
2. **Tiles become C's types.** `Tile` gains a variant for each C type it lacks,
   with C's flags of rm.h as fields. `Pool { frozen }`
   and `Tile::Pit` go: ice is a type, and a pit is a trap. *Otherwise:* two pits
   in one engine, and `is_pit` has two answers.
3. **C's timer queue comes forward from M7** (`start_timer`, `run_timers` and
   what they call). Ice that melts and a corpse that is buried need it. The
   timers of eggs, figurines and burning lamps stay M7, on the same queue.
4. **`mintrap` comes forward from M7**: it is the monster's half of every trap.
   `lock.c` and `dig.c` come whole, with `maybe_reset_pick`, `picking_lock` and
   `is_digging`.
5. **What stays a stub:** the ball and chain (`drag_ball`, `ballfall`), riding
   (`dismount_steed`), `poly_obj`, `potionbreathe` and the lit potions are M7's.
   A trap calls them at C's place, and its trace stops there with that owner.
6. **M6b reads C's Lua files as they are**, through a small interpreter written
   for this project. It is stated here because M6a must not hand-write a level
   that M6b would throw away. M6b's own design decides the details. *Otherwise:*
   131 files with 17,223 lines are translated by hand, which the standing rule
   "extract, never hand-port" forbids.
7. **The levels stay the engine's until M6b.** M6a fills C's ordinary level.
   Sokoban, the Mines and Gehennom keep their maps, with traps where their
   makers place a pit today.
8. **The dungeon is five levels deep until M6b**, so a hole, a trap door and a
   level teleporter end at the level the engine has. The destination is worked
   out as in C.
9. **`getpos` comes as a question** (a position), like every other prompt; the
   cursor loop of `getpos.c` is the interface's, and the frontends move it. Teleport control (which M5b left asking and
   staying) uses it.

## Goals, non-goals, anti-goals

**Goals:**
1. **Every trap type** of `trap.h`, laid by `mktrap` with C's draws and sprung
   on the hero, a monster, a thrown or rolling object.
2. **Terrain**: water, lava and ice to walk on, fall into, freeze and melt; what
   water, fire and acid do to a pack.
3. **Furniture**: fountains, sinks, thrones, graves and altars on ordinary
   levels, with `#dip`, quaffing, `#sit`.
4. **Digging**: with a pick-axe and a mattock, sideways and down; holes, pits
   and what is buried.
5. **Teleport and falling**: within a level and between levels, for the hero, a
   pet and an object.
6. **Locks**: keys, lock picks and cards, `#force`, `#untrap`, box traps.
7. **Gas regions**, and the `getpos` question.
8. **Both frontends and the APIs** show and accept what is new.

**Non-goals** (milestone in brackets):
- Zoos, throne rooms, swamps and the other special rooms; themed rooms; special
  levels; the depth of the dungeon. (M6b)
- The drawbridge, mazes, the vibrating square's invocation, the planes' air and
  water. (M6c)
- The kick, riding, the ball and chain, the hero's wand of digging and the full
  port of her zap (the legacy wand of cold freezes through C's function),
  scrolls that make a gas cloud. (M7)

**Anti-goals.** M6a fails, even with green tests, if:
- a trap has two implementations, or `trap_springs`, `trigger_trap` or
  `Tile::Pit` remain after gate 1, or `disarm_trap`, `can_trigger_trap`,
  `maketrap_web`, `maketrap_niche` or `push_boulder` after gate 2;
- a level's traps or furniture are laid by engine code instead of `mklev.c`'s;
- a function that is ported draws where C does not, or a caller calls a stub
  outside C's place and condition;
- a replay passes because the harness skips what differs.

## Approaches considered

**How the traps replace the engine's.**
- **A. Fill `trap_springs` arm by arm.** Always playable, but the hero's and the
  monster's halves of one trap would be in two places; in C each
  `trapeffect_*` does both.
- **B. C's `dotrap` and `mintrap` over one `trapeffect_selector`**, with a stub
  per trap type that wave 1 fills.

**Pick B.**

**How tiles change.**
- **A. A byte of C's type beside the enum.** No churn, but two truths per square.
- **B. The enum grows.** The compiler lists the exhaustive matches only; X1 lists
  the others and decides each by its C macro.

**Pick B**, in one Sonnet task before any lane is cut, so that no lane meets it.

## Design

### Part 1. State, tables and seams (lane `sim`, Sonnet, wave 0)

The tiles, `struct trap`, the level's cell flags (`W_NONDIGGABLE`,
`W_NONPASSWALL`, `candig`), buried and travelling objects, the regions, the contexts of picking a lock and digging,
`u.uinwater`, and the modules of the later cards with stubs. No golden moves.

### Part 2. Helpers (lane `sim`, Opus, wave 0)

What three or more lanes call: `set_utrap`, `reset_utrap`, `deltrap`,
`maketrap`, `immune_to_trap`, `set_levltyp`, the predicates of water and depth,
`thitm`, `make_grave`, and C's timer queue; and the calls that done ports owe
to them.

### Part 3. Oracle (lane `oracle`, Sonnet, wave 0)

Scenes for each trap type (hero, monster), water, lava, ice, each piece of
furniture, digging, holes, locks, boxes, gas; the loader reads and compares
C's traps with all their fields, and the regions.

### Part 4. Wave 1

- `trap`: the traps that hurt, burn and enchant; then `mktrap` and the furniture's makers.
- `pit`: the traps that hold and move; then rolling boulders and statues.
- `water`: water, lava, ice and what they do to objects.
- `tele`: teleport within and between levels; then gas regions.
- `dig`: digging.

### Part 5. Wave 2

- `lock`: locks; then `#untrap` and trapped boxes.
- `feature`: fountains and sinks; then thrones and `#sit`.
- `dig`: what is buried, objects that fall between levels, iron bars, `scatter`,
  and the boulder the hero pushes (`moverock`).

### Part 6. Wave 3

The markers that name M6a, the APIs, both frontends, the cleanup and v0.11.0.

## Exit

Rows of [objects-dungeon.md](../../parity/objects-dungeon.md),
[hero.md](../../parity/hero.md) and [flow-ui.md](../../parity/flow-ui.md):

| Row | Planned | Cards |
|---|---|---|
| objects-dungeon "Trap type catalog" | ✅ | X1 |
| objects-dungeon "Trap generation on levels" | ✅ | M1 |
| objects-dungeon "Trap effects" | 🟡 (the ball and chain, riding: M7) | T1, T2, T3 |
| objects-dungeon "#untrap" | ✅ | T4 |
| objects-dungeon "Monsters triggering traps" | ✅ | T1, T2, T3 |
| objects-dungeon "Teleport within level" | ✅ | E1 |
| objects-dungeon "Teleport control" | ✅ | X1, E1 |
| objects-dungeon "Level teleport" | 🟡 (depth: M6b) | E1 |
| objects-dungeon "Fountains, sinks, thrones, graves, trees, iron bars, ladders, altars in rooms" | 🟡 (niches have iron bars; M6b's levels place the rest, trees and ladders) | M1, F1, F2 |
| objects-dungeon "Doors, secret doors, secret corridors" | ✅ | X1, M1 |
| objects-dungeon "Locked doors in levels" | ✅ | L1 |
| objects-dungeon "Keys, lock picks, credit cards" | ✅ | L1 |
| objects-dungeon "#force (open locked box with weapon)" | ✅ | L1 |
| objects-dungeon "Pick-axe / mattock digging" | ✅ | D1 |
| objects-dungeon "Digging (dig.c: dig down, holes, through rock)" | 🟡 (the hero's wand: M7) | D1, D2 |
| objects-dungeon "Gas clouds / regions" | 🟡 (the scroll: M7) | R1 |
| hero "Swimming/drowning, water/lava entry" | ✅ | W1 |
| hero "#sit (on traps, items, water, lava)" | 🟡 (`altar_wrath`: M7) | F2 |
| hero "Quaffing from a fountain" | 🟡 (the wish, being sick: M7) | F1 |
| hero "Dipping into a fountain (Excalibur, water moccasins, nymph, demon wish)" | 🟡 (the wish: M7) | F1 |
| hero "Fountain drying up / gems" | ✅ | F1 |
| hero "Sinks (quaff, kick, ring identification, dip)" | 🟡 (the kick: M7) | F1 |
| hero "Levitation timeout and landing" | ✅ | T1, W1 |
| hero "Boulder pushing" | ✅ | D2 |
| flow-ui "`#sit` (M-s)" | ✅ | F2, A1, N1, B1 |
| flow-ui "`#force` (M-f)" | ✅ | L1, A1, N1, B1 |
| flow-ui "`#untrap` (M-u)" | ✅ | T4, A1, N1, B1 |
| flow-ui "`^T` teleport" | ✅ | E1, A1, N1, B1 |
| flow-ui "`#dip` (M-d)" | 🟡 (`potion_dip`: M7) | F1, A1, N1, B1 |

At gate 3 (GR21-11) one of the ✅ rows held, "Trap type catalog" ("Fountain drying up / gems" was ✅ already). The other planned ✅ stay 🟡: each waits for a part of M6b, M7 or M8, which its row in the parity table names.

## Done when

- Every card is done, and no marker in `crates/` names M6a.
- The rows above are as planned, or the owner has moved them on.
- `check-all.sh` and CI are green; each golden that moved has a proven cause.
- An ordinary level of a new game has traps and furniture, and each trap type
  has a trace of the hero and one of a monster that replay to the end or to a
  stop with an owner.
- Both frontends show each new tile and trap, and the browser smoke passes.

## Risks

- **Every golden that walks a new level moves** when M1 lands. It lands once, at
  gate 1, and the cause is proven on one family by taking it back.
- **The tile change touches 258 files.** X1 does it before any lane is cut.
- **T1 and T2 call each other** through `trapeffect_selector`. Each is a stub in
  the other's lane; the trial merge runs as soon as both are done.
- **Stubs called at the wrong place** cost M5c a repair at two gates. X1 writes a
  stub's body and calls none. The porter of the caller makes the call, at C's
  place and under C's condition; `call_tree.py --seams` lists those calls.
- **Falling changes the level in the middle of a move.** C defers a
  trap's fall and a level teleport (`schedule_goto`, `deferred_goto`); a hole
  the hero digs calls `goto_level` at once. So does the engine.
- **Several lanes owe calls to one done function** (`zap_over_floor`,
  `domove_core`). The plan's table *Shared callers* gives each to one card.

## Left to the builder

- The names of the Rust modules inside a card's directory.
- How many Rust functions a long C function becomes, cut at C's own steps.
