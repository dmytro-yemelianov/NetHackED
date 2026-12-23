# M6b: C's dungeon and its levels

Status: design, 2026-12-23, on `feat/m6b` from v0.11.0's close (`099c9018`). Plan: `docs/superpowers/plans/2026-12-23-m6b-levels.md` (new).
Roadmap: [M6 — Dungeon breadth](../../roadmap.md#m6--dungeon-breadth--xl), part M6b, release v0.12.0.

## Intent

An ordinary level is C's since M6a. The dungeon around it is not. The Dungeons of
Doom end at depth 5, the branches are entered at fixed depths, and every special
level is drawn by engine code: one Minetown, one Mines' End, a Sokoban that is
no puzzle, one quest map for all roles, a Gehennom of a few rooms. There are no
themed rooms, no zoos, no Oracle, no Medusa.

After M6b the dungeon is the one C makes from `dungeon.lua`, with every branch
and special level where C's draws put it, and every level comes from C: either
from `makelevel` or from its own file `dat/*.lua`, read as it is.

## What was measured (2026-12-23, `feat/m6b` at `00ea4416`)

**C, unported:** 415 functions with 13,623 lines, on 14 cards. The review of
the plan added 20 to the first count, and the merge of C's wall types six more: functions a stand-in of the engine had hidden.

| File | Functions | Lines | |
|---|---:|---:|---|
| `sp_lev.c` | 137 | 5,099 | the level language |
| `nhlua.c`, `nhlobj.c`, `nhlsel.c`, `selvar.c` | 126 | 2,995 | what the files call, without C's own memory and state handling |
| `dungeon.c` | 78 | 2,375 | the dungeon, its queries, the overview |
| `mkmaze.c` | 32 | 1,351 | mazes, regions of arrival, wallification, Orcish Town, the planes' bubbles |
| `mkmap.c`, `extralev.c`, `mkroom.c` | 26 | 1,027 | caves, the Rogue level, zoos and swamps |
| `mklev.c`, `dbridge.c`, `detect.c`, `mplayer.c`, `region.c`, `questpgr.c` | 10 | 403 | the themes' end, a drawbridge set up, Sokoban's map, player monsters, clouds, a level's message |
| `display.c` | 6 | 373 | which symbol a wall shows |

**The files:** 131 `dat/*.lua`, 626,939 bytes; `quest.lua` is text for M8. The
interpreter (`crates/nethacked-lua`, card LU1, on `lane/lua`) runs all of them on
a fake host. `themerms.lua` takes 3.5 ms to load, `hellfill.lua` 0.4 ms to run.

**What lives in the themes' Lua state between two levels:** the global `align`
that `nhlib.lua` shuffles when it is loaded, and nothing else: `postprocess` is
emptied at the end of each level. C keeps one state for each dungeon and does not
save it.

**The engine:**
- `BranchId` and a level number in it are C's `d_level` under another name, named
  735 times in 156 files. The tables behind it are constants
  (`branch.rs` of `nethacked-core`, gone since the cutover): five levels in the Dungeons of Doom.
  `RogueLevel` and `WizardsTower` are branches there; in C they are levels.
- `generate_level` (`generate.rs` of `nethacked-sim`, gone since the cutover) picks
  one of twelve hand-made makers by branch and depth. It also lays the Bell, the
  Candelabrum, the Book, the candles and the Amulet on the floor of levels.
- The planes, Medusa, the Castle, Fort Ludios and the towers cannot be reached.
- 119 markers name M6b.

**Oracle:** the kit records whole levels and the seed that made them;
`mklev_tests.rs` makes the same level from that seed. C's `SPLEVTYPE` picks a
variant of a special level in wizard mode. So each file can be checked square by
square.

## Decisions already made (by the owner)

- M6 is three releases; M6b reads C's Lua files as they are, through an
  interpreter of our own (2026-12-22).
- Port C, function by function, checked by traces.
- No backward compatibility: no old save is migrated.
- A release is the owner's word.

## Calls made in this design

They follow from the measurements. The owner may change any of them; call 1
changes the roadmap.

1. **Every level file is loaded in M6b, Gehennom, the Castle, Fort Ludios, the
   towers and the planes included; what happens on them stays M6c.** C makes the
   dungeon as one tree: `init_dungeons` places all branches in one run of draws.
   *Otherwise:* C's Dungeons of Doom would hang on the engine's hand-made
   Gehennom, and that joint would be written, tested and thrown away in M6c. The
   price is about 1,250 lines of `mkmaze.c` and `dbridge.c` moved from M6c.
   M6c keeps: opening, closing and destroying a drawbridge and its tune, the
   fumaroles, the moving of the bubbles and clouds of the Planes of Water and Air
   (they are made here, with Baalzebub's walls), the special player monsters, the invocation (`mkinvokearea`), the way into the
   planes, the guardian angel.
2. **`BranchId` keeps its name and becomes C's dungeon number**, one variant for
   each dungeon of `dungeon.lua`; `RogueLevel` and `WizardsTower` go. The depths,
   the entries and the special levels come from a `Dungeon` in the world, made by
   `init_dungeons`. *Otherwise:* 156 files change for a new name.
3. **The cutover is one card in wave 2.** Until then the new loader is reached
   only by tests. All goldens move once.
4. **No Lua state is kept in the world.** The interpreter is made for a level and
   dropped after it. The world keeps, for each dungeon, the order of `align` that
   its themes drew, and a rebuilt state gets that order without drawing. This keeps
   the world a plain value that can be cloned and saved. *A named difference:*
   C loses the state with the process, and after a restore it draws the order again;
   the engine keeps it.
5. **The level files are shipped as they are**, in the new `data/nethack-5.0/dat/`,
   written by the extraction and compiled in. NetHack's licence is ours.
   `quest.lua` is left out until M8.
6. **The invocation keeps the engine's ritual until M6c**, on C's level with C's
   vibrating square. The things it needs come from where C puts them: the Bell
   from the nemesis, the Candelabrum from Vlad, the Book from the Wizard, the
   Amulet from the Sanctum's high priest. The ways the engine has to end a game
   with the Amulet stay as they are.
7. **The quest's levels come; its talk does not.** Who may pass, the leader's
   speech and `quest.lua` are M8's. The engine's present checks stay.
8. **The tutorial waits for M8.** Its two files need the interface's key names and
   options. The dungeon it lies in is made, unconnected, as in C.
9. **`#overview`, `^O` and `#annotate` come with the dungeon** (`mapseen`): they
   are how a player finds the way in a dungeon that differs each game.
10. **C's debugging of levels** (`#wizloaddes`, `tport_menu`, `print_dungeon` for
    a wizard) is ported only where the wizard's `^V` list needs it.

## Goals, non-goals, anti-goals

**Goals:**
1. **C's dungeon**: `dungeon.lua` through `init_dungeons`, the same tree as C from
   the same seed.
2. **The level language**: every function of `des`, `nh`, `obj`, `selection` and
   `u` that a level file calls, with C's draws in C's order.
3. **Every level file but the tutorial's** makes the level C makes, flipped as C flips it.
4. **Special rooms and themed rooms** on ordinary levels.
5. **The dungeon overview** in both frontends.
6. **No hand-made level is left** in play or in the crates.

**Non-goals** (milestone in brackets): what call 1 leaves to M6c; quest talk,
achievements, the tutorial, bones (M8); the Oracle's consultation is `rumors.c`
(M8), her level comes now.

**Anti-goals.** M6b fails, even with green tests, if:
- a level file is changed, translated or patched to make it load;
- `des.*` accepts what the engine cannot do and says nothing: it is a marker with
  an owner, listed in the report, or an error;
- after gate 2 any of `gen_sokoban`, `gen_minetown`, `gen_mines`, `gen_valley`,
  `gen_gehennom`, `gen_quest_*`, `branch_entrance_depth` or `branch_max_depth` remains;
- a level is compared with C by its shape only, when its monsters, objects and
  traps are in the trace.

## Approaches considered

**How the level language reaches the engine.**
- **A. The files write a neutral list of commands, and the engine runs it later.**
  Clean crates, but the files ask the level while they build it
  (`nh.getmap`, `selection.match`, `room.width`) and draw between commands.
- **B. The `des` functions act on the world at once**, as C's do, with the world
  as the interpreter's host.

**Pick B.**

**How the loader is written before the dungeon exists.**
- **A. The dungeon first, then the loader.** Two waves one after the other.
- **B. Both at once.** The loader takes a level's name and place as arguments in
  tests; `Is_special` and `In_hell` are stubs until the dungeon's card lands.

**Pick B.**

## Design

### Part 1. State and seams (lane `sim`, Sonnet, wave 0)

The `Dungeon` (dungeons, branches, special levels, level flags, `mapseen`), the
level's own additions (regions of arrival, exclusion zones, `is_maze_lev`,
`corrmaze`, `rndmongen`, `deathdrops`, the premapped and wall flags), a drawbridge
with its direction and what is under it, `DBWALL`; the interpreter in the
workspace, the files in `data/`, and stubs for the later cards. The level in the
making is a field of the world that is not saved, and the world is the host of
the interpreter. Before it a card of types alone: C's 11 kinds of wall, the
drawbridge, and C's number for each dungeon.

### Part 2. The glue (lane `glue`, Opus, wave 0)

The Lua state of a level: `nhlib.lua`, the readers of a table's fields
(`get_table_*`), `nh.*`, `obj.*`, `u.*`, and the places a command names
(`get_location` and its family), and the way in (`load_special`, `des.level_init`,
`des.level_flags`), so that each lane of wave 1 can replay. Every other card stands on it.

### Part 3. Oracle (lane `oracle`, Sonnet, wave 0)

The kit writes the dungeon after `init_dungeons`, and a scene for every level
file: each variant once, some flipped, themed rooms by name, mazes and the Rogue
level, which have no file, and ordinary levels as play makes them. C runs without
its debug mode here, for that mode changes the draws of the dungeon.

### Part 4. Wave 1

- `dungeon`: `init_dungeons` and the queries on it.
- `select`: selections.
- `level`: the level's frame: filling, flipping, joining doors, ways out; then monsters and objects.
- `map`: maps, terrain, regions, mazes' paths.
- `thing`: rooms, doors, stairs, altars, traps.
- `maze`: mazes and arrival regions; caves, the Rogue level, a drawbridge.
- `sim`: the look of corners, tees and crosses.
- `dungeon`, after its first card: zoos, throne rooms, swamps.

### Part 5. Wave 2

- `sim`: first the tests move to levels named as C names them; then the cutover:
  `makelevel` picks the level as C does, the dungeon is made
  at the start of a game, and the hand-made levels go; then the arrivals of `goto_level`.
- `dungeon`: the overview.

### Part 6. Wave 3

The markers that name M6b, the APIs, both frontends, the cleanup and v0.12.0.

## Exit

Rows of [objects-dungeon.md](../../parity/objects-dungeon.md) and
[flow-ui.md](../../parity/flow-ui.md):

| Row | Planned | Cards |
|---|---|---|
| objects-dungeon "Special-level engine (sp_lev.c + Lua des.* API)" | ✅ | G1, E1, L1, L4, L2, L3 |
| objects-dungeon "Dungeon structure (dungeon.lua, branch placement)" | ✅ | D1, C2 |
| objects-dungeon "Stairs and branch stairs" | ✅ | C2, C3 |
| objects-dungeon "Themed rooms" | ✅ | C2 |
| objects-dungeon "Room-and-corridor generation" | ✅ | C2 |
| objects-dungeon "Zoos, throne rooms, beehives, barracks, graveyards, morgues, leprechaun halls, cockatrice nests, anthills, swamps" | ✅ | R1 |
| objects-dungeon "Trap generation on levels" | ✅ | M2, C2 |
| objects-dungeon "Doors, secret doors, secret corridors" | ✅ | L1, L3 |
| objects-dungeon "Locked doors in levels" | ✅ | L3 |
| objects-dungeon "Lit/dark rooms" | ✅ | L1, L2 |
| objects-dungeon "Fountains, sinks, thrones, graves, trees, iron bars, ladders, altars in rooms" | ✅ | L2, L3 |
| objects-dungeon "Vaults and vault guards, niches, closets" | ✅ | C2 |
| objects-dungeon "Shops (by type)" | ✅ | L3, L4 |
| objects-dungeon "Temples / priests" | ✅ | L3 |
| objects-dungeon "Gnomish Mines filler levels" | ✅ | M2, C2 |
| objects-dungeon "Minetown variants (7)" | ✅ | M1, C2 |
| objects-dungeon "Mines' End variants (3) + luckstone" | ✅ | L2, C2 |
| objects-dungeon "Sokoban (4 levels x 2 variants, C puzzles)" | ✅ | L2, L3, C2 |
| objects-dungeon "Oracle" | 🟡 (the consultation: M8) | L2, C2 |
| objects-dungeon "Big Room (13 variants)" | ✅ | E1, L2, C2 |
| objects-dungeon "Rogue level" | ✅ | M2, C2 |
| objects-dungeon "Quest per role (home/locate/goal + fillers, 13 roles)" | 🟡 (the talk and the entry: M8) | C2 |
| objects-dungeon "Medusa's level (4 variants)" | 🟡 (the mirror: M7) | M1, C2 |
| objects-dungeon "Fort Ludios" | ✅ | D1, C2 |
| objects-dungeon "Castle (drawbridge, wand of wishing)" | 🟡 (the bridge's tune and its end: M6c) | M2, C2 |
| objects-dungeon "Valley of the Dead" | ✅ | C2, C3 |
| objects-dungeon "Gehennom mazes" | ✅ | M1, C2 |
| objects-dungeon "Demon lairs (Juiblex, Orcus, Asmodeus, Baalzebub), fake wizard towers" | ✅ | M1, C2 |
| objects-dungeon "Vlad's Tower" | ✅ | C2 |
| objects-dungeon "Wizard's Tower" | ✅ | C2 |
| objects-dungeon "Moloch's Sanctum" | 🟡 (the way in: M6c) | C2 |
| objects-dungeon "Elemental Planes (Earth, Air, Fire, Water)" | 🟡 (moving bubbles, fumaroles and the way in: M6c) | M1, C2 |
| objects-dungeon "Astral Plane" | 🟡 (the angel and the end: M6c) | C2 |
| objects-dungeon "Vibrating square / invocation" | 🟡 (`mkinvokearea`: M6c) | M1, C3 |
| flow-ui "`^O` overview" | ✅ | V1, A1, N1, B1 |
| flow-ui "`#annotate` (M-A)" | ✅ | V1, A1, N1, B1 |
| flow-ui "Dungeon overview" | ✅ | V1 |

## Done when

- Every card is done, and no marker in `crates/` names M6b; each that names M6c
  is of call 1's list.
- The rows above are as planned, or their notes name what each still waits for.
- `check-all.sh` and CI are green; each golden that moved has a proven cause.
- From one seed the engine and C make the same dungeon, for 50 seeds.
- Each level file but the tutorial's has a trace that the engine replays to the
  end of the level's making: squares, light, rooms, doors, stairs, traps,
  monsters, objects and the state of the random numbers.
- The same for the Rogue level, for mazes without a file, and for 20 ordinary
  levels with C's themed rooms.
- A bot's game goes from level 1 through the Mines, Sokoban and down to Medusa
  without a panic; every level of a dungeon is made for 20 seeds.
- Both frontends show the overview, and the browser smoke passes.

## Risks

- **The cutover touches everything that names a depth**: 322 tests in 67 files.
  A test that needs a level asks for it by name; C1 brings that helper, and
  the tests that can move do so before the switch.
- **One wrong draw early in a level hides everything after it.** The scenes are
  ordered from the simplest file to the largest, and a comparison names the first
  draw that parts.
- **Stubs called at the wrong place.** As in M6a, X1 calls none but
  for the two new commands.
- **Play gets much longer.** The dungeon goes from 5 to about 50 levels. Saves and
  the page's memory grow with the levels visited; Z1 measures both.
- **Hunger, difficulty and bots** were tuned by nobody for this depth, and by C for
  exactly it. Bots' goldens change; their policies do not have to win.
- **The wasm grows** by about 0.6 MB of files and the interpreter; Z1 measures it.

## Left to the builder

- The names of the Rust modules inside a card's directory.
- How many Rust functions a long C function becomes, cut at C's own steps
  (`flip_level` 390 lines, `lspo_map` 245, `lspo_object` 199, `lspo_monster` 187).
