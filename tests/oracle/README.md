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
| `merge-thrown`, `merge-dropped` | 1,700 | the kit's dagger is thrown down (or dropped), an unknown dagger picked up, then the first one picked up again: both print `You learn more about your items by comparing them.` although `invent.c:935` says a thrown item must not (O5, F69) | O5 |
| `f71-adjust-split`, `-sterile`, `f71-adjust-cancel`, `-sterile` | 1,300-3,000 | a pack of 52 letters (5 garter snake eggs in `a`, 51 named cookies); `#adjust` with count 2 onto `b` ("Your pack is too full.": 3 eggs left with hatching eggs, 5 with the hatch timer stopped), and the same cancelled with ESC (two stacks with letter `a`) (O6, F71) | O6 |
| `f73-zombify-human`, `f73-zombify-newt`, `f73-control-human`, `f73-control-newt` | 3,400-5,700 | one wish each for a (zombifying) human or newt corpse, the corpse's timers dumped by `peek_timer`, 15 turns of `s`; a zombifying newt corpse rots away at turn 14, a zombifying human corpse zombifies (O6, F73) | O6 |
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
capital `Female`/`Male`/`Neuter` after `statue of a`: a hang) and F67
(`Helmet`, `Gloves`: a stack overflow, SIGSEGV), each with its small-letter
control. CPU time of a hang depends on what else the Mac runs.
