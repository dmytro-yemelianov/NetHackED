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
  `ask` before it, also when the driver used the prompt's default).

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

## Scenarios

Each scenario's level is a lit, solid-fill floor with no stairs and no
monsters; the hero stands at (10,5). Attributes are random in each C run, so
a replay takes them from the header. The inventory is the role's random
starting kit plus the scenario's items.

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
(hunger on).
