# S1: C oracle spike (M1)

Scratch, not in the repo: `~/.cache/nethacked-spikes/oracle/` (`nh/` C copy, `play/`,
`driver/`, `c-rnglog.patch`, `rust-replay-spike.patch`, traces `open*.log`).

## Build recipe (library route, about 45 tool calls)
1. `cp -R $NETHACK_SRC oracle/nh`; `cd sys/unix && ./setup.sh hints/macOS.500`; `make fetch-lua`.
2. Apply `c-rnglog.patch`: new `include/rnglog.h` macros send `rn2 rnl rnd rne rnz d`
   through `rnglog_*(…, __func__, __FILE__, __LINE__)`. `rnd.c` defines `RND_C` (no
   macros there) and logs one line per outer call with its raw ISAAC64 draws:
   `rng 1 rnl(20)=13 @doopen_indir lock.c:904 raw=[13/20]`. The display RNG is not logged.
   Add `-DRNGLOG` to the `WANT_LIBNH` CFLAGS line of `src/Makefile`.
3. `make -j8 WANT_LIBNH=1 HACKDIR=$PWD/../play all`, run twice: the first `-j8` run races
   on the generated `include/nhlua.h`. About 7 s.
4. `libnh.a` does not link as shipped, because `sys/libnh/libnhmain.c` lags `unixmain.c` in 5.0.
   Fixes: drop `unixmain.o` from the archive; rebuild `libnhmain.o` with
   `-Dafter_opt_showpaths=libnh_after_opt_showpaths` (clash with `earlyarg.o`); stub
   `whoami`, `get_nhuuid` and `free_nhuuid` in the driver. Link: `cc driver.c src/date.o libnh-spike.a
   src/hacklib.a lib/lua/liblua-5.4.8.a -lm -lncurses -framework Foundation`.
5. Playground: `nhdat license symbols`, `sysconf` with `WIZARDS=*`, empty `perm record
   logfile xlogfile livelog`, `save/`. Before each run, delete `<uid>wizard.*` lock files:
   the driver exits mid-game.
6. Options: `pettype:none,!tutorial,!legacy,!news,!splash_screen,role:Valkyrie,race:human,
   gender:female,align:neutral`; command line `-u Spike -D` (wizard mode). `!tutorial` is
   required: with the shim, `ask_do_tutorial` loops on an empty `select_menu`.

## How a scenario's state is set up in C
- `driver.c` (139 lines) implements the shim callback. It reads a script of `key X`,
  `ext <cmd>`, `line <text>`, `yn X` and `log on|off`. It picks the `#` command by its index in
  `extcmdlist[]`. It writes `raw`/`msg`/`menu` text into the same trace as the RNG lines.
- State comes from C's own test mechanism (`test/*.lua`): `#wizloadlua open.lua` runs
  `nh.debug_flags{mongen=false,hunger=false}`, `des.reset_level`, `des.level_init` (lit
  floor), `des.teleport_region` (hero at 10,5), `des.finalize_level` and
  `des.door("closed",11,5)`. `probe.lua` reads the result back through `nh.getmap`/`u`.
  `^X` lists Str/Dex/Con/Luck as menu lines.
- Gap: attributes are random per run and `nh` Lua cannot set them; read back, copied to Rust.

## Scenario and comparison (step 4 done)
- C, 13 runs of `o` + `l` at a closed, unlocked door: 12 × `rnl(20)` then "The door opens.";
  1 × `rnl(20)=16` ≥ (15+14+18)/3, `rn2(19)` in `exercise`, then "The door resists!".
- Every turn C also draws `rn2(70)` (`maybe_generate_rnd_mon`, allmain.c:166, even with
  `mongen=false`) and `rn2(40+3·Dex)` (+ `rnd(3)` in `u_wipe_engr`, allmain.c:360-361).
- Before the spike, Rust's `handle_open_door` always opens, with no draw and no message.
  The spike lived in worktree `spike/oracle` (now removed; the branch has no commits).
  It is kept as `rust-replay-spike.patch`:
  - `nethacked-sim/src/rng_tape.rs`: a thread-local tape and `SimulationWorld::rn2/rnl` (C semantics).
  - `actions/doors.rs`: a doopen_indir port (`rnl(20)` < threshold, `acurrstr`, exercise, two messages).
  - `tests/oracle_door_spike.rs`: replays the 13 traces through `step_player_action`.
- Result: **13/13 match** on message, door state, and draw function, bound and order
  for the mechanic. Not matched: the 2–3 per-turn C draws above, which Rust never
  makes (0 own ChaCha words). Whole-turn stream parity therefore fails today;
  per-mechanic parity works.
- With the spike change: goldens 3/3 and `simulation_tests` 111/111 pass (no golden uses `OpenDoor`).

## RNG call sites needing an injectable source
- `grep … | grep -v owner_persistence | wc -l` = **149** (same at `57db59c`). Top files:
  ad_effects 23, stairs 18, world 12, monsters 12, combat 9, wand/creation 9, items 9.
  Eleven functions already take `rng: &mut impl Rng`.
- All draw from a concrete `world.rng: ChaCha8Rng` via `random_range` (Lemire sampling,
  not ISAAC64 `% x`). Seeded C=Rust streams are therefore impossible without an ISAAC64
  port. A tape sidesteps this.
- Seam: `rn2/rnd/rnl/d/rne/rnz` on the world. The live path keeps today's
  `random_range(0..x)` call, so goldens do not move. Then 149 mechanical rewrites.

## What CI would need
- CI never runs C: commit traces as fixtures (about 1 KB per scenario); Rust replay tests only.
- Regenerating the traces is a local script (`scripts/oracle/`: patch, driver, Lua scenarios,
  runner). It needs clang, make, Lua 5.4.8 (fetched or cached) and a Linux variant of
  step 4 (only macOS was tried).

## Price for a standing gate (agent-slices)
- O1 oracle kit in repo (patch, driver, scenario format, trace parser; macOS and Linux): 1 (Opus).
- O2 `NhRng` seam + tape in sim/core, 149 sites migrated, goldens unchanged: 2 (engine).
- O3 replay harness + first ~5 mechanic fixtures: 1; then about ¼ slice per ported mechanic.
- O4 per-turn draws (`maybe_generate_rnd_mon`, `u_wipe_engr` …), so whole turns compare:
  1–2. This changes goldens, so E2 or later.
- Total: about 5–6 slices to a per-mechanic gate, plus about ¼ per mechanic after that.

## Recommendation
Adopt it: libnh trace oracle, committed traces, Rust tape replay. O2 seam first (keeps goldens).
