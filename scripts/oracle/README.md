# Oracle kit

Records what C NetHack 5.0 does in short scripted scenarios: its messages,
prompts and windows next to every core RNG call. The traces are fixtures in
[tests/oracle](../../tests/oracle/README.md), which also documents their
format. Only this kit builds or runs C, and only on a developer's Mac; CI and
product code never do.

## Rebuild

```sh
scripts/oracle/build.sh                       # idempotent; about 25 s from scratch
python3 scripts/oracle/record.py --all        # every scenario
python3 scripts/oracle/record.py door-open rest-long
python3 scripts/oracle/record.py --check tests/oracle/traces/*.trace
```

Needs macOS with the Xcode command line tools (clang, make) and, for the
first build, network access: `make fetch-lua` downloads Lua 5.4.8.
`build.sh` exits on any other system; the link fixes were only tried on
macOS. Linux would need a `hints/linux.500` hunk in the patch and the link
line without `-framework Foundation`.

Environment:

- `NETHACK_SRC`: the C tree (default: the tree `scripts/nhversion.py` names, the
  `NetHack-5.0.0` link in the repository root). It is only read.
- `NETHACKED_ORACLE`: the work directory (default `~/.cache/nethacked-oracle`):
  `nh/` (patched copy), `driver`, `play/` (playground), `logs/` (the raw log
  and expanded script of each trace's last recording), `build.log`.

`build.sh` does, in order:

1. Copy `$NETHACK_SRC` to `nh/`, apply `rnglog.patch`, run
   `sys/unix/setup.sh hints/macOS.500`. A changed patch starts this over. Before it
   applies the patch, `patch_report.py` tries each hunk alone: on a new C tree, every
   hunk that does not apply is named with its C function and the build stops.
2. `make fetch-lua`, once.
3. `make -j8 WANT_LIBNH=1 all`, then `make` again: the parallel run races on
   the generated `include/nhlua.h`.
4. Link fixes, because `sys/libnh/libnhmain.c` lags `unixmain.c` in 5.0: drop
   `unixmain.o` (a second `main`) and the nested Lua archive from `libnh.a`,
   and link `driver.c` against it; the driver stubs `whoami`, `get_nhuuid`
   and `free_nhuuid`.
5. The playground: `nhdat`, `license`, `symbols`, the libnh `sysconf` with
   `WIZARDS=*`, empty `perm record logfile xlogfile livelog`, `save/`.

## What the patch changes

- `include/rnglog.h`, `include/hack.h`: macros send `rn2 rnl rnd rne rnz d`
  through `rnglog_*` with `__func__`, `__FILE__` and `__LINE__`.
- `src/rnd.c`: defines `RND_C` (no macros there) and logs one line per outer
  call, with its raw ISAAC64 draws, to `$NH_RNGLOG`.
- `hints/macOS.500`: `-DRNGLOG` for the libnh build.
- `sys/libnh/libnhmain.c`: renames its `after_opt_showpaths` (it clashes with
  `earlyarg.o`), and sets `iflags.window_inited` after `init_nhwindows`, as
  tty does once its windows are up. Without it `done()` skips the tombstone.
- `src/nhlua.c`: a scenario may assign `u.uhp`, `u.uhpmax`, `u.uen`,
  `u.uenmax` and `u.uhunger`. Stock Lua cannot set any hero field.

- `include/rnglog.h`, `src/rnd.c`, `src/allmain.c`: `rnglog_step()` writes a
  `step <name> ident=<n>` line before each step of `newgame()` (the nine steps
  of allmain.c:783-824, and `newgame_end` after the last, so that step holds
  nothing from `moveloop_preamble` or the kit's Lua load); `record.py` refuses a `probe` line C's `pline` cut (`...` and the last 3 characters
  at 255), and keeps the draws of `init_objects`,
  `u_init_inventory_attrs` and `u_init_skills_discoveries` and turns every other
  step's draws into one `draws <n>` line.
- `src/nhlua.c`: `u.clear_inventory()` also restarts the letters at `a`.

Game rules are untouched.

A hunk that adds lines to a file whose draws the traces name (`@function file:line`) ends with
`#line N`, so those numbers stay what the stored traces hold (O1, M6b).

## The state code (O5)

`oraclestate.h` is a file of the kit, not of the patch: `build.sh` copies it to
`src/oraclestate.h` of its C copy when it changed, and `rnd.c` (patched)
includes it. It writes the state lines and wraps the twelve functions of
`@calls`: the patch renames each definition to `<name>_real` (`postmov` stops
being `staticfn`) and the wrapper of the same name in `oraclestate.h` writes
the lines around the real call. The switches are the environment variables
`NH_ORACLE_STATE`, `NH_ORACLE_TURNS` and `NH_ORACLE_CALLS`, which `record.py`
sets from the keys above; without them the kit writes what it wrote before.
The hooks are `oracle_step` (in `rnglog_step`), `oracle_log_on` (the driver, at
`log on`) and `oracle_turn` (`moveloop_core`). To change the patch: copy the
C tree twice (`cp -R NetHack-5.0.0/ a; cp -R a b`, remove the link
`NetHack-5.0.0` inside each, `patch -p1 < rnglog.patch` in `b`), edit `b`, and
`scripts/oracle/mkpatch.sh a b > rnglog.patch`.

## The same game twice (O6)

Found late, two more sources of difference: `ubirthday` of C (`u_init.c`,
`time(&ubirthday)`) makes shopkeeper names and sexes and T-shirt texts, so a
trace with a shop on a later level changed with the hour of the recording;
the kit sets it to the fixed clock (`getnow`). And before `log on` the driver
asks C for a full recalculation of the view (`oracle_vision_refresh`: a scene
that changes terrain after `finalize_level` with `des.terrain` asks for none,
so C could go on seeing through a new wall). Re-recording every stored trace
with it gave the same bytes for all but the six `startup-pet-*` (their draws
cite `u_init.c` line numbers, moved by the patch). F94: a recalculation alone
kept the old view, because `des.terrain` changes `levl[][].typ` only
(`set_levltyp`, mkmaze.c) and `vision_recalc` reads the table of clear squares
that `vision_reset` built in `finalize_level` (`makemap_prepost`, cmd.c). The
refresh now calls `vision_reset()` first. Of all 188 traces and the tables,
only `walk-squeeze` changed with it (the same draws; monsters behind its new
walls are no longer seen)

Two recordings of one scenario are the same bytes. `record.py` gives the driver
`NH_ORACLE_SEED` and `NH_ORACLE_NOW`, and a clean environment (`PATH`,
`TMPDIR`, and a `HOME` of the kit's own, `$NETHACKED_ORACLE/home`, always empty: with a NETHACKOPTIONS
that is not a file name C still reads the default file found through HOME, cfgfiles.c rcfile; `TZ=UTC`, `LC_ALL=C`, `-u Oracle`); the playground is emptied
before each run (record, logfile, bones, saves). The patch makes
`sys_random_seed` (libnhmain.c) return a splitmix64 stream that starts at the
seed: `init_random` of both generators takes the first two numbers, and each
`reseed_random` (mklev.c:1579, 1591, do.c:1709) the next, so C still reseeds as it
does and the game is the same. `has_strong_rngseed` stays as `/dev/random`
leaves it. `getnow` (calendar.c) returns `NH_ORACLE_NOW`. Lua's `math.random` is
NetHack's `nh.random` (dat/nhlib.lua:5), so it uses the same generator. A seed made
from the trace's name does not depend on the platform or on Python's hash
randomisation. `coverage.sh` records with the same seeds, so its table is about the
stored traces. Test: `python3 -m unittest scripts/tests/test_oracle_record.py`.

## Forced themes (O1, X2)

`@themerm` and `@themermfill` set `nh.debug_themerm`. The patched `dat/themerms.lua` of the kit's
copy prints `oracle kit: themed room made` or `oracle kit: themed fill made` when the forced room
or fill ran, and the `themed-*` scenarios `@want` that line: a seed where C found the fill not
eligible in every room (the lamp of `Light source` needs an unlit room) is searched again.

## Plain levels (O1)

`NH_ORACLE_PLAINLEVEL` is set by `record.py` only for a scenario with
`@plainlevel` (the `level-*` family); any other trace runs as before. Around
`mklev` (`oracle_mklev_begin`/`oracle_mklev_end`, hooks in `mklev()`) it:

- empties `svd.dungeons[dnum].themerms` and frees `gl.luathemes[dnum]` with
  `nhl_done`, so `makerooms` finds no themed room and takes C's plain path;
- clears `flags.debug` (wizard mode makes `makelevel` and `mkroom` behave
  differently, e.g. the `SHOPTYPE` and `mkroom` checks) and puts it back after.

No scenario sets `SHOPTYPE`. Reason: the Rust level generator is compared with
C's ordinary level, not with a themed one (themes are a Lua feature of their
own), and in a wizard-mode game C changes what it makes.

C's plain path has a quirk: `create_room` only sets `roomno` in
`level_finalize_topology` (mklev.c:1561), after `makecorridors`, so `finddpos`
(`good_rm_wall_doorpos`, mklev.c:78) finds no door position and the level has
no doors, no corridors and (the vault needs a corridor) no shops or vault.
`level-plain` records exactly that (three seeds). `@plainlevel topologize`
(`NH_ORACLE_PLAINLEVEL=topologize`) is a **named deviation from C**: the hook
`oracle_room_made`, after each successful `create_room(-1,...)` in
`makerooms`, calls `topologize` on the room. Doors, corridors, vaults and shops
then come out (`level-door`, three seeds; seeds 2 and 3 have a shop). Use
`level-plain` for what C does and `level-door` for the corridor and door code.

The state lines O1 added: the `level doors n=<doorindex> x,y ...` line
(`svd.doors`; in the level block and, when it changes, in a turn's diff), `sq`
keys `doormask=`, `edge=`, `horizontal=` (only when nonzero), `level room`
keys `fdoor=`, `orig_rtype=`, `resident=<m_id>`, the `hero` keys `uinvault`,
`tx`, `ty`, `run`, `travel`, `ushops=[..]`, `ushops0=[..]`, and in the `mon`
line the JSON of `epri`, `eshk` and `egd` in full (formats:
`tests/oracle/README.md`).

What C could not stage, and what O1 records instead: the Rust-side shop
check wants twelve shops in a level from `mklev`; with `@plainlevel` there is
none, so each of C's twelve shop types is staged by Lua (`shop-*`, a 5 x 3 room
with `des.region type="X shop"`). `shop-leave` does not leave the shop (the
shopkeeper blocks the door while the hero owes); the robbery is
`shop-teleport`. In `vault-*` the guard's fake corridor is shown, and C itself
prints a `newsym` impossible when the guard goes (finding of C, kept).

## Terrain scenes (O1, M6a)

Two switches and three script commands, all **named deviations from C** where they change the game:

- `@plainlevel fill`: as `topologize` (above), and each room `makerooms` makes also gets what sp_lev.c
  `build_room` gives a Lua room, `needfill = FILL_NORMAL`, so that `fill_ordinary_room` runs `mktrap`,
  `mkfount`, `mksink`, `mkaltar` and `mkgrave` (`level-traps-*`). Without it a plain level has none.
- `@nowizard`: `flags.debug` is cleared at `log on` and restored at `log off` (`oracle_log_on`,
  `oracle_log_off`). In wizard mode C asks about every teleport, lets the hero out of a forbidden one,
  asks two questions at a throne and does not let lava kill. A scene with `@nowizard` can use no
  wizard command (`#wizloadlua`, `^V`, `^G`) in its recorded part.
- `stash` (before `log on`): keep the whole level block of the level the hero is on. At `log on` it is
  written ahead of the current level's block, its `level begin` marked `stash=1`. A scene that changes
  level (`trap-hole-*`, `trap-trapdoor-*`, `trap-level-teleport-*`, `trap-magic-portal-hero`,
  `tele-level`, `fall-*`) stages the destination (level 2), stashes it and goes back with `^V`, so that
  C restores the destination from its level file and makes no level.
- `trapset X Y once N`: sets `once` of the trap at X,Y (`struct trap`); no `des.*` call does, and
  `vault_tele` needs it (`tele-vault-*`).
- `maketrap X Y T`: C's `maketrap(x, y, T)`. `des.trap("vibrating square")` ignores its square
  (sp_lev.c `create_trap` takes the invocation square).

### What the terrain scenes do not stage (M6a)

- A trapped door: `des.door` takes no trapped state, so `b_trapped` on a door is reached only by chance.
- `untrap-box` finds no trap when C's search roll fails; the disarm prompt of a found box trap is not in it.
- `tele-vault-*` set `once` by `trapset`; `trap-vibrating-square-*` place the square by `maketrap`: no
  `des.*` call does either.
- A fall (also through a dug floor) or a chosen level teleport goes to a level staged and visited first, so
  C makes no level in the recorded part; `tele-level-random`, `push-level-teleport`, `throne-kick` and
  `throne-sit-*` can change level by C's own draw, and then C makes it.

## Levels of the dungeon (O1, M6b)

`@nodebug` sets the kit switch `NH_ORACLE_NODEBUG`: `flags.debug` is 0 around `init_dungeons`
and `mklev`, `makemaz` still reads `SPLEVTYPE` and `nh.debug_themerm` still reads `THEMERM` and
`THEMERMFILL` (`@splevtype`, `@themerm`, `@themermfill` set them). `@levels` writes the trace to
`tests/oracle/traces/levels/`. The C side is `orclevel.h`; `levels.py` holds the rest of the
recorder's part, and `gen_levels.py` wrote the scenarios `splev-*`, `rogue-*`, `maze-*`,
`level-real-*`, `themed-*` and `zoo-*`.

The script item `mklv NAME [N]` makes a level as `#wizmakemap` does (`makemap_prepost`, then
`mklev`), at its own place: `NAME` is a special level's proto (the level `N` below it, 0 by
default: `mklv medusa 1`) or a dungeon's name with `_` for spaces and its level (`mklv
The_Gnomish_Mines 1`; `-1` the last). The hero stands off the map. A place the game does not have
(no Big Room) is an error, which `@reseed` turns into the next seed.

## Adding a scenario

A scenario is `scenarios/<name>.lua` and `scenarios/<name>.script`.

The Lua file sets up the level and the hero; the script runs it with
`#wizloadlua`. Start from `door-open.lua`: `nh.debug_flags` (record.py reads
`mongen` and `hunger` from this call for the header), `des.*` for the level,
`u.giveobj(obj.new("blessed potion of gain level"))` for items, `u.uhp = 8`
for hit points.

The script, one line each (`;` starts a comment):

| line | meaning |
|---|---|
| `@role X`, `@race X`, `@gender X`, `@align X` | the character; default Valkyrie, human, female, neutral |
| `@runs N` | record N numbered traces, `<name>-01` …, for a result C rolls |
| `@timeout S` | the driver's watchdog in seconds (default 30) |
| `setup` | `#wizloadlua <name>.lua` |
| `probe` | read the hero's state (`probe.lua` and `^X`). One right before `log on` gives the header; one after `log off` gives the `end-` keys |
| `log on`, `log off` | the recorded part |
| `key X` | one key: a character, `^X`, `\n`, `\e` |
| `keys STR` | one key per character, e.g. `keys 20s` |
| `ext NAME` | an extended command; send `key #` first |
| `line TEXT` | the answer to a `getlin` prompt; `line \s` is one space |
| `yn X` | the answer to a yes/no, `getobj` or direction prompt |
| `yn $` | the last letter the prompt offers, i.e. the item added last (starting kits vary, so letters do); the gold where only `$` is offered |
| `yn-default X` | the answer to every later prompt the script does not answer |
| `pick LETTERS` | the rows to select in the menu C shows next, by the letters tty gives them (`a`-`z`, `A`-`Z` down the selectable rows C leaves unlettered); it must be the line right after the input that brings up the menu. Without it a menu selects nothing |
| `mkmon M X Y F` | call `makemon(&mons[M], X, Y, F)` (M is `-` for NULL; F is hex flags) from the script, with no game command; used by `makemon-all` and `makemon-random`. The trace shows `cmd mkmon ...`, then the draws and the `call makemon` block |
| `makedog` | call `makedog()`: the pet of `@pet` (without `@pet dog` there is none), beside the hero |
| `set KEY V` | (M6c) `tune` (the passtune), `uheard`, `record`, `level` (`u.ulevel` alone), `luck`, `confused`, `deaf` (turns), `sanctum 1` (every altar of the level becomes a high altar: `des.altar` makes one only inside a temple) |
| `set KEY V` | (M7a) `blesscnt` (the prayer's timeout), `angry` (`ugangr`), `alignbase` (-1, 0, 1: converted), `str`, `int`, `wis`, `dex`, `con`, `cha`, `lycn NAME` (a werecreature, `none`), `mh`, `mtimedone` (after `#polyself`). `set forget 1` empties the spell book (a role's starting spells hold the first letters); `set spell NAME N` and `set skill NAME N` take a name with `_` for spaces (`force_bolt`, `attack_spells`) and a memory or a level 1-6. `set age LETTER N` is an object's `age`, before it is lit |
| `identify` | (M6c) identify the whole inventory |
| `jump inv`, `jump X Y` | (M6c) teleport the hero to the vibrating square, or to a square (a monster there is removed, rock becomes floor) |
| `beside portal` | (M6c) put the hero west of the level's magic portal |
| `alone` | (M6c) remove every monster but the angels |
| `crowd NAME` | (M6c) a monster of that species on every air square without one (the bubbles of the Plane of Water) |
| `pickrow TEXT` | like `pick`, but selects the row whose text holds TEXT (the `^V` then `line ?` menu of levels) |
| `mapseen` | make the #overview record of the level anew (`init_mapseen`): a staging file's `des.reset_level` drops it, so #annotate and #overview would say nothing of the level. After `setup` |
| `monset NAME FIELD N` | change every monster of the species NAME (underscore for space): `hp`, `hpmax`, `tame` (1: `tamedog`), `asleep` (`msleeping`), `peaceful`, `traps` (`mtrapseen` bits), `flee` (N turns, 0: until it stops itself). A species no monster has fails the recording. The change shows in the next state lines. `des.monster` has no hit points or tameness |
| `stash`, `trapset X Y once N`, `maketrap X Y T` | see *Terrain scenes* |
| `hungry N` | each pet's `hungrytime` becomes `moves + N` (N may be negative: a hungry pet) |
| `table NAME ARGS` | write a table (see `@table`) |
| `repeat N LINE` | LINE, N times |
| `run NAME` | `#wizloadlua NAME.lua`: a Lua file of the scenarios directory, run at that point (inside the recorded part its draws are logged and its `nh.pline("@probe ...")` lines become `probe` lines) |
| `pick? LETTERS` | like `pick`, but a letter with no row is skipped and a menu that never comes is forgotten (a scroll of identify) |

A script may start with `@key value` lines. Besides the character keys:

| key | meaning |
|---|---|
| `@log start` | log from process start: the driver turns logging on before the first draw (`NH_RNGLOG_ON`), the `step` marks and the whole of `newgame()` are in the trace, and the first `probe` is the header's |
| `@lua NAME` | the Lua file `setup` loads and the header names, when it is not the scenario's own; `-` for none (the real game, no staging) |
| `@nowizard` | no debug mode in the recorded part (*Terrain scenes*) |
| `@endgame` | (M6c) sets `NH_ORACLE_ENDGAME`: the trace gets `level endgame` and `level bubbles` lines |
| `@levels`, `@nodebug`, `@splevtype X`, `@themerm X`, `@themermfill X` | *Levels of the dungeon* above |
| `@keep STEP ...` | keep the draws of these steps of `newgame()` too (`mklev`; `newgame_end` holds every draw after it, so a level made by `^V`) (`level-traps-*`) |
| `@plainlevel [topologize\|fill]` | the scenario's levels are made by C without themed rooms and without debug mode (O1, below): sets `NH_ORACLE_PLAINLEVEL` to `1`, `topologize` or `fill` |
| `@until REGEX` | with `@runs N`: stop at the first run whose trace matches (`startup-valkyrie`: two food rations) |
| `@from N` | number the traces from N and do not delete the files of that name (a lane may pin them; a re-record rolls a new hero). With `@until`, keep `@min` traces (default 1): the first `@min`-1 that do not match, then the first that does |
| `@want REGEX` | the trace must match (the regex is searched with `re.M|re.S`): the scenario's **subject**, which C's chance may leave out. In a `@magic` trace it is searched only before the first "OK, so you don't die.", where the replay ends. Every monster scenario has one (a trace can show what it is about: a message, a state line, a call), and `record.py --check` fails for a stored trace that lacks it (`scripts/tests/test_oracle_record.py` runs it over every stored trace). A run without it is tried again with the next seed. The line must be the subject's alone: one that more than a quarter of the other traces of `scripts/tests/oracle_want_sample.txt` meet fails that test |
| `@retry N` | how many seeds a run may try when the game ran but `@want` did not match (default 12). Any other failure, the watchdog and a `!!` line among them, fails the recording with its reason |
| `@reseed` | a game in which C asks what the script has no answer for (driver exit 3) also takes the next seed (`wish-djinni-*`: some djinn grant a wish) |
| `@seed N` | the seed of the scenario (with `@runs`, run k takes N + 1000 (k-1)); default: 32 bits of the SHA-256 of the trace's name. The trace keeps the seed it used as `# seed:`; each retry takes the next number |
| `@now T` | the clock of the recording, UTC: seconds, or `YYYY-MM-DDTHH:MM`; default `2026-12-13T12:00` (moon phase 1, day, no Friday 13th). The trace keeps it as `# now:` (seconds) |
| `@cap KB` | the trace's size cap (default 200); a longer one is cut |
| `@state` | the state lines of a monster trace (`level`, `sq`, `mon`, `hero`, `vitals`): the whole state at `log on` (with `@log start`: at the mark `makedog`, before the pet is made) and the changes at the next marks. See *Monster state lines* in the traces README |
| `@turns` | `@state`, and the changed lines each time C is about to take the hero's next command (`moveloop_core`, before `rhack(0)`, allmain.c:536): they follow everything the last command caused. Such a scenario presses single keys, no counts |
| `@calls f g ...` | `@state`, and a record around each call of the named C functions: changed lines, `call`, the draws and messages of the call, changed lines, `ret`. Functions: `mfndpos set_apparxy m_move postmov dog_move m_dowear mon_wield_item mpickstuff onscary makemon newcham mon_arrive u_collide_m mnexto`, and (O7, `orcattack.h`) `mattacku hitmu mattackm mdamagem mhitm_knockback dobuzz zhitm zhitu explode m_throw thitu ohitmon steal doseduce castmu find_defensive use_defensive find_offensive use_offensive find_misc use_misc tactics cutworm worm_move erode_obj destroy_items resist`, and (O8) `gulpmu gazemu gulpmm gazemm expels passive passivemm passiveum buzzmu msummon demon_talk summonmu were_change new_were were_summon strategy intervene resurrect worm_nomove` (the patch also makes `hitmu`, `mdamagem`, `zhitu`, `gulpmu`, `gulpmm`, `gazemm`, `passivemm`, `passiveum`, `summonmu` and `strategy`, which are `staticfn`, extern as `<name>_real`; `worm.c` gets `oracle_wtail`). Calls before the first state is written (the level's own creation at startup) are not recorded |
| `@pet dog\|cat\|none` | the starting pet (option `pettype`); default `none` |
| `@magic` | (M7a) sets `NH_ORACLE_MAGIC`: the hero's line also tells `spells` (`[otyp,level,memory]` by letter), `skills` (`[skill,level,max,advance]`), `weaponslots`, `skillsadvanced`, the form (`mh`, `mhmax`, `mtimedone`, `macurr`, `mamax`, `amax`, `uhpinc`, `ueninc`, `ulevelmax`), `uspellprot`, `usptime`, `uspmtime`, `ugifts` and (from B1 on) `lastinvnr`. A trace without them is read as before. The replay of each such trace is held by `tests/oracle/magic/<card>.tsv` (`tests/all/oracle_magic.rs`, which says how to write them anew) |
| `@table mhitm` | no trace: write `tests/oracle/mhitm/mhitm.rows` (every `mhitm_ad_*` handler, three branches, with and without a cloak of protection, resisting and not: `orcattack.h`). See *Attacks* in the traces README |
| `@table grammar` | no trace: write `tests/oracle/grammar/cases.jsonl` from the `@probe g` lines |

A Lua file may say `--@include NAME` on a line of its own: `record.py` pastes
`scenarios/lib/NAME.lua` there, because the wizard-mode sandbox has no
`dofile`. `objfields` has the dump helpers (`objline`, `contents`); `wishsnap` the pack and
floor snapshot that `wish-forms.lua` saves and `wish-dump.lua` reads with
`nh.variable` (the patch gives `nh.variable` room on its stack: without it the
29th call failed);
`grammar_words` is generated from the C source.

For a startup trace there is no setup: `@log start`, `@lua -`, then `probe`,
`run startup-dump` and `key \` (the discoveries menu). For a dump
(`mksobj-all`), `setup`, one `key s` (see Moves in the traces README), `probe`,
`log on`, `run <name>-dump`, `log off`, `probe`.

Then run `record.py <name>` and read the trace. A wrong answer makes C ask
again; when the script runs out the driver stops, so the trace ends on an
`ask`.

Things that do not work the obvious way in 5.0:

- With `mongen = false`, `makemon()` makes nothing, so `des.monster` places no
  monster. Use `key ^G` and `line jackal`: `#wizgenesis` lifts the flag for
  its own call, and C puts the monster next to the hero.
- `des.stair("up")` cannot make the up stairs of level 1. Use
  `des.levregion({ ..., type = "branch" })`; the hero cannot be placed on
  them, so the script steps onto them.
- `mongen = false` also stops `makemon()` for a named species, so a hatching egg or a reviving corpse makes nothing. Use `mongen = true` with `des.level_flags("noflip", "nomongen")` (no random generation; see `f73-zombify.lua`). Keep the words `mongen = false` out of the Lua file's comments: `record.py` reads the header from the text.
- `yn` takes one character; for ESC at a `yn`-style prompt put a raw ESC byte after `yn ` (`f71-adjust-cancel.script`).
- `s` and `.` refuse next to a monster; use the `m` prefix.
- Debug mode asks `Die?`, `Dump core?` and `Save bones?`; scripts answer them
  (`n` to `Dump core?`, which otherwise aborts).

## Scenarios recorded

All scenarios on the M2 card recorded; none failed. Endings work because the
driver flushes every line and notes `=== game exit` when C ends the process.
What could not be done as asked, and what the kit does instead:

- The high-score list: debug mode prints `Since you were in wizard mode, the
  score list will not be checked.` instead, and `#wizloadlua` needs debug
  mode.
- Attributes cannot be set from Lua: they are random per run and read back
  into the header.
- Hit points and power cannot be set by stock Lua: the patch allows it
  (`rest-*`, `die-jackal-dywypi`).
- `quaff-restore-ability`: the loss comes from an uncursed potion of
  sickness quaffed before recording.
- `rest-long`: 900 nutrition reaches Hungry after 750 turns, not 1,000, and C
  stops the count there; recorded with `mongen` off (orchestrator's change).

## Runs that hang or crash

`record.py` refuses a driver that exits non-zero. For a wish (or any input)
that is expected to hang or crash C, `stops.py <name>` runs
`tests/oracle/stops/<name>.script` with the driver's watchdog set to its
`@timeout` and a SIGKILL by PID ten seconds later, and writes
`tests/oracle/stops/<name>.log`; `stops.py --check` repeats every run and
compares the exit class with each script's `; expect:` line. It does not
change the stack size. See [tests/oracle](../../tests/oracle/README.md).

## Coverage of the C functions (O5, part 2)

`scripts/oracle/coverage.sh [scenario...]` tells which lines of the C functions of M6a's
cards the scenarios reach. A local tool, not a CI step; macOS, needs Xcode's `llvm-cov`.

- It builds a second copy of the kit with `-fprofile-instr-generate -fcoverage-mapping`
  (`ORACLE_COVERAGE=1 build.sh`) in `$NETHACKED_ORACLE/cov` (default `~/.cache/nethacked-oracle/cov`),
  runs the scenarios there (default: every `walk-`, `makemon-`, `startup-pet-`, `items-`, `sleep-`,
  `flee-`, `shape-`, `death-`, `pet-`, `sight-` scenario, `names` and `mondata`), merges the counters and
  writes `tests/oracle/coverage.tsv`.
- `record.py` writes under `$NETHACKED_OUT` when it is set (`cov/out` here), so a coverage run never
  changes a stored trace. A scenario has a fixed seed and clock (see *The same game twice*), so the run
  of `coverage.sh` is the stored trace, and the table is about the stored traces and not about a sample:
  `record.py` deletes the counter files of an attempt whose `@want` missed, so only the attempt that is stored is merged.
- Only the recorded part counts: the driver (built with `-DORACLE_COVERAGE`) resets the counters at `log on`
  and writes them at `log off` (what runs later, the probe and the end of the game, goes to a `.dead` file
  nobody merges). A scenario with no `log on` (`@log start`, tables) counts from the start of the process.
- The counters are written when the driver exits (`exit(0)` at the end of a script, also when the hero
  dies); a driver killed by the watchdog (`_exit(4)`) writes none, and the tool says so.
- `coverage.tsv`: card, milestone (a run replaces the rows of its own, `M6a`, and keeps the others), function, file, executable lines, lines reached, the ranges not reached.
  The functions are those on the `**Ports**` lines of
  `docs/superpowers/plans/2026-12-22-m6a-terrain.md` (read with `scripts/plan/engine_map.py`), their
  ranges those of `data/nethack-5.0/logic-index.json`. The counters are of the patched copy;
  `coverage.py` maps each line to the real tree `NetHack-5.0.0` by a diff of the two files.

## The character and the hero's state (M7b)

`@role`, `@race`, `@gender`, `@align` take any value C's options take. `random`
leaves the part to C's `role_init`. `ask` leaves the option out, and the driver
then calls C's own choice (`genl_player_setup`), which the shim alone never
does: answer "Shall I pick ...?" with `yn` and the menus with `pick`, `pick?`
or `pickrow`. With `random` or `ask` the header names the character C gave her
(the driver's `=== chosen` line). Use `@log start` for these.

More `set` items: `set hunger N`, `set fuel LETTER N` (a lamp's or candle's
light left), `set rot LETTER N` (a corpse N turns old), `set artifact LETTER
NAME_WITH_UNDERSCORES`, `set genocided KIND_WITH_UNDERSCORES`,
`set hallu|blind|sick|vomiting N`, `set glib N`, `set confused N`, `set hatch L N` (the egg in slot L hatches in N turns).

## Forms, steeds and tools (M7c)

`orcforms.h` adds these `set` items (values with `_` for spaces):

- `set form NAME`: `polymon` into that kind (before `log on`); fails if she does not become it.
- `set saddle NAME`, `set ride NAME`: the nearest monster of the kind is tamed and saddled; `ride` also mounts it (`mount_steed` with force). A further word (`set saddle NAME 1`) curses the saddle.
- `set figtimer N`: each carried figurine comes to life in N turns (`FIG_TRANSFORM`), for the curse's timer is thousands of turns long.
  Mounting by hand is `ext ride`; a scene that mounts is `@nowizard`.
- `set leash L NAME`: the leash in slot L is on the nearest monster of the kind.
- `set punished 1` (C's `punish`), `set wounded N` (legs), `set stunned N`, `set stoned N`, `set fumbling N`,
  `set ucreamed N`, `set trapped TYPE N` (`TT_*`), `set ugallop N`.
- `set skill riding N`, `set skill whip N`, `set skill polearms N` work as any skill (M7a).

`monset` also takes `frozen`, `stun`, `conf`, `blind`, `can` and `trapped`.

`@forms` sets `NH_ORACLE_FORMS`: the hero's line also tells `unweapon`, `ucreamed`, `ugallop`, `hitmon` (`polearm.hitmon`),
`snickersnee_turn`, `trapinfo`, `hero_seq`, `stethoscope_seq`, `bcrestriction`, `leader_m_id`, `leader_is_dead`, `got_thanks`,
`qcompleted`, and a leash or a saddle tells `leashmon`. `bcrestriction` is a static of ball.c: the patch adds
`oracle_bcrestriction` at its end.
