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
recorded command; no game time passes in between. Then, optionally:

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
  `getdir` (`In what direction?`) and `getlin` prompts. The tty suffix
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
