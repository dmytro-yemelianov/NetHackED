# C oracle traces

`traces/*.trace` are recordings of C NetHack 5.0 (libnh, patched to log its
RNG) playing short scripted scenarios. CI never builds or runs C: Rust tests
read these files. The kit that records them, and how to add a scenario, is in
[scripts/oracle](../../scripts/oracle/README.md).

## Trace format

UTF-8 text, one record per line. Header lines first, then the body.

### Header

Lines `# <key>: <value>`, always in this order:

| key | value |
|---|---|
| `scenario` | trace name, e.g. `door-open-03` |
| `role` `race` `gender` `align` | as given to C's options, e.g. `Valkyrie` `human` `female` `neutral` |
| `St` `Dx` `Co` `In` `Wi` `Ch` | current attributes as `^X` prints them; `St` may read `18/02` or `18/**` |
| `hp` `hpmax` `pw` `pwmax` | `u.uhp`, `u.uhpmax`, `u.uen`, `u.uenmax` |
| `xl` `exp` | `u.ulevel`, `u.uexp` |
| `dlvl` | `depth(&u.uz)` |
| `nutrition` | `u.uhunger` |
| `moves` | `svm.moves` at the first recorded command |
| `luck` | `Luck` (`u.uluck + u.moreluck`), as `^X` prints it in debug mode |
| `encumbrance` | `near_capacity()` as a name: `Unencumbered`, `Burdened`, `Stressed`, `Strained`, `Overtaxed`, `Overloaded` |
| `setup` | the scenario's Lua file, e.g. `door-open.lua` |
| `debug_flags` | `mongen=<on\|off> hunger=<on\|off>`, as the Lua file sets them |
| `seed` `now` | (O6, after `debug_flags`; old traces have none) the seed given to both generators and the clock of the recording in seconds; a recording with them again is the same bytes (scripts/oracle/README.md) |

The state keys (`St` to `encumbrance`) are read right before the first
recorded command; no game time passes in between. In a startup trace (`setup:
none`, `debug_flags` both on) logging starts at process start, so the keys are
read at the first prompt, after the recording began. Then, optionally:

- `end-<key>` for each state key: the state after the last recorded command.
  Endings have none, because C ends the process.
- `truncated: ...` when the trace was cut to its first 200 KB (none is now).

### Body

In the order C produced them:

- `rng <fn>(<args>)=<result> @<caller> <file>:<line>`: one line per outer
  call of the core RNG functions `rn2 rnl rnd rne rnz d`, with the C function
  and source line that called it. `<args>` is one integer, or `n,x` for `d`.
  Draws a wrapper makes inside itself (`rnl` calls `rn2`) are not listed. A
  raw draw outside every wrapper would read `rng RND(<x>)=<r> @? ?:0`; no
  trace has one. The display RNG is not logged.
- `msg <text>`: a message.
- `ask <text>`: a prompt, exactly as the game passes it to the window port:
  yes/no questions, `getobj` (`What do you want to drink? [e or ?*]`),
  `getdir` (`In what direction?`) and `getlin` prompts, and the prompt line of
  a menu (`What would you like to identify first?`), logged when C ends the
  menu, after its `menu` lines. The tty suffix
  ` [yn] (n)` is not part of it.
- `menu <text>`: a menu entry (inventory lists), without its selector letter.
- `win <text>`: a line of a text window: tombstone, the DYWYPI attribute and
  conduct lists, the end-of-game summary, the score-list line.
- `cmd <input>`: what the script sent: `cmd key <k>` (one key; `^X` is a
  control key, `\n`, `\e`), `cmd ext <name>` (the extended command after
  `#`), `cmd line <text>` (a `getlin` answer), `cmd yn <c>` (the answer to the
  `ask` before it, also when the driver used the prompt's default),
  `cmd pick <letters>` (the rows picked in the menu just listed, by the
  letters tty shows: a row C gives no letter of its own gets the next of
  `a`-`z`, `A`-`Z` if it is selectable, as `tty_end_menu` assigns them on a
  page that holds the whole menu; headings and other rows get none). A menu
  with no `cmd pick` after it picked nothing.

- `step <name> ident=<n>` (M4): C is about to run that step of `newgame()`;
  `<n>` is `svc.context.ident` at that moment (the next object id, 2 at the
  start). Only the startup traces have them. The ten marks, in order, are
  `init_objects`, `role_init`, `init_dungeons`, `init_artifacts`,
  `u_init_misc`, `mklev`, `makedog`, `u_init_inventory_attrs`,
  `u_init_skills_discoveries` (allmain.c:783-824) and `newgame_end`, which
  follows the call of `u_init_skills_discoveries` (the kit's patch, O4b).
  The step `u_init_skills_discoveries` draws nothing in C; what comes after
  `newgame_end` is `moveloop_preamble` (`rnd(9000)`, `rnd(30)`) and the load
  of the kit's own Lua file (two `nhl_rn2` draws), which `newgame_end` keeps as
  `draws 4`. **Old startup traces** (`startup-valkyrie-01`, `-02`,
  `startup-wizard-01` to `-03`) have only the first nine marks, so these four
  draws are listed as `rng` lines after `step u_init_skills_discoveries`: they
  are not that step's: `rnd(9000) @moveloop_preamble allmain.c:72`,
  `rnd(30) @moveloop_preamble allmain.c:79` and two `rn2 @nhl_rn2 nhlua.c:930`.
  A replay of an old trace drops draws whose caller is `moveloop_preamble` or
  `nhl_rn2`.
- `draws <n>` (M4): follows a `step` the trace does not keep: the number of
  core RNG draws C made in it. The draws of `init_objects`,
  `u_init_inventory_attrs` and `u_init_skills_discoveries` are kept as `rng`
  lines; every other step keeps this one line (`mklev` alone is thousands).
  Messages in such a step are kept after it.
- `probe <text>` (M4): a line the kit's Lua printed with `nh.pline`, as
  `<tag> key=value ...`; a value in double quotes may hold spaces. Startup
  traces have `type <otyp> name=... descr=... color material name_known
  encountered uname tough prob` for every object type (C's Lua `obj.class`,
  nhlobj.c:171-235) and `pack invlet=... owornmask=... name=... o_id otyp owt
  quan spe cursed blessed known dknown bknown rknown tknown cknown lknown
  oeroded oeroded2 oerodeproof greased ...` for each pack object (`totable`,
  nhlobj.c:249-320). The `mksobj-all`, `mkobj-random` and `mkbox-contents`
  traces have `obj`, `box` and `  in` lines, and the **new** startup traces
  (`startup-valkyrie-03`, `-04`, `startup-wizard-04` to `-06`) have sparse
  `pack` lines. A sparse line leaves out a field that is 0, except `o_id`,
  `otyp`, `quan` and `spe`: a missing field is 0 (`corpsenm=-1` and `age=1`
  are printed). The old startup traces' `pack` lines are **cut**, see below.
  A `probe mismatch`
  or `probe none` line would say that an id made another type or nothing
  (none does). `wish-forms` has `wish pack|floor invlet=... name=... ...`
  after each wish: the object that received it (O4b: before, the one with the
  highest `o_id`, which was the wrong one when the wish merged into a stack),
  with fields the inventory line does not describe. When the wish merged into
  a stack, `merged=<n>` follows `invlet` (n is the quantity added; the fields
  are those of the whole stack, which keeps the older `o_id`). When nothing
  new came (`nothing`), the line is `probe wish none`.

- State lines (M5a, O5): `level sq mon mongone hero vitals call poss ret`.
  The parser keeps each as `TraceEvent::State { tag, text }`, the text being
  everything after the tag. Their format is under *Monster state lines*
  below; old traces have none.

Text may be empty (a bare `msg` or `win`). Trailing spaces are stripped.

Every turn ends with C's per-turn draws, for example
`rn2(70) @maybe_generate_rnd_mon allmain.c:166` (drawn even with mongen off)
and `@moveloop_core allmain.c:360`. With hunger on, `rn2(20) @gethungry` too.

### Debug-mode lines

The kit runs C in debug (wizard) mode, which `#wizloadlua` needs. That adds
lines a normal game does not have; a replay skips them:

- `ask Die?` (die-jackal-dywypi), `ask Dump core?` (quit-dywypi) and
  `ask Save bones?` (die-jackal-dywypi; answered `y`, as a normal game saves
  bones without asking, so the bones draws are real).
- `win Since you were in wizard mode, the score list will not be checked.`
  stands where the high-score list would be.
- The hero is named `wizard` (tombstone, `Farvel wizard the Valkyrie...`).
- `cmd key ^X` and the `menu` lines after it (`wear-plate`,
  `ring-protection-ac`): the debug-mode `^X` window, recorded for its
  `Your armor class is N.` line. A normal game's `^X` has fewer lines.
- `ask Advance skills without practice?` (`enhance`, answered `n` both
  times), and the debug-mode `#enhance` rows, which show `practice(needed)`
  where a normal game shows `[Skill]`.
- `#wizgenesis` (`^G`) makes the monsters of the M3 weapon scenarios and of
  `cloak-mr-touch`; it is never inside the recorded part.

## Scenarios

Each scenario's level is a lit, solid-fill floor with no stairs and no
monsters; the hero stands at (10,5). Attributes are random in each C run, so
a replay takes them from the header. The inventory is the role's random
starting kit plus the scenario's items (the Valkyrie kit has an oil lamp in
1 run of 6, so the added items are `e` or `f`; the Knight, Ranger and Rogue
kits used here have fixed letters, the Rogue's blindfold aside).

Exceptions, all M3:

- *Corridor*: after the level is made, every square but row 5 from x=10 to
  x=30 is turned to stone (`enhance`: x=10 to 12), so a monster that
  `#wizgenesis` puts next to the hero stands at (11,5), and further ones
  fill the corridor eastward.
- `ring-levitation` puts down stairs under the hero.
- Rings, amulets and magic cloaks have the look C shuffles at game start, so
  messages name them by it (`f - a granite ring (on right hand).`); weapons
  and plain armor do not.

| trace | bytes | what is recorded |
|---|---|---|
| `die-jackal-dywypi` | 5,242 | hero at 2 HP searches (`m` `s`) next to a jackal until it kills her; `y` to every question; tombstone and summary |
| `quit-dywypi` | 2,880 | `#quit`, `y`; `n` to `Dump core?`; `y` to every DYWYPI question |
| `escape-dl1` | 2,843 | `<` on the up stairs of level 1, `y`; DYWYPI. Unrecorded: one step east onto the stairs (`moves: 2`) |
| `door-open-01` … `-13` | 785–831 | `o` `l` at a closed, unlocked door at (11,5); 12 open, 1 resists (`-07`) |
| `levelchange-valkyrie` | 3,026 | `#levelchange` to 14, then to 1 |
| `levelchange-wizard` | 3,079 | the same for a human male Wizard |
| `quaff-gain-level-blessed` | 977 | quaff a blessed potion of gain level |
| `quaff-gain-level-uncursed` | 943 | quaff an uncursed one |
| `quaff-gain-level-cursed-dl2` | 904 | quaff a cursed one on level 2; she rises to level 1 (a bare level) |
| `quaff-gain-ability-blessed` | 968 | quaff a blessed potion of gain ability |
| `quaff-restore-ability` | 898 | quaff an uncursed potion of restore ability after an unrecorded uncursed potion of sickness cost her 3–6 points of one attribute (see the header) |
| `eat-wraith` | 1,085 | eat a fresh wraith corpse |
| `rest-xl1` | 3,528 | `20s` at half HP and 0 Pw, level 1 |
| `rest-xl14` | 3,248 | the same at level 14 (raised by an unrecorded `#levelchange`) |
| `rest-burdened` | 4,197 | the same at level 1 carrying two heavy iron balls (Burdened) |
| `rest-long` | 105,560 | counts of `100s` from 900 nutrition, hunger on, mongen off, until C stops the eighth count at `You are beginning to feel hungry.` (750 turns) |

`hunger` is off and `mongen` is off in every scenario except `rest-long`
(hunger on) and `ring-regeneration-rest` (hunger on).

### M3: equipment

Recorded for the M3 slices that port the code; the slice in the last column
replays it. A human female Valkyrie unless the row names another role.

| trace | bytes | what is recorded | slice |
|---|---|---|---|
| `wear-plate` | 3,132 | `W` an uncursed +0 plate mail (5-turn delay, `You finish your dressing maneuver.`), `^X` (armor class -1), `T` it (5 turns, `You finish taking off your mail.`) | S2, S3 |
| `wear-cursed` | 878 | `W` a cursed +0 orcish helm (1 turn), `T` it: `You can't.  It is cursed.` | S3 |
| `ring-regeneration-rest` | 10,569 | at half HP, hunger on: `P` an uncursed ring of regeneration (right hand), `60s`, which C stops at `You are in full health.`, then `60s` more (68 turns; nutrition 900 to 800) | S4, S5 |
| `ring-levitation` | 1,171 | on the down stairs: `P` an uncursed ring of levitation (`You start to float in the air!`), `>` (`You are floating high above the stairs.`), `R` (`You float gently to the stairs.`) | S4, S5 |
| `amulet-strangulation` | 6,094 | `P` an uncursed amulet of strangulation, then `m` `s` until `You suffocate.` (5 turns); `y` to `Die?` and to every DYWYPI question | S4, S5 |
| `ring-protection-ac` | 3,552 | `^X` (armor class 6), `P` an uncursed +2 ring of protection (right hand), `^X` (armor class 4) | S2, S4 |
| `wield-cursed` | 917 | Knight: `w` `i`, a cursed +0 long sword (`The long sword welds itself to your dominant right hand!`), then `w` `-` (`Your long sword is welded to your hand!`) | K2 |
| `swap-and-twoweapon-01` … `-03` | 2,315–2,423 | corridor; unrecorded: `T` (her shield) and a hostile straw golem (20 HP, fixed) at (11,5). `x` (dagger and spear swap), `X` (`You begin two-weapon combat.`), `F` `l`: one two-weapon attack; the golem hits back | K2 |
| `throw-daggers-01` … `-03` | 1,082–1,342 | Rogue (chaotic), corridor, a hostile straw golem at (11,5): `t` `b` `l`, her daggers; volleys of 1, 2, 1 | K3 |
| `fire-arrows-01` … `-03` | 995–1,384 | Ranger, corridor, a hostile straw golem at (11,5); unrecorded `x` readies her bow: `f` `l`, her quivered +2 arrows; volleys of 1, 2, 2 | K3 |
| `throw-up-01` … `-03` | 1,101–1,109 | `t` an uncursed +0 dagger, `<`: it falls back on her head, then hits the floor | K3 |
| `enhance` | 26,988 | Ranger raised to level 14 (unrecorded `#levelchange`), 500 HP, corridor of 3 squares; unrecorded: `T` (her cloak of displacement), `w` an uncursed +0 spear (unskilled) and two hostile stone golems (100 HP each, fixed). 40 × `F` `l`, which give `You feel more confident in your weapon skills.`, then `#enhance`, `n`, the menu (spear `Unskilled 23(20)`, the one selectable row), `pick a`: `You are now more skilled in spear.`; a second `#enhance`, `n` lists spear `Basic 23(80)` and picks nothing | K1 |
| `cloak-mr-touch` | 16,586 | 2,000 HP, corridor; unrecorded: `W` an uncursed +0 cloak of magic resistance and `#wizgenesis` Death at (11,5) (`y` to `Creating doppelganger instead; force Death?`). 20 turns of `m` `s`: 38 touches; the 5 that roll `rn2(20)` 17–19, the touch of death without magic resistance, give `You feel your life force draining away...` | S5 |

What C or the kit cannot stage in wizard mode:

- `cloak-mr-touch`: a lich's touch-of-death spell. Monsters pick spells at
  random and C refuses the spell half the time against magic resistance, so
  wizard mode cannot make one cast it; Death's touch (`mhitm_ad_deth`) is
  recorded instead.

Staging notes: a script picks menu rows with the line `pick <letters>`
(`pick a`, or `pick ac` where C lets her pick several), which must follow
the input that brings up the menu, here `yn n` in `enhance`; the trace
records it as `cmd pick <letters>`. A pick of a letter no row has, or in a
menu that takes none, stops the driver. The wield prompt starts with `- `
(bare hands), so the driver's `yn $` finds no letter there; `wield-cursed` names `i`. C refuses a
bare `s` while she is strangled (`Searching doesn't feel like a good idea
right now.`), so `amulet-strangulation` uses `m` `s`. Turning squares to
stone before `des.finalize_level()` breaks stair placement
(`Couldn't place lregion type 6!`), so the corridor scenarios do it after.

## Monster state lines (M5a, O5)

A trace made with `@state`, `@turns` or `@calls` (see
[scripts/oracle](../../scripts/oracle/README.md)) holds the state of the level,
the monsters and the hero besides the messages and draws. Eight kinds of line
(`level sq mon mongone hero vitals`, and the `call poss ret` of a recorded
call) are body lines like the others; the parser keeps each as
`TraceEvent::State { tag, text }`. Old traces have none. `scripts/oracle/
stateline.py` is a reference parser; `record.py --check` runs it over every
state line.

**Grammar.** A line is `tag`, then words and `key=value` fields separated by
single spaces. A value is an integer (decimal, or `0x` hexadecimal where it is
a set of bits), a JSON string, or compact JSON (an array or object without
spaces outside strings). A word is a number or a name that follows the tag.
**A field written for a monster, object or the hero that is absent is 0**,
except where the field is listed below as always present. Everything C keeps in
numbers stays a number: species are `mons[]` indexes (`PM_`), objects are
`otyp`s, properties are the `prop_types` of `include/prop.h`, flags are C's
bits. Squares are `x,y` in a word or field, `[x,y]` inside JSON.

**Order and meaning.** Lines state, they never ask for an action. The loader
applies them in order, each as *partial lines* below says. A `level begin` line starts a level: everything known
about squares, traps, engravings, objects and monsters is dropped (the hero and
`vitals` stay, and are written again); the lines up to the next line of another
kind complete the block. A recording writes a block when it starts (`log on`;
for `@log start` at the mark `makedog`, before the pet is made) and each time
the hero arrives on another level. Afterwards only changes are written, before
the first line of each command (`@turns`), and around each recorded call
(`@calls`): `sq` for a square whose terrain, light, flags, trap, engraving or
pile differs, `mongone <m_id>` for a monster that left `fmon` (dead monsters
stay until C frees them), `mon` for a monster whose line differs (or is new),
`hero`, `vitals`. In a `startup` trace the changes are written at each mark of
`newgame()` after `makedog`. `seenv` changes are not written.

**Partial lines.** The first `sq`, `mon` or `hero` line of a square, monster or
hero in a block lists every field. A later one lists only the fields whose
value changed since the last line of that square, monster or hero (so a
monster whose `movement` changes costs one field, not its pack); a loader
merges it into what it has. A field that went back to its zero is written
with the zero of its kind: `0`, `""`, `[]` or `{}` (`pile=[]`, `trap={}`,
`mw=0`, `minvent=[]`). A list or an object (`pack`, `props`, `minvent`,
`track`, `pile`) is always replaced as a whole. `mon` lines of a monster on
no level (`offlevel=1`) always list every field. `level begin` forgets all
squares' and monsters' last lines and the hero's: the lines after it are full
again. Example (`makemon`'s company, then the monster seen):
`mon 57 mnum=0 species=0 cham=-1 x=2 y=1 ...` and later `mon 57 meverseen=1`,
and `hero ident=59` when only the id counter moved.

**`level begin`**: `level begin dnum= dlevel= depth= ledger= cols=80 rows=21
nroom= flags={...}`. The flags are `svl.level.flags` (`noteleport hardfloor
nommap shortsighted has_temple has_shop has_vault has_zoo has_court has_morgue
has_beehive has_barracks has_swamp has_town sokoban_rules is_maze_lev
is_cavernous_lev arboreal rndmongen deathdrops graveyard noautosearch
fumaroles stormy temperature nfountains nsinks`) and `debug_mongen`
(`iflags.debug_mongen`: when 1 `makemon` makes nothing). After the flags comes
`special={rogue water air fire earth astral stronghold knox medusa oracle
valley sanctum wiz1 bigroom juiblex mineend sokoban endgame hell quest mines wtower vtower invocation}`,
one 0/1 for each kind of special level the level is (`oraclestate.h`; `stateline.py` keeps it as one JSON object).

**`level floor`** (O7, F135; old traces have none): `level floor <o_id> ...`, every
object on the floor of the level in the order of `fobj` (the newest placed first,
`place_object`), at the level's start. The `pile=` of a square is that square's own
order. A replay that puts the objects down by `o_id` gets the order wrong for an
object C placed again (a deep one brought up); this line is the order to use.

**`level endgame`** (M6c, `@endgame` only): `level endgame tune= uheard= uopened=
ascended= alignbase=current,original ugangr= ublesscnt= udg_cnt= invpos=x,y
gehennom= pets= conflict=`, at each level's start and after a command that
changed one of them.

**`level bubbles`** (M6c, `@endgame` only, a level with bubbles): `level bubbles
up=N list=[[x,y,dx,dy,w,h,mask...],...]`: `movebubbles`' static `up` and every
bubble in the order of `svb.bbubbles`, the masks one per row of `bm`.

**`level looks`** (O6; old traces have none): `level looks <otyp>:<descr_idx> ...`,
each kind whose `oc_descr_idx` is not its own, in `otyp` order, as `init_objects`
(o_init.c `shuffle_all`, `randomize_gem_colors`) left them. A line with no word
means every kind has its own. The loader gives each kind its own look and then the
listed ones, so a name that depends on a look (`a granite ring`) is the trace's.
The materials, toughness and colors that go with a shuffled look are not written.

**`level row <y>`**: one line per row 0 to 20 with the planes `typ flags bits
seenv roomno`, each the value of squares x=0 to 79 (x=0 is never used). A value
is two characters of the alphabet `0-9A-Za-z+/` (the value as base 64, high digit
first); a value repeated 3 or more times is written once followed by `{n}`
(`20{80}` is 80 squares of 128). `typ` is `levl.typ + 128`; `flags` is C's
whole `flags` field of the square (`doormask`, `wall_info`, `altarmask`,
`W_NONDIGGABLE`...: it means what `typ` makes it mean); `bits` is `horizontal |
lit<<1 | waslit<<2 | edge<<3 | candig<<4`; `seenv` the `seenv` byte; `roomno`
`levl.roomno`.

Example (a lit room, the hero's row, the plane `typ` is 20 for stone, 21 and 2P
for walls and floor):
`level row 5 typ=20{5}212P{11}2120{62} flags=0O{4}080100{11}02080O{61}
bits=000002{3}00{5}06{8}02{61}00 seenv=00{7}083/20{9}00{62} roomno=00{80}`.

**`level room <i> rtype= lx= hx= ly= hy= rlit= irregular= doorct= nsubrooms=`**,
one per room `svr.rooms[i]`. **`level stair x,y up= ladder= to=dnum,dlevel
traversed=`**, one per `gs.stairs` entry.

**`sq <x> <y> typ= flags= lit=`** and, when present, `trap={ttyp,seen,once,
madeby_u,dnum,dlevel,launch:[x,y]}`, `engr={text,type,guardobjects,nowipeout,
time}`, `region={gas,glyph,ttl}` (the visible region on the square, a gas cloud
or not, `visible_region_at`), `pile=[objects]` (the floor pile, top first, as
`svl.level.objects`).
A block writes only the squares that have a trap, an engraving or a pile; the
rows hold the rest. A `sq` line is the whole state of that square apart from
`seenv`, `roomno` and the bits of `bits`. Example:
`sq 12 5 typ=25 flags=0 lit=1 pile=[{"o_id":7,"otyp":340,"quan":1,"spe":0,
"corpsenm":-1,"owt":10}]`.

**Objects** (in `pile`, `minvent`, `pack`, `contents`) are JSON objects. Always
present: `o_id otyp quan spe corpsenm owt`. Others only when not 0: `oartifact
cursed blessed oeroded oeroded2 oerodeproof greased lamplit known dknown bknown
rknown cknown lknown tknown olocked obroken otrapped globby unpaid no_charge
recharged oeaten age usecount owornmask invlet timed nomerge opoisoned`, `oname`
(a string), `contents` (an array of objects, a container's `cobj`). `owornmask`
is C's `W_*` bits (`W_WEP` 0x100); `invlet` the letter's character code.

**`mon <m_id>`**: a monster, in the order of `fmon` for a block. Always
present: `mnum` (`mnum`), `species` (`monsndx(data)`, the current form),
`cham` (`NON_PM` = -1 for most), `x y mux muy mhp mhpmax m_lev movement mtame
mpeaceful malign mcansee mcanmove`, `mtrack=[[x,y]x4]`. Present when not 0: the
fields of `struct monst` (monst.h:96) `mappearance m_ap_type mintrinsics
mextrinsics seen_resistance mspec_used female minvis invis_blkd perminvis mcan
mburied mundetected mspeed permspeed mrevived mcloned mavenge mflee mfleetim
msleeping mblinded mstun mfrozen mconf mtrapped mleashed isshk isminion isgd
ispriest iswiz wormno mtemplit meverseen mspotted mwandexp mgenmklev mstrategy
mtrapseen mlstmv mstate migflags misc_worn_check weapon_check meating`, `mgoal=
[x,y]`, `mw=<o_id>` (the weapon in its hand), `offlevel=1` (see `mon_arrive`),
`minvent=[objects]` (the pack in `minvent` order, each with its `owornmask`).
Of `mextra`: `mgivenname` (string), `mcorpsenm` (written whenever `mextra`
exists), `edog={droptime,dropdist,apport,whistletime,hungrytime,ogoal:[x,y],
abuse,revivals,mhpmax_penalty,killed_by_u}`, and a few fields of `epri`
(`shralign shroom shrpos shrdnum shrdlevel`), `eshk` (`following shk shd
shoptype shoproom billct`) and `emin` (`min_align renegade`). Not recorded:
`egd` (guard), `ebones`, the rest of `eshk` (the bill), `mleashed`'s leash
object, the worm's segments. Example:
`mon 43 mnum=322 species=322 cham=-1 x=10 y=3 mux=8 muy=5 mhp=4 mhpmax=4 m_lev=0
movement=0 mtame=0 mpeaceful=0 malign=0 mcansee=1 mcanmove=1 mtrack=[[0,0],[0,0],
[0,0],[0,0]] female=1`.

**`mongone <m_id>`**: the monster is no longer in `fmon`.

**`hero`**: `x y dnum dlevel hp hpmax ulevel str` (`acurr(A_STR)`) `luck`
(`Luck`) `uluck moreluck align` (`u.ualign.type`) `alignrecord alignabuse uhave`
(bits: amulet 1, bell 2, book 4, menorah 8, quest artifact 16) `moves ident`
(`svc.context.ident`, the next id) `umovement utrap utraptype uswallow ustuck
usteed` (m_ids, 0 for none) `uundetected uinvulnerable umonnum umonster ac
nv_range xray_range uhunger uhs role race` (`urole.mnum`, `urace.mnum`) `gold`,
`props=[[prop,extrinsic,blocked,intrinsic]...]` for every property with any of
the three words not 0 (the numbers are `include/prop.h`'s; `Blind`, `Displaced`,
`Conflict`, `Stealth`, `Protection_from_shape_changers` are read from them with
C's macros in `include/youprop.h`), `track={cnt,pnt,sq:[[x,y]...]}` (the hero's
track, oldest first, `settrack` in track.c) and `pack=[objects]`. The line has
also `ux0 uy0 uz0=<dnum>,<dlevel>` (the position before the last move),
`uinwater ulycn mfemale uexp uen uenmax usleep`, the quest and ending flags
`qexpelled udemigod invoked`, and the game flags `verbose in_mklev
no_of_wizards debug_mongen` (`oraclestate.h`, the `hero` writer). O7 adds
`uswldtim usick_type uhppeak ublessed` (`u.uswldtim`, `u.usick_type`, `u.uhppeak`,
`u.ublessed`; old traces lack them). The timeouts of stoning, sliming and sickness
and every intrinsic a curse takes (`attrcurse`) were in `props` already (the
`intrinsic` word of `Stoned`, `Slimed`, `Sick`, `FIRE_RES`, ...) and are not written twice.

**`vitals <species> born= died= flags=`**: `svm.mvitals[species]` for each
species whose three values differ from the start (0, 0, and `geno &
G_NOCORPSE`) or from what was written last.

**Calls** (`@calls`). Before a call: the changed lines, then `call <function>
<m_id or -> <name=value>...` with the C parameters under their C names (a
species as its number or `-` for a null pointer, flags as `0x` hex, booleans as
0 or 1; the monster the function works on is the word after the name). After it:
the changed lines, `poss` lines for `mfndpos`, then `ret <function> <value>` (a
monster as its m_id, 0 for none; `-` for a void function). Calls nest like
brackets: the outer call owns every draw, message and line up to its own `ret`.
Arguments, by function:
`mfndpos <m_id> flag=` (the squares follow as `poss <x>,<y> info=0x...`, one
per square in the order C gives, value of `ret` is their number),
`set_apparxy <m_id>`, `m_move <m_id> after=`, `postmov <m_id> ptr= omx= omy=
mmoved= seenflgs= can_tunnel= can_unlock= can_open=`, `dog_move <m_id> after=`,
`m_dowear <m_id> creation=`, `mon_wield_item <m_id>`, `mpickstuff <m_id>`,
`onscary <m_id> x= y=` (the monster is the third parameter), `makemon - ptr= x=
y= mmflags=`, `newcham <m_id> mdat= ncflags=`, `mon_arrive <m_id> when=` (the
`mon` line of the arriving monster, marked `offlevel=1`, comes right before
the `call`, because the monster is on no level yet). Example:
```
call makemon - ptr=13 x=0 y=0 mmflags=0x0
rng ...
mon 77 mnum=13 ...
ret makemon 77
```

## Tables (M5a, O5)

Three tables are written by C's own functions, called by the driver (the
script item `table <name> ...`, which runs C code while the game waits for a
key) and not recorded from play. The scenario sets up the level with Lua; the
file starts with the **level block** of that map (`level`, `sq`, `mon`, `hero`,
`vitals` lines as in *Monster state lines*, written by `record.py`'s driver
before the first group). The playground, hero and monsters are those of the
scenario. Each is recorded again by `python3 scripts/oracle/record.py <name>`.

**`mondata/mondata.tsv`** (scenario `mondata`, no level): tab separated, a
header row (`species name` and the 121 predicates in the order of
`scripts/oracle/orcmondata.h`, which is the list of `nethacked_data::mondata`
generated by X0) and one row for each of the 383 species, `species` being the
`mons[]` index. Each cell is the raw value of C's macro on `&mons[species]`:
0 or 1 for a test, a count for `eyecount` and `emits_light`, the masked word
for `infravision`, `infravisible` and `is_covetous` (Rust's `word != 0`).

**`sight/<map>.sight`** (scenarios `sight-room`, `sight-dark`, `sight-maze`: a
lit room of 18 by 7 with a pillar and two doors, a dark room with bending
corridors, a maze of 10 by 5 cells; ten squares each). After the level block,
50 groups: five conditions at each square, `normal`, `blind`
(`HBlinded` set), `pit` (`u.utrap` 5, `TT_PIT`), `lamp` (a lit oil lamp in the
pack) and `boulder` (a boulder on the first free neighbour, east first). A
group is `group <n> at=<x>,<y> cond=<c>`, then (for `boulder`) the `sq` line of
the boulder's square, a `hero` line (whose position, `utrap`, `props` and
`pack` hold the condition), and the rows after C's `vision_recalc(0)`:
`row <y> couldsee=<plane> cansee=<plane> lit=<plane> templit=<plane>`, a plane
being squares x=0 to 79 as `0` and `1` with runs of 3 or more as `c{n}`
(`0{80}`, `001{3}0`). `couldsee` and `cansee` are the macros of vision.h; `lit`
is `levl[x][y].lit`; `templit` is `TEMP_LIT` in `viz_array` (the lamp's
light). A row with no bit set in any plane is left out. A group does not
change the level: the loader applies a group's lines to a copy of the block.
Example: `group 3 at=7,4 cond=lamp`.

**`names/names.names`** (scenario `names`: a lit room where the hero stands at
(8,5), a dark room behind a wall). The driver stages ten monsters (`seen`,
`unseen` in the dark room, `named` "Fang", `invisible`, `saddled` pony,
`tame` little dog, `peaceful` gnome, `unique` Medusa, `disguised_object`
a giant mimic with `m_ap_type` `M_AP_OBJECT` posing as a boulder,
`disguised_monster` one posing as a jackal), so the level block already has
them. A group is `group <label> mon=<m_id>`, then `hero` and `mon` lines, then
rows `name <m_id> x_monnam article=<0-3> adjective="<big|"">" suppress=0x<mask>
called=<0|1> text="..."` for every article (`ARTICLE_NONE` to `ARTICLE_YOUR`,
hack.h:1010), with and without the adjective `big`, for each mask the wrappers
of do_name.c use (`0`, `SUPPRESS_SADDLE`, `SUPPRESS_IT`, both, `AUGMENT_IT`,
`AUGMENT_IT|SUPPRESS_SADDLE`, `SUPPRESS_NAME`, `EXACT_NAME`) and `called` 0
and 1; then one row per wrapper: `name <m_id> wrapper=<name> text="..."` for
`l_monnam mon_nam Monnam noit_mon_nam noit_Monnam some_mon_nam Some_Monnam
noname_monnam` (with `article=0..3`), `m_monnam y_monnam YMonnam Adjmonnam`
(adjective `big`), `a_monnam Amonnam distant_monnam` (`article=0`, `1`). The
text is what C returns, a capital letter included. Example: `name 53 wrapper=
a_monnam text="a saddled pony"`.

### Monster traces (M5a, O5)

| Trace | Covers | Calls recorded |
|---|---|---|
| `walk-room`, `walk-corridor`, `walk-doors`, `walk-unseen` | hostiles in a room, a bending dark corridor, behind four sorts of door; the hero invisible, then displaced | mfndpos set_apparxy m_move postmov onscary |
| `makemon-all` | `makemon` for each of the 383 species, company included, on a grid | makemon m_dowear mon_wield_item |
| `makemon-random` | 300 calls `makemon(NULL,0,0,0)` on a level without `nomongen` | the same |
| `startup-pet-dog-0N`, `startup-pet-cat-0N` | the start with `makedog`, three seeds each | none |
| `items-wear`, `items-wield`, `items-pickup`, `items-eat` | a hill orc and a dwarf on armor, weapons, gems; a dog on food | mpickstuff m_dowear mon_wield_item (dog_move for eat) |
| `sleep-room`, `sleep-noise`, `flee-scare`, `flee-elbereth` | sleepers, waiters, a whistle, a scare monster scroll, Elbereth | m_move set_apparxy postmov onscary mfndpos |
| `shape-chameleon`, `shape-vampire` | 200 turns each | newcham |
| `death-belongings`, `death-lifesaving`, `death-growup` | kills with a pack, a monster with life saving, a pet that kills newts | m_dowear mon_wield_item mpickstuff dog_move |
| `pet-dog`, `pet-starve`, `pet-abuse`, `pet-stairs` | a dog for 300 turns with food and enemies; starvation; hitting it; going down with it (`mon_arrive`) | dog_move mpickstuff mon_arrive |

Part 2 (found by `scripts/oracle/coverage.sh`, see its README section):

| Trace | Covers |
|---|---|
| `walk-boxed`, `walk-gridbug`, `walk-unicorn`, `walk-bat`, `walk-peaceful`, `walk-hider`, `walk-aggress`, `walk-displace`, `walk-pudding`, `walk-lamp`, `walk-hallu` | a monster shut in (`m_move` returns 4, `MMOVE_NOMOVES`, hack.h:1326); grid bugs; unicorns; bats; peacefuls; snakes that walk over objects and hide under them; zombies and a purple worm against others; a displacer beast; puddings that divide; a lit lamp; hallucination |
| `walk-doors-burst`, `-under`, `-key`, `-stuff` | giants burst doors; amorphous ones flow or ooze under a closed door; keys and lock picks; what an amorphous one carries; a vampire as fog |
| `walk-dig-pick`, `-claws`, `-welded`, `walk-phase`, `walk-boulder`, `walk-squeeze` | digging with a pick and a mattock, with claws, with a welded weapon; passing walls; boulders; a tight diagonal gap |
| `walk-water`, `walk-liquid`, `walk-trapped`, `walk-traps-known`, `walk-track`, `walk-ranged` | swimmers and flyers at water and lava, monsters made in a pool or lava; known and unknown traps (`monset ... traps`); a tracker round three corners; archers that keep distance |
| `items-meat-metal`, `-cube`, `-corpse`, `items-eat-mimic`, `items-eat-props` | `meatmetal`, `meatobj`, `meatbox`, `meatcorpse`, `quickmimic`, `mon_givit` |
| `items-wear-mummy`, `-mithril`, `-magic`, `items-wield-giant`, `-silver`, `-throw`, `items-search` | wrapping, mithril, a cursed helm, a cloak over a suit, speed boots, cloaks and amulets with powers; a club, silver refused, a two-hander and a shield, a welded weapon, ranged weapons; monsters that look for magic items |
| `pet-cat`, `pet-wraith`, `pet-crowd`, `pet-left`, `pet-tame` | a kitten with a cursed object in its way; a dog that grows up on wraith corpses; followers (tame and hostile) on the stairs; a tame monster left behind and found again; food thrown at wild ones |
| `death-vampire`, `death-wraith`, `death-corpses`, `flee-weak`, `shape-armor`, `makemon-mimics`, `makemon-ponies` | vampires killed in their other shapes; a dog that grows up by kills and by a corpse; kills that leave or explode; wounded monsters that flee after the hero's hit (uhitm.c:628; C has no flee rule for 1 hit point); chameleons in armor; mimics on objects, furniture and a door; ponies with saddles in a room big enough for all 300 |

### Monster traces, wave 2 (O6)

Each scene states its subject as `@want`; `record.py --check` fails for a
stored trace that lacks it. The scenes were made from the lines of
`coverage.tsv` that no earlier trace reached.

| Trace | Covers | Card |
|---|---|---|
| `pet-swap` | the hero walks into her tame dog and kitten and swaps places (`domove_swap_with_pet`, `dog_move`) | V3, P1 |
| `walk-mimic` | she walks into two mimics that pretend to be boulders and strikes them (`stumble_onto_mimic`, `seemimic`) | V3 |
| `walk-hidden` | a snake hides under a dagger; she walks into it (`hideunder`, `attack_checks`) | V3, V2 |
| `walk-unseen-bump` | an invisible sleeping jackal: "Wait! There's something there you can't see!", search beside it, strike it (`map_invisible`, `mfind0`) | V3 |
| `pet-beg` | tame dog and kitten far beyond weak with hunger, out of sight in line with her (`dog_hunger`, `beg`, `whimper`) | P1 |
| `pet-away-long` | her tame gnome steps onto an unseen trap door and goes down alone; she waits 700 turns and follows; the gnome arrives (`mon_arrive`) after 700 turns away and `mon_catchup_elapsed_time` makes it untame (dog.c:694) | P1 |
| `walk-shrieker` | a shrieker beside her shrieks; sleepers wake (`m_respond_shrieker`, `aggravate`) | T2, V2 |
| `walk-mindflayer` | a peaceful flayer close by, a hostile one far away: the blast (`mind_blast`) | T2 |
| `items-bee-jelly` | killer bees on lumps of royal jelly eat them and grow (`bee_eat_jelly`, `grow_up`) | T2 |
| `walk-leprechaun` | leprechauns with gold, shut in a dark room, flee and teleport and bury gold (`leppie_stash`) | T2 |
| `walk-angry` | she hits a peaceful gnome; the others see it and some get angry (`setmangry`, `peacefuls_respond`) | V2 |
| `death-undead` | eight kinds of zombie and eight of mummy (C's species 239-247 and 187-194), asleep with one hit point each, die, each by the first blow that lands (up to three are struck), and leave what they were (`undead_to_corpse`, `zombie_form`) | D1, D2 |
| `shape-burst` | chameleons and a doppelganger in armor of many kinds change shape; large forms burst it (`mon_break_armor`) | D2 |
| `names-monster` | `C` on a jackal (name, empty name, rename), a jackal named "jackal", the Oracle named "Oracle" (refused), oneself (`do_mgivenname`, `alreadynamed`) | N1 |
| `pet-nowhere` | a closet whose down stairs a sleeping gnome stands on: she falls through a hole with her dog and climbs back up the stairs, and C moves the gnome (`u_collide_m`, `mnexto`, the arrival of followers) | V1 |

Not staged, and why. A follower that finds no room at all (`mon_arrive`,
dog.c:396, `losedogs` `failed_arrivals`): the hero's own square, vacated when
she left, always has room for the monster displaced by her arrival, and a
level that is full of monsters cannot be made from a script without the
monsters leaving with her; `pet-nowhere` records `u_collide_m` and the `mnexto` of the
displaced gnome (its `@want` asserts both). A thrown treat that tames (`tamedog`, P1): `pet-tame`
has it, with its want `more amiable`. Sleepers woken by a noise
(`wake_nearto`): `sleep-noise` has it.

A trace names its subject in `@want` where C's chance may leave it out: the recorder runs again until the trace has it (`death-vampire`: `rises as`, `pet-abuse`: `yelps`, `shape-vampire`: a `newcham` call, ...).

Not recorded: a dog's `edog` after the dog changes level is kept; `egd`, `ebones`, shop bills, worm segments and `migrating_objs` are not in any `mon` line; a vampire in coffin form and a `makemon` on a level with `mongen=false` (C returns NULL).

## M4: identification

Recorded for the M4 tasks that replay them; the last column is the task. The
kit is the one of M2 and M3 with three additions: a trace can start at process
start, with a `step` mark at each step of `newgame()`; Lua dumps print `probe`
lines; and a table (`tests/oracle/grammar/cases.jsonl`) is recorded from C's
grammar functions. The kit runs C in wizard mode, so every trace below was made
in wizard mode; where that shows, the list says so.

| trace | bytes | what is recorded | task |
|---|---|---|---|
| `startup-valkyrie-01`, `-02` | 73,000 | process start to the first prompt (logged from the first draw, with the nine step marks and `init_objects`, `u_init_inventory_attrs` and `u_init_skills_discoveries` kept), then a `probe type` line for each of the 480 object slots, a `probe pack` line for each kit object, and the `\` menu as C prints it (`win` lines: the order of discovery; no Lua call exposes `disco[]`). Recorded until a run had two food rations (`mksobj_init`, mkobj.c:970-972): `-02` | I1, I2, G3 |
| `startup-wizard-01` … `-03` | 77,000 | the same for a human male Wizard: the class-only kit items and their retries | I1, I2, G3 |
| `startup-valkyrie-03`, `-04` | 73,000 | O4b: the same as `-01`, `-02` with the fixes of R11 and R14: sparse `pack` lines (none cut), and a tenth mark `newgame_end` after `u_init_skills_discoveries`. `-04` has two food rations (`owt=40`) | G3, I1, I2 |
| `startup-wizard-04` … `-06` | 75,000 | O4b: the same for a human male Wizard, with the same two fixes | G3, I1, I2 |

**Cut `probe pack` lines (old startup traces).** C's `pline` shortens a message
over 255 characters to its first characters, `...` and its last 3 (pline.c
`vpline`), and the old `startup-dump.lua` printed every field. In
`startup-valkyrie-01` and `-02` (4 pack lines each) and `startup-wizard-01` to
`-03` (14 each) every `probe pack` line ends in `...s=0` (254 characters): it
lost `corpsenm`, `age`, `oeaten`, `lamplit` and `globby`, nearly always
`recharged`, and `otrapped` on the cloak of magic resistance and one detection
item of each Wizard. Do not read those fields from these five traces; read
them from `startup-valkyrie-03`, `-04` and `startup-wizard-04` to `-06`. No other
trace has a cut probe line, and `record.py` now refuses to write one. These
five files stay as they are: lanes pin their heroes.
| `mksobj-all-01` … `-03` | 134,000-208,000 | every object type made by `obj.new({id = name, class = c})`, i.e. `mksobj(id, TRUE, FALSE)` (nhlobj.c:370), each followed by a `probe obj` line and, for a container, its `probe   in` lines; `moves` is 2 | G1, G2 |
| `mksobj-all-move1` | 116,000 | the same on the first move (`moves` 1): `mkobj_erosions` draws nothing and a sack is empty | G1 |
| `mkobj-random-01` … `-03` | 255,000-333,000 | 300 objects each by `obj.new({})`, i.e. `mkobj(RANDOM_CLASS, FALSE)`; `moves` is 2 | G2 |
| `mkbox-contents` | 194,000 | 20 each of chest, large box, ice box, sack and bag of holding, with their contents; `moves` is 2 | G2 |
| `names-pack` | 3,000 | the pack of 37 objects staged by wish text, as `i` names it, then `^I` (`#wizidentify`), which lists them as identified | N2, F1 |
| `names-events` | 2,500 | pick up five unidentified objects (`,` and a menu), drop one of three daggers, wield the rest, wear unknown boots, put on an unknown ring that shows itself (`+1 ring of protection`), drop an unknown potion | F1, K1 |
| `discover-by-use` | 8,000 | `i`, `\`; put on an unidentified +2 ring of protection (it shows itself), `\`, a +1 ring of the same type (renamed on the spot), an amulet of change (`You are suddenly very masculine!`), quaff gain ability, restore ability (`Call a magenta potion:`, answered `fizz`) and gain level; `\` after | I3, D1 |
| `discover-orders` | 15,000 | `i` on 16 unknown objects (two relics among them), two types named with `C`; `\` in C's order `o`, then `m\` with `s`, `\` again (the sortloot order marks every type it lists as encountered, so each `* ` is gone), `m\` with `c` and `a`; `` ` `` for the relics, for weapons, and `` m` `` for armor in sortloot order. The order of the first list within a class is the order C's `qsort` compared the pack in | D1 |
| `naming` | 10,200 | `C` (docallcmd) with each of its rows: `o` a stack of potions twice (a name with quotes and spare blanks, then one of 72 characters, cut to 62), a dagger (refused), a novel, an imitation of the Amulet of Yendor (refused); `i` the potions, the dagger, the novel (refused), a potion; `f` two darts under her (refused), a wand next to her, a ring five squares off (not seen well enough), an empty square; `d` the menu of the discoveries that take a name, the first row named; then `\`. The lines after `(For instructions type a '?')` are getpos's autodescribe | D2 |
| `stack-merge` | 2,200 | pick up three daggers one by one (`a - a dagger (2 in total).`), throw one down and pick it up, `#adjust` splits one off, then moves it | K1, V2 |
| `object-menus` | 11,000 | a pile of 22 stacks in an order that is not C's: `,` (its whole menu, closed), `2,`, `5,` and `9,`, then every row in menu order; `I` with its kinds of objects and the lists of one class, of unknown and uncursed things and of what was just picked up; `#adjust` with four wrong letters and `5`, then with the list of used letters; `` ` `` with its class menu; `\` | A2, A1 |
| `pickup-partial` | 1,600 | `,` on 300 daggers: `You can only lift some of the 300 daggers lying here.`, then the continue prompt | K2 |
| `wish-forms` | 40,000-120,000 (the random object of the last refusal may be a corpse: `rndmonst` draws hundreds of times) | 56 wishes by `^W` (`#wizwish`): erosion, proofing, grease, BUC, enchantment, counts, appearances, spellings, `holy water`, a refusal (`Nothing fitting that description exists in the game.`), `help`, `nothing`, and five refusals in a row (`That's enough tries!`, then a random object) | Q1, Q2 |
| `wish-djinni-open`, `wish-djinni-scared` | 4,100, 77,000 | `#rub` a blessed magic lamp until a djinni comes and stays, then a farlook whose autodescribe names his square (`djinni <9,5>`): on an open floor (three rings shuffled), and in a closed room of 7 by 7 with a scroll of scare monster on every square (three rings, the whole map, three rings again without `GP_CHECKSCARY`) | GR2-2 |
| `quaff-by-blessing` | 3,700 | a pack she never looked at: two blessed potions of monster detection, alone (`You feel lonely.`, with a peculiar feeling the second time), a blessed object detection (it shows her the pack: `Call a swirly potion:`), a cursed levitation (her head hits the ceiling); `\` after | GR2-12 |
| `read-cursed-books` | 30,000 | three cursed spellbooks of finger of death, read until `cursed_book` gives the confusion, the contact poison and the explosion: its draws, then 80 turns of study time each, `You can move again.` | GR2-12 |
| `merge-thrown`, `merge-dropped` | 1,700 | the kit's dagger is thrown down (or dropped), an unknown dagger picked up, then the first one picked up again: only the dropped one prints `You learn more about your items by comparing them.` (O5; F69: C 5.0.0 printed it for both) | O5 |
| `f71-adjust-split`, `-sterile`, `f71-adjust-cancel`, `-sterile` | 1,300-3,000 | a pack of 52 letters (5 garter snake eggs in `a`, 51 named cookies); `#adjust` with count 2 onto `b` ("Your pack is too full.") and the same cancelled with ESC: 5 eggs in `a` each time (O6; F71: C 5.0.0 lost two hatching eggs, or left two stacks with letter `a`) | O6 |
| `f73-zombify-human`, `f73-zombify-newt`, `f73-control-human`, `f73-control-newt` | 3,400-5,700 | one wish each for a (zombifying) human or newt corpse, the corpse's timers dumped by `peek_timer`, 15 turns of `s`; a zombifying human corpse zombifies, a newt's has no such timer (O6; F73: in C 5.0.0 it rotted away at turn 14) | O6 |
| `identify-scroll` | 2,500 | read a cursed (teaches the type, identifies only itself), a blessed and an uncursed scroll of identify; each of the last two offers a menu, answered with every letter | D3 |
| `altar-drop` | 2,700 | on a neutral altar `d` drops a blessed dagger, 3 cursed arrows, an uncursed spear and 2 blessed crossbow bolts; with the blindfold on a cursed dented pot (no line); then gold and the blindfold; `:` names all of them | D3 |
| `unicorn-gems` | 15,700 | between a peaceful gray and a peaceful white unicorn that cannot move, on a no-teleport level, `t` throws a gem and a piece of glass at each: identified, called `Alpha` and `Beta`, unknown (`end-luck` is 7). The monsters' own moves are in it | D3 |
| `unicorn-leaves` | 4,500 | an unknown ruby for a peaceful gray unicorn at the end of a lit corridor: it takes it and teleports along the corridor (`vanishes and reappears farther away.`) after many tries of `rloc` in the rock | D3 |

`tests/oracle/grammar/cases.jsonl` (7,793 cases, in the dice table's format:
`{"fn", "args", "ok"}`) holds C's `nh.makeplural`, `nh.makesingular` and `nh.an`
over every object name and description of `obj.class` (with the class words
`xname` puts around them: `wand of striking`, `ruby ring`, `scroll labeled
...`), every monster name of `include/monsters.h`, and every string of C's word
lists in `objnam.c` (`Japanese_items`, `wrp`, `special_subjs`, `one_off`,
`as_is`, `already_plural`, `ch_k`, `no_men`, `no_man`, `compounds`,
`spellings`). The recorder reads the lists from the C source with
`c_tables.c_array`, not from the extracted tables. Replayed by E1 and E2.

The first 4,944 rows are the M4 table (1,648 each of the three functions); they
cannot be recorded again, because object appearances are shuffled in every
game, so `record.py grammar` keeps the rows of the file and appends the new
ones. The 2,849 rows after them (O4b) are all `makesingular`, so that each branch
of C's function (objnam.c:3037) is reached: the plural `nh.makeplural` gave for
every input of the first 4,944 rows and for about 400 added nouns; real plurals
for the -ies words and their exceptions (cookies, pies, genies, zombies,
valkyries, with `harpies` and `progenies` as the false matches), -ves and
`cloves`/`nerves`, the drop-es group (`eses oxes nxes ches uses shes sses atoes
dingoes Aleaxes`), `-us`, `-ss`, `lens`, `matzot`, `-ae`, `-eaux`, `-ia`, the
pronouns, and, for the `badman` lists, each `no_men` and `no_man` word as
`prefix+men`, `prefix+man` (and with `s`), alone, after a space (`big abdomen`),
glued to another word (`xabdomen`) and in capitals. A test that counts the
`makesingular` rows must expect 4,497.

**Moves.** A scenario runs through `#wizloadlua` after `des.finalize_level()`,
which clears `in_mklev` (mklev.c:1551), and `moves` is 1. Then
`may_generate_eroded` is false (mkobj.c:180), so `mkobj_erosions` draws nothing,
and `mkbox_cnts` empties every sack and oilskin sack (mkobj.c:324). A trace
recorded that way proves nothing about erosion, proofing, grease or a sack's
contents. `mksobj-all`, `mkobj-random` and `mkbox-contents` therefore pass one
turn (`s`) before `log on`, and their header reads `moves: 2`.
`mksobj-all-move1` stays at move 1 to pin the first-move rule: it has no
`mkobj_erosions` draw and its sacks are empty.

**Wizard mode.** `readobjnam` takes the other side of every `wizard` test, and
the engine, which has no wizard mode, takes the non-wizard side. `wish-forms`
records the wizard path only, and its wishes do not reach these branches (the
Amulet of Yendor and the other unique items, a magic lamp, a wand of wishing, an
artifact, gold over 5000, a figurine or statue of a unique monster,
"trapped"): objnam.c:4040 ("trapped"), 4537 (gold cap), 4550 (venom class
symbol), 5002-5026 (unique-item swaps), 5064 (glob limit), 5073-5077 (quantity
test), 5097-5102 (enchantment rule), 5181-5182 and 5293 (wand of wishing's
charges), 5209-5216 (unique-monster figurine, statue, corpse), 5262-5265 and
5287 (Luck-dependent BUC and proofing), 5343 (tin variety), 5373-5374
(artifact refusal). The wishes with a count or an enchantment (`3 daggers`,
`blessed +2 long sword`) took the wizard side of 5073 and 5097, so the trace
shows no cap. Q2 tests every one of these branches from the sheet.

What C or the kit cannot stage, or records oddly:

- Every scenario above could be staged in wizard mode.
- The first read of an unidentified scroll of identify identifies everything
  (or, cursed, only itself): `learning_id` in `identify_pack`. `identify-scroll`
  therefore reads the cursed one first.
- A ring is discovered by use only if it was seen (`dknown`, `learnring`,
  do_wear.c:1203): `u.giveobj` does not set it, so `discover-by-use` runs `i`
  first.
- `wish-forms` has `scroll labeled ELBIB YLOH`: C gave a scroll with another
  label, in both runs tried. The label may be one of the five that belong to no
  named type (`LOREM IPSUM` …), whose scrolls cannot be made; the trace records
  what C does, and `scroll labeled FOOBIE BLETCH` next to it.
- The `\` menu comes as `win` lines (a text window), the `i` menu as `menu`
  lines. The prompt line of a menu (`What would you like to identify first?`) is
  an `ask` line after its `menu` rows (the driver logs `end_menu`). Traces
  recorded before T14 lack it, and `amulet-strangulation` and
  `ring-protection-ac` still do: a re-record rolls a new hero, and their tests
  pin the letters and appearances of the old run.
- The scenarios that empty the pack (`u.clear_inventory()`) start its letters
  at `a` (the patch sets `lastinvnr`, as nhlua.c's own resets do); the ones that
  do not have the Valkyrie's kit first (`a` to `d`, `e` with an oil lamp).
- `mksobj-all` is larger than the 200 KB cap of the older traces, because
  `rndmonst` draws hundreds of times for each corpse, egg, tin, figurine and
  statue; the scenarios set `@cap`.

## Runs that do not end (`stops/`)

`stops/<name>.script` and `.log` hold runs of C that hang or crash, which a
trace cannot hold: the script is an ordinary scenario script (setup file in
`scripts/oracle/scenarios`, `@timeout` is the limit), `scripts/oracle/stops.py`
runs it and writes the log: the command, the limit, the stack size, the exit
state (`ok`, `hang`: the driver's watchdog at the limit, exit 4, with its
backtrace; `signal N`, with the frames of macOS's crash report), the wall and
CPU time, then the messages and prompts. A `; expect:` line in the script is
what `stops.py --check` holds the run to. O5 recorded the wishes of F66 (a
capital `Female`/`Male`/`Neuter` after `statue of a`: a hang in C 5.0.0) and F67
(`Helmet`, `Gloves`: a stack overflow, SIGSEGV), each with its small-letter
control; with the upstream fixes of v0.11.1 all of them end `ok`. CPU time of a hang depends on what else the Mac runs.

## Attacks (M5b, O7)

**New lines of the state.** The `hero` line: `uswldtim usick_type uhppeak ublessed`.
The `mon` line: `emin={"min_align":n,"renegade":0|1}` (inside the `mextra` group,
with `mcorpsenm`), `wtail={"grow":<wgrowtime>,"sq":[[x,y]...]}` for a long worm (the tail
end first, up to the square of the head; `worm.c` `wtails`, read by the patch's
`oracle_wtail`). An object (`pack`, `pile`, `minvent`, `contents`):
`timers=[[function,turn]...]`, each timer of the object that `peek_timer` finds
(`timeout.h`: 1 `ROT_CORPSE`, 2 `REVIVE_MON`, ...), written when `timed` is set.
`seen_resistance` was on the `mon` line already.

**`@calls`** has the attack code as well: `mattacku hitmu mattackm mdamagem
mhitm_knockback dobuzz zhitm zhitu explode m_throw thitu ohitmon steal doseduce
castmu find_defensive use_defensive find_offensive use_offensive find_misc use_misc
tactics cutworm worm_move erode_obj destroy_items resist`, and the wave-2 calls of the table below (`scripts/oracle/orcattack.h`).
A call is `call <fn> <m_id|-> <args>`, `ret <fn> <result>`. `<m_id>` is the monster that
acts; a function with no monster has `-`. The hero in an argument (`magr=`, `mdef=`,
`who=`) is **0** (`ORC_WHO`, C's `&gy.youmonst`), never the word `hero`; the loader maps it
(`CallArgs::actor`: 0 is the player, any other number an `m_id`). The arguments are `key=value`;
a text is in double quotes (`fltxt="blast of fire"`, `name="falling rock"`) and the loader
reads it with its spaces. The rest are: an attack as `aatyp adtyp damn damd`, an object as
its `o_id` (and `otyp`). The `ret` of `zhitm` adds `ootmp=<o_id>`, that of `mhitm_knockback`
`hitflags=<n>` (after the call), that of the `use_*` and `find_offensive/misc`
`defensive=` or `offensive=` or `misc=` (`o_id` of the chosen item), and that of `find_defensive`
`defensive= has_defense=`. `replay_calls` gives the adapter the whole `ret` line
(`CallArgs::ret`, `ret_int`); an adapter that fills `CallOutcome::results` has those fields
compared with C's, one that leaves it empty has them named in the report's `skipped` as `ret.<field>`.

**`timers`.** In a trace of O7's kind (its `hero` line has `uhppeak`) the kit writes `timers`
for every object that has one, so a missing key means C has none and a timer the engine alone
has is reported. The traces recorded before O7 keep the old rule: a missing key is not compared
(`objects::timers_recorded`).

**`mhitm/mhitm.rows`** (scenario `mhitm`, the hero at (8,5) in an empty room): the
driver calls every `mhitm_ad_*` handler of uhitm.c (39), and for each the three branches
`hvm` (hero hits monster), `mvh` (monster hits hero), `mvm` (monster hits monster), each
with `mc=0|1` (a cloak of protection, MC3, on the defender) and `resist=0|1` (the defender
has the resistance of the damage type: a `MR_` bit or the hero's property, else a species
that has it; for a type that has none, no difference); 468 cases. A case is the
state lines of its staging (the attacker and defender as `mon` lines; the hero's changes),
`case <n> <handler> <branch> mc= resist= seed= aatyp= adtyp= damn= damd= magr= mdef= damage= dieroll=`
(`magr`/`mdef` 0 for the hero; `seed`: the core rng is seeded with it just before the call,
`init_isaac64(seed, rn2)`), the draws and messages of the call (`rng`, `msg`), the lines
that changed, `mhm damage= hitflags= done= permdmg= specialdmg= dieroll=` (the
`struct mhitm_data` after the call), `cleanup`, the lines of the removal (`mongone`, the
hero as before) and `end`. `damage` is 4 and `dieroll` 10 before the call. Not staged:
a polymorphed hero, a cancelled attacker (`mcan`), a defender's armor beyond the cloak,
an attack with a weapon. What a call changes in the hero's pack or on the floor (rust, a stolen
item, a statue) stays: the kit's lines are deltas, and the loader applies each row's lines to the
running state, so the next row starts from them (the hero in the next row is staged by its own lines). The rows run with wizard mode off (`flags.debug`): it makes
`tele()` ask where the hero goes. The hero has life saving as an amulet's, so that `AD_DETH`
does not end the game. `AD_TLPT` on the hero (`mvh`) therefore teleports her; the table
puts her back.

**Traces of wave 1 (O7).** One scenario per line of the table; each has `@want` for its
subject.

| Trace | Covers | Calls recorded |
|---|---|---|
| `hit-phys rust corr dcay fire drst drli ston slee plys sgld stck slim ench legs heal were` | one species per damage type next to the hero (giant ant, gray ooze, black pudding, brown pudding, fire ant, killer bee, wraith, chickatrice, homunculus, gelatinous cube, leprechaun with gold, large mimic, green slime, disenchanter, xan, nurse, werejackal); `hit-drli`'s wraith drains a level-8 hero (`#levelchange`; a vampire starts as a bat, a shapeshifter, whose bites are AD_PHYS and AD_DRST); `hit-dcay` holds the rot of the small shield | mattacku hitmu erode_obj destroy_items |
| `mm-phys fire drst ston rust` | a tame jackal (60 hit points) next to a giant ant, a fire ant, a killer bee, a chickatrice, a gray ooze. `mm-fire`, `mm-drst` and `mm-ston` have the hero wear a ring of conflict, so the named monster attacks the jackal: each holds `mdamagem` calls of its damage type (AD_FIRE 2, AD_DRST 7, AD_STON 18) with the jackal as `mdef`, and `mm-ston`'s jackal sleeps so that it does not touch the chickatrice first (`@want` requires the call). The others: the jackal's attack on it | mattackm mdamagem mhitm_knockback |
| `ray-fire cold elec sleep acid poison` | the dragon of that colour breathes along row 5, five squares away | dobuzz zhitu erode_obj destroy_items |
| `boom-gas` | the hero hits a gas spore, which explodes | explode erode_obj destroy_items |
| `boom-light`, `boom-sphere` | a yellow light and a flaming sphere explode at the hero | mattacku hitmu explode erode_obj destroy_items |
| `throw-dart`, `throw-dagger`, `throw-arrow` | a gnome lord with darts, a hill orc with daggers, a Woodland-elf with a bow throw or shoot along row 5 | m_throw thitu |
| `steal-nymph`, `steal-monkey`, `steal-seduce` | a wood nymph and a monkey steal; an incubus seduces (`doseduce`) | mattacku steal doseduce |
| `worm-cut` | the hero wields a +0 long sword (`e`: `cuttier=1`) and hits the tail squares north and north-east of her: `cutworm` calls past the head, the cut chance (`rnd(20)`), the cut tail; the tail (`wtail`) is in the state | cutworm worm_move mattacku |
| `corpse-timer` | the hero kills a jackal; its corpse has `timers` (F135) | mattacku |

Not recorded: `hit-tlpt` (a quantum mechanic teleports the hero: C in wizard mode asks where,
and the script cannot answer at a turn that depends on the seed). The scenes of wave 2 follow.

**Traces of wave 2 (O8).** Recorded before wave 2 starts, so that the five lanes do not edit the
kit at once. `@calls` has the wave-2 functions as well (`orcattack.h`; the patch renames each
definition to `<name>_real` and makes the `staticfn` ones `extern`): `gulpmu gazemu gulpmm gazemm
expels passive passivemm passiveum buzzmu msummon demon_talk summonmu were_change new_were
were_summon strategy intervene resurrect worm_nomove`. `call` lines are as in O7: an attack as
`aatyp adtyp damn damd`; `gulpmm` and `gazemm` add `mdef=`; `passive` has `weapon= mhitb= maliveb=
aatyp= wep_was_destroyed=`, `passivemm` `mdef= mhitb= mdead= mwep=`, `passiveum`
`olduasmon=<species or -1> <attack>`; `expels` `mdat=<species> message=`; `were_summon`
`ptr=<species> yours=` and its `ret` adds `visible=`; `summonmu` `youseeit=`; `strategy` returns the
unsigned `STRAT_` word. The hero has 2000 hit points; `mongen` is off.

| Trace | Covers (for the card) | Calls recorded |
|---|---|---|
| `engulf-fog` (E1) | a fog cloud (`AD_PHYS`): the swallow, the count down (200 turns of `m.`: it has speed 1, and `s` takes no time inside), the expel | mattacku gulpmu expels |
| `engulf-ochre` | an ochre jelly (`AD_ACID`); the hero hits it from outside and inside: its passive | mattacku gulpmu expels passive |
| `engulf-worm` | a purple worm (`AD_DGST`); life saving carries her over `totally digests`, and it swallows her again | mattacku gulpmu expels |
| `engulf-eye` | the hero hits a floating eye (300 hit points), then puts on a blindfold and hits it again | passive |
| `engulf-cube` | the hero hits a gelatinous cube; its touch (`hitmu`) | mattacku hitmu passive |
| `engulf-acid` | the hero hits an acid blob 60 times: the passive and `passive_obj` on her weapon (`erode_obj`; `@want` requires it) | passive erode_obj |
| `engulf-gaze` | an umber hulk (`AD_CONF`) and a pyrolisk (`AD_FIRE`) gaze (both required) | mattacku hitmu gazemu |
| `engulf-medusa` | Medusa's gaze: stoned and saved by life saving, then a blindfold | mattacku gazemu |
| `engulf-mm` | a tame jackal, a fog cloud and a pyrolisk under the hero's ring of conflict (both calls required) | mattackm mdamagem gulpmm gazemm |
| `muse-heal` (U1) | three hurt gnomes drink healing, extra healing, full healing | find_defensive use_defensive |
| `muse-dig`, `muse-tele` | a hurt gnome zaps digging down; a scroll and a wand of teleportation | find_defensive use_defensive |
| `muse-bugle` | a hurt soldier with a bugle two squares from three sleeping soldiers (`m_sees_sleepy_soldier` looks 3 squares around) | find_defensive use_defensive |
| `muse-strike` (U2) | a gnome zaps a wand of striking | find_offensive use_offensive |
| `muse-sleep` | a gnome zaps a wand of sleep at the hero in plate mail +9 (AC -10); the seed is one where a shot "whizzes by" (`@want`): C's `forcemiss` is no input of a script | find_offensive use_offensive dobuzz |
| `muse-potion` | a gnome hurls a potion of sleeping | find_offensive use_offensive m_throw |
| `muse-earth`, `muse-earth-helm` | a gnome reads a scroll of earth next to the hero: without a helmet, and in a dwarvish iron helm | find_offensive use_offensive |
| `muse-misc` (U3) | a gnome drinks gain level, a gnome lord invisibility, a gnomish wizard rummages in a bag of holding, a dwarf lashes a bullwhip at the wielding hero | find_misc use_misc |
| `muse-stone`, `muse-slime` | under conflict a chickatrice touches a gnome lord with a lizard corpse (`munstone`: limber, then stone); a green slime touches a gnome with a scroll of fire (`munslime`) | mattackm mdamagem (`find_defensive` too in `muse-slime`) |
| `were-jackal` (W1) | a werejackal for 60 turns at 23:00 (night: it changes form at once and summons); 300 turns by day is over 1 MB | were_change new_were were_summon summonmu |
| `cast-shaman`, `cast-orc`, `cast-priest`, `cast-lich` (C1) | a kobold shaman, an orc shaman, a hostile high priest (insects), a lich beside the hero | castmu buzzmu mattacku |
| `cast-lich-far` | a lich at a distance: `castmu` with `thinks_it_foundyou=0` (the undirected spells; `@want` requires it) | castmu buzzmu mattacku |
| `demon-succubus` (C2) | records only `summonmu`'s no-summon return: a succubus (`PM_AMOROUS_DEMON`) next to a female hero: `summonmu` never draws for it (C excludes it) | summonmu |
| `demon-summon` | a hostile horned devil (a demon that is no balrog and no amorous demon; the card asked for a vrock or hezrou, any such demon does): `summonmu` draws `rn2(16)` and `msummon` summons | summonmu msummon |
| `demon-bribe` | a peaceful Asmodeus demands gold; the hero answers `100` to the `getlin` | demon_talk msummon |
| `demon-cuss` | a hostile imp insults the hero: `rn2(5)` of `cuss`, then the two draws of `nhlib.lua`'s shuffle in the pager's own Lua state and `rn2(27)` of the text (C3) | – |
| `angel-cuss` | a hostile Angel, a lawful minion, threatens her: the shuffle and `rn2(14)` of the text (C3) | – |
| `wizard-amulet` (Y1) | the Wizard of Yendor next to a hero who has the Amulet (the wish it gives is answered `nothing`) and a blindfold | strategy tactics mattacku |
| `wizard-dead` | the hero (+20 long sword) kills him (1 hit point); `intervene` three times, the last a `resurrect`; a seed where C does that (500 turns) | strategy tactics intervene resurrect |
| `worm-split` (L1) | the hero cuts a long worm of 300 hit points until a cut splits it (`@want in half`) | cutworm mattacku |
| `worm-tail` | a long worm walks to the hero and fights for 200 turns | worm_move |

**Not recorded, and why.**

- `demon-minion` (a hostile Angel of the hero's alignment): C calls `msummon` for a minion only from
  `summonmu` (demons), `nasty` (the Wizard, in Gehennom) and a throne (`sit.c`, with `NULL`); an Angel
  next to the hero calls none of them. C2 tests the `is_lminion` and `PM_ANGEL` branches from C in
  the world.
- `worm_nomove` has a wrapper and is in `@calls`, but no trace holds a call: C calls it only when
  `m_move` finds a square (`cnt > 0`) and takes none, and the only such case is a peaceful or tame
  worm that avoids the square of an object the hero kicked (`m_avoid_kicked_loc`); a worm with no
  square at all returns `MMOVE_NOMOVES` first. L1 tests it from C in the world.
- `muse-bugle`, `wizard-dead` and `demon-summon` have a searched `@seed`: a scroll a monster reads
  asks the hero to name it (a `getlin` the script cannot answer at a turn that depends on the seed),
  and the seed is one where that does not happen first.
- The lizard corpse of `muse-stone` is eaten by `munstone` (in `mattackm`), not by `find_defensive`
  (which looks for one only when the monster is confused or stunned).

## Shops, temples, vaults and runs (O1)

**New lines and keys of the state.**

- `level doors n=<doorindex> x,y x,y ...`: `svd.doors[0..doorindex-1]`, one
  `x,y` per door; written in the level block and again in a turn's diff when it
  changes.
- `level dest updest=[lx,ly,hx,hy,nlx,nly,nhx,nhy] dndest=[..]` (Y2, M6a):
  `svu.updest` and `svd.dndest`, in the level block of a level that has one. A
  trace recorded before Y2 has no such line.
- `sq`: ` doormask=N` (for `DOOR` and `SDOOR`), ` edge=1` and ` horizontal=1`,
  each only when nonzero.
- `level room`: ` fdoor=N orig_rtype=N resident=<m_id>` after `nsubrooms`.
- `hero`: ` uinvault=N tx=N ty=N run=N travel=N ushops=[..] ushops0=[..]`
  (the shop room numbers, as `u.ushops` and `u.ushops0`) before `multi_reason`.
- `mon`: the JSON of the whole of `epri` (`shralign shroom shrpos shrdnum
  shrdlevel cheapskate_count intone_time enter_time hostile_time
  peaceful_time`), `eshk` (`following shk shd shoptype shoproom billct robbed
  credit debit loan surcharge dismiss_kops shdnum shdlevel break_seq
  seq_peaceful visitct customer shknam`, `bill` as `[[bo_id,useup,price,bquan],
  ...]`) and `egd` (`fcbeg fcend vroom gdx gdy ogx ogy gddnum gddlevel warncnt
  dropgoldcnt gddone witness`, `fakecorr` as `[[fx,fy,ftyp,flags],...]` below
  `fcend`). 5.0 has no `pbanned` and no shopkeeper `cheapskate`; the count is
  `epri.cheapskate_count`.

**Traces.** All `@turns`. `@plainlevel` ones: see the plain-level section of
`scripts/oracle/README.md` (C's plain path makes no doors or corridors;
`level-door` is a named deviation).

| trace | covers |
|---|---|
| `level-plain-01..03` | levels 1, 3 and 4 of three seeds, C's plain path (no doors, no corridors) |
| `level-door-01..03` | the same with `topologize`: doors, corridors, vaults; seeds 2 and 3 have shops |
| `shop-{general,armor,scroll,potion,weapon,food,ring,wand,tool,book,health,candle}` | one shop of each of C's 12 types: enter (the greeting), pick up, pay (`p`) |
| `shop-sell` | selling: dagger and potion sold, scroll refused, a sack with contents |
| `shop-credit` | gold dropped in a shop is credit: a sack with gold and an apple (credit, then an offer for the rest), her purse, then her gold and the shop's, which pays the debt off |
| `shop-useup-{eat,quaff,read,zap,break}` | using up unpaid goods (usage fee) in shop-food, -potion, -scroll, -wand games, and breaking one |
| `shop-pickaxe` | entering a shop with a pick-axe |
| `shop-leave` | bumping the shopkeeper while owing (`dopay`); the hero does not leave |
| `shop-teleport` | robbery by scroll of teleportation, the Kops |
| `shop-striking`, `shop-giant`, `shop-dwarf` | the door broken by the hero's striking, by a giant, a wall dug by a dwarf (the repair) |
| `temple-coaligned`, `-pious`, `-generous`, `-none` | donations 50 and 1600, 1000, 3000, 0 to a co-aligned priestess |
| `temple-cross` | a cross-aligned priestess: the forbidding feeling, a donation, the attack and the god's lightning |
| `vault-croesus`, `vault-fred`, `vault-stay` | the guard after 30 turns: "Croesus"; a false name and following (fake corridor); a false name and staying |
| `run-shift`, `run-bigG`, `run-smallg`, `run-travel` | `L`, `G`, `g` and `_` through two rooms and a corridor with a fork (`run-rooms.lua`) |
| `run-fork` | (R1, GR14-30) `G` and `g` with no monster: past the fork into room B, back, a rush that stops before the fork, down its branch to the dagger (`run-fork.lua`, debug mongen off) |

Not recorded: a shop made by `mklev` (none in the plain path), and a vault
guard of a vault `mklev` made (the vault is staged by Lua). The travel hotkey
`<` finds nothing in `run-travel` (the stairs are unseen), which C reports.

## Terrain (M6a, O1)

Traces recorded by O1 carry these besides the lines above. Older traces lack them.

- **`sq ... trap={...}`**: after `launch`, the union `vl` of `struct trap` (trap.h), by the trap's
  type: `launch2:[x,y]` (rolling boulder), `conjoined` (pit and spiked pit, a mask of directions),
  `tnote` (squeaky board), else `launch_otyp` when it is not 0. `tx,ty` are the square's.
  `flags` of the square is written again when it changes, as every `sq` field.
- **`level regions n=<n> list=[...]`**: `svn.n_regions` and `gr.regions`, in order. Each
  `{box:[lx,ly,hx,hy], rects:[[lx,ly,hx,hy]...], attach_2_u, attach_2_m, ttl, expire_f, can_enter_f,
  enter_f, can_leave_f, leave_f, inside_f, player_flags, visible, glyph, arg, monsters:[m_id...],
  enter_msg?, leave_msg?}`. The function numbers are indexes into region.c `callbacks` (0
  `inside_gas_cloud`, 1 `expire_gas_cloud`), -1 none. Written in the level block and again, whole,
  when anything in it changes (a `ttl` changes every turn).
- **`level timers n=<n> list=[...]`**: the chain `gt.timer_base` in its order. Each `{kind, func,
  when}` (`timer_type`, `timeout_types` of timeout.h; `when` is the turn) with `x,y` for a level timer
  (kind 1, a melting square) or `o_id` for an object's (kind 3). Written as the regions are.
- **`hero ... utotype=<n> digging={effort, level:[dnum,dlevel], pos:[x,y], lastdigtime, down, chew,
  warned, quiet}`**: `u.utotype` and `context.digging` (`utrap`, `utraptype` and `uinwater` were
  written before).
- **`level begin ... stash=1`**: the block of a level the hero is not on yet, written at `log on`
  ahead of the current level's block (*Terrain scenes* in the kit's README). It has no `hero` and
  `vitals` lines.

## Levels and the dungeon (M6b, O1)

These traces are in `tests/oracle/traces/levels/` (`oracle::load("levels/<name>")`): their
lines are `level` lines the older readers do not know. They are recorded with no debug mode
while C makes (`@nodebug`: `flags.debug` is 0 around `init_dungeons` and `mklev`), and a level is
made by the script item `mklv` (scripts/oracle/README.md). Each starts with the block of its own
game's dungeon, written at `log on`; no block of level 1 follows.

### The dungeon

- `level dgn draws <call>=<r> ...`: every core draw of `init_dungeons`, in order
  (`rn2(100)=4`).
- `level dgn begin n=<n_dgns> tune=<svt.tune>`
- `level dgn dungeon <i> name="" proto="" fill="" themes="" flags=<f> entry= num= ledger= depth=`:
  `svd.dungeons[i]` (`num_dunlevs`, `ledger_start`, `depth_start`).
- `level dgn branches list=[[id,type,end1.dnum,end1.dlevel,end2.dnum,end2.dlevel,end1_up],...]`:
  `svb.branches` in order.
- `level dgn levels list=[["proto",dnum,dlevel,rndlevs,flags],...]`: `svs.sp_levchn` in order.
  `flags` of a dungeon or level is `d_flags` as `town | hellish<<1 | maze_like<<2 |
  rogue_like<<3 | align<<4 | unconnected<<7`.
- `levels/dungeon.trace`: 50 games, each `level dgn seed <n>` and the lines above.

### The marks

`level mark <enter|leave|end> file=<name> draws=<n> core=0x<hash> seed=<seed> themes=<0|1>
align=<a,b,c|->`

- `enter`, `leave`: at the entry and the return of `load_special` (`file` as C passes it,
  `soko4-1.lua`), or of `makemaz`'s maze without a file (`file=-`). An ordinary level has
  neither.
- `end`: after `level_finalize_topology`, before `mklev`'s second `reseed_random`.
- `draws`: raw core draws (`RND`) since `mklev`'s first `reseed_random`.
- `seed`: the value that reseed gave the core generator: `isaac64_init` with its 8 bytes,
  little-endian (rnd.c `init_isaac64`). So the generator of any mark is that one advanced by
  `draws`.
- `core`: FNV-1a 64 of the core generator: `n` as 8 bytes, then `m[256]`, `a`, `b`, `c` and
  `r[0..n-1]`, each little-endian (`isaac64_ctx`).
- `themes`: the dungeon's themed rooms are loaded (`gl.luathemes[dnum]`).
- `align`: the global `align` of the dungeon's themes as it was before the level began (the
  order dat/nhlib.lua shuffled it to), `-` when the themes were not loaded then: the level then
  loads them and draws the shuffle. A replay gives the order to the dungeon.

`draws=` of the `enter` mark is what a replay of `load_special` skips.

### The des calls

`level des <function>=<01...> ...`, one line before the `end` mark: for every des function
the level called, in the order of its calls, `1` when the call made a core draw and `0` when
it made none (draws made inside it, callbacks too). The kit wraps the table `des`
(`oracle_wrap_des`). A replay that entered the stub of a des function whose call drew in C
parts at that entry, even where the numbers go on to agree: the engine's later draw met one of
C's by chance. Only des functions are listed, so a chance match after another stub (a helper
such as `get_table_align`, or a generator step) can still part a replay later than the stub,
and then the stub does not excuse it.

### The level block

After `leave` and after `end`, the whole block (as in *Monster state lines*), with these lines
after it. The `flags` plane of `level row` is `wall_info`, `doormask` and `drawbridgemask` (one
field of `struct rm`); exits of regions of arrival are the `level dest` line.

- `level flags2 hero_memory= wizard_bones= corrmaze= stasis_until= themes=`: the fields of
  `levelflags` that `level begin flags=` does not have.
- `level exclusion list=[[zonetype,lx,ly,hx,hy],...]`: `sve.exclusion_zones`.
- `level roomx <i> needfill= needjoining= roomnoidx=`: more of `svr.rooms[i]`.
- `level subroom <i> rtype= orig_rtype= lx= hx= ly= hy= rlit= irregular= doorct= fdoor= needfill=
  needjoining= roomnoidx= nsubrooms= resident= parent="r<i>|s<i>"`: `gs.subrooms[i]` and the room
  or subroom whose `sbrooms` holds it.
- `level bridge <x> <y> typ= mask=`: each drawbridge square.
- `level buried list=[<object>...]`: `svl.level.buriedobjlist`, when not empty.

### A long trace

A trace over `@cap` (200 KB) keeps, in place of each run of its `rng` lines, one line
`level drawhash n=<count> hash=0x<h>` for each hundred (and the rest of the run):
FNV-1a 64 of the lines `<call>=<result>\n`, and `each=`, the same hash of
each line alone modulo 4093 (a draw `RND`, which is rn2 called through a pointer, is hashed and
read as `rn2`), as two digits of `0-9A-Za-z+/`: a replay names the first draw of a run that
differs. A run ends at any other line. Draws of
`flip_level_rnd` and `create_maze` stay as `rng` lines, and so does `getbones`: the draws
before it are the game's, which a replay leaves out. The generated scenarios set `@cap 170`.

