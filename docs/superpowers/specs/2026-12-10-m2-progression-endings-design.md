# M2: hero progression and endings, with the C oracle

Design, 2026-12-10. Builds on
[the M1 design](2026-12-09-logic-map-single-core-design.md) (one core, one command
API, lanes) and [the oracle spike](../../plans/2026-12-09-oracle-spike.md). The
[roadmap](../../roadmap.md) entry for M2 is the scope; this design fixes what
"done" means for it and how the work is cut.

## Intent

After M1 a player can walk, fight and use items in both frontends, but the hero
never visibly grows and a game never properly ends: there is no rank, no status
line from the engine, no Pw regeneration, no `20s` rest, no "Do you want your
possessions identified?", no tombstone, no high scores, no save. M2 makes a
whole game, from the welcome message to the tombstone or a saved game, work as
in NetHack 5.0 in the terminal and the browser.

M2 is also the first milestone that may change the goldens, so it is where the
C oracle starts: each ported mechanic is checked draw by draw against a trace
recorded from the real C game, instead of against an agent's reading of C.

## What was measured (2026-12-10, `main` at `f8e2350`)

| Area | Today | Evidence |
|---|---|---|
| Experience | XP from monster data, thresholds and `newhp` match C; level gain message; `losexp` on drain | `sim/progress.rs:96,108,284,367` |
| — gaps | `newpw` lacks C's Wis/2 term; ranged kills give no XP; wand kills award twice; no rank titles; no score experience (`u.urexp`) | `progress.rs:304`, `actions/ranged.rs:107`, `actions/wand/effects.rs:39` |
| Regeneration | HP: C's `(ulevel + Con) > rn2(100)` branch only; Pw never regenerates | `passive_regeneration.rs:13,40`, `turns.rs:108,149-154` |
| Attributes | base and max stored in C order; `hero_attr` returns the base only; exercise counters exist; `exercise_attr` is a message stub; no `exerchk`/`exerper` | `progress.rs:17-22,56,228`, `world.rs:1651` |
| Status line | `Screen` is the map only; each frontend builds its own status from world fields (TUI one line, web two lines); no rank, attributes, Xp, encumbrance or Blind/Conf/Stun/Hallu | `tui render.rs:117-125,196`, `web/play/draw.js:55-68` |
| Death | `is_dead` set at 14 sites; messages differ by cause and some deaths print nothing; the killer is computed once and never stored; `hero_is_lifesaved` exists but no death path reads it | `world.rs:1301,1699,1722-1723`, `equipment.rs:230` |
| Endings | no DYWYPI, tombstone, score, high-score list or dumplog; `GameEvent::Victory` ends nothing; DL1 up stairs without the Amulet is refused instead of ending the game | `events.rs:79`, `stairs.rs:1046,1176,1181` |
| Quit | no command; the TUI exits the process on `^C`, the web has none | `agent keymap.rs:24-25`, `tui keys.rs:23` |
| Save | `SimulationWorld` round-trips through JSON with its RNG; `AgentSession` does not serialize; no save command, file or slot | `world.rs:610,618`, `save_load_tests.rs:9,45`, `session.rs:14` |
| RNG | `world.rng: ChaCha8Rng`; 126 draw lines on `self.rng`/`world.rng` in 27 sim files (157 lines match a broader pattern; the spike counted 149); core takes `rn2` closures (9 signatures); no C-named helpers | `world.rs:253` |
| Per-turn | monster movement allocation draws per monster per turn; no ongoing random monster generation; engravings exist but walking never wipes them | `turns.rs:50,61`, `monster_generation.rs:9` |
| Goldens | three families (arena runs, scripted event logs, bestiary combat); XP and max HP reach all three through the event log | `agent/tests/golden_determinism.rs:63,156,222` |
| C size | the nine M2 files carry 57 mechanics functions; 10 are referenced from Rust, 5 tested | `docs/parity/logic-coverage.md` |
| Exit rows | hero.md Experience 0/7 ✅, Attributes 1/8 ✅; flow-ui.md section B 0/16 ✅; section C "Status:" rows 8/13 ✅ (the ✅ ones are drawn by frontends); hero.md "HP regeneration" 🟡 and "Energy regeneration" ❌ | parity tables |

## Decisions already made

By the owner, 2026-12-10, recorded in `docs/status.md`:
1. M2 opens with oracle steps O1–O3 (goldens unchanged); O4, the per-turn
   draws, lands with M2's regeneration work.
2. The switch to ISAAC64 waits.
3. M1's open items marked [M2] are done inside M2; there is no prep wave.

Standing, from the M1 design: lanes with an orchestrator; one review per
milestone; C is a test-time oracle only, never shipped or committed; the
goldens are updated at most once per milestone. This design reads that as:
the milestone's pull request is the one update to `main`, and it lists every
change and its cause **(call)**; several slices change the expected values on
the milestone branch.

The owner delegated the remaining calls ("do the weighted decisions"). Those
calls are marked **(call)** below so they can be checked while reading.

## Goals, non-goals, anti-goals

**Goals**
- G1. A standing C oracle: a kit that records C traces locally, traces committed
  as fixtures, and Rust tests that replay them. Every M2 mechanic that O1 can
  record has a replay test; the others have a hand-written test and say why.
- G2. Progression as in C: experience and level change with HP and Pw dice,
  rank titles, level-based intrinsics, natural HP and Pw regeneration,
  effective attributes with exercise, and `20s`-style repeat counts with
  interruption.
- G3. Endings as in C: one death path with a stored killer, life saving,
  DYWYPI, the tombstone, score and the high-score list, ascension and escape
  ending the game, quit, and a dumplog.
- G4. The status line comes from the engine and matches C's classic two lines.
- G5. Save and restore in both frontends.
- G6. M1's [M2] leftovers closed.

**Non-goals**
- ISAAC64 and whole-game trace equality (needs C level generation, M6).
- Item effects beyond the few that are progression triggers: potions of gain
  level, gain ability and restore ability, and the wraith corpse.
- Equipment bonuses to attributes and to-hit (M3), luck sources (M7),
  moon phase (M8), monster speed (M5), bones from real games (M8),
  options beyond `time` and `showexp` as frontend display toggles (M8).
- A Linux build of the oracle kit (**call**: traces are committed and only
  regenerated on the owner's Mac; a Linux recipe is a later chore).
- Compatibility with C save files.

**Anti-goals** (a result that does any of these has failed)
- A row turns ✅ without a test that encodes C, or a mechanic that O1
  recorded turns ✅ without its replay test.
- A frontend computes game text or rules: the status line, the tombstone or
  the score.
- C runs in CI or ships in a product binary.
- A saved game loses state: continuing after restore differs from never
  having saved.
- A golden fingerprint changes in a slice whose card does not allow it, or
  without its cause in the report.
- A draw is made only under the tape: tests and live play take one code path.

## Approaches considered

**Where the oracle sits.** (A) Traces recorded locally, committed, replayed by
Rust tests through an RNG tape: picked; CI stays C-free and the spike already
showed 13/13 on the door. (B) Run C in CI: needs a C toolchain, Lua and the
non-shipped source in CI; rejected by the M1 decision that C never runs there.
(C) No oracle, read-and-test as in M1: M2 is the first milestone whose
mechanics are mostly dice (`newhp`, `newpw`, regeneration, `exerchk`), where
reading errors are invisible to hand-written tests; rejected.

**How the engine work is cut.** (A) One engine lane, as in M1: about ten
sequential Opus slices, the longest critical path. (B) Two engine lanes, `sim`
(mechanics, `crates/nethacked-sim` and its data) and `agent` (session, command
API, status, endings flow, save, `crates/nethacked-agent`), with explicit
cross-lane edges: picked **(call)**. Their files are disjoint; `nethacked-i18n`
is split by giving the `sim` lane a new module of its own. (C) Vertical slices
across sim, agent and both frontends: every slice would touch four crates;
rejected for the same reason as in M1.

**Status line.** (A) Engine builds C's two lines as text plus typed fields;
frontends draw them: picked, it is the M1 rule that frontends hold no game
text. (B) Engine exposes fields, frontends format: keeps C's layout in two
places; rejected.

**Endings.** (A) DYWYPI as ordinary yes/no prompts of the M1 command API, and
disclosed lists, the tombstone and the high-score list as a new text-page
reply: picked, frontends already draw prompts. (B) A dedicated end-of-game
screen per frontend: game text in frontends; rejected.

**Save format (call).** (A) A versioned JSON envelope around the existing
`SimulationWorld` save JSON plus session state: picked; the world JSON already
round-trips with its RNG and has load tests. (B) The compact level codec: it
drops map memory and serves only the parked owner runtime; rejected. (C) A
binary format: smaller, but a new format to keep loadable forever for no
present need; rejected.

## Design

### Part 1. The C oracle

**Kit (O1).** `scripts/oracle/` holds what the spike kept outside the repo:
the RNG-logging patch, the shim driver, the Lua scenario files and one runner.
The runner copies `$NETHACK_SRC` to `~/.cache/nethacked-oracle/`, applies the
patch, builds `libnh` with the spike's link fixes, runs each scenario and writes
`tests/oracle/traces/<scenario>.trace`. It needs clang, make and network access
for `make fetch-lua` on first run; macOS only. CI never runs it.

A trace is text: a header (role, race, gender, alignment, attributes from
`^X`, HP, Pw, XL, the map setup), then one line per RNG draw (function, bound,
result, C caller and `file:line`), per message, prompt and menu, in order. About
1 KB per scenario for single mechanics; at most 200 KB for the longest
multi-turn one.

Scenarios recorded in O1, each repeated where C's outcome varies:
- door open (the spike's 13 runs);
- level gain from 1 to 14 and loss back to 1 with `#levelchange`, for a
  Valkyrie and a Wizard (`newhp`, `newpw`, `losexp`, and `adjabil` gains and
  losses with their messages);
- quaffing gain level (blessed, uncursed, and cursed on DL2, rising through
  the ceiling), gain ability (blessed, so `gainstr` and every attribute) and
  restore ability; eating a wraith corpse;
- resting with `20s` while injured and below full Pw, at XL 1 and XL 14, unburdened and
  burdened: the per-turn draws for O4;
- a long rest of about 1,000 turns with hunger on, from 900 nutrition to
  Hungry, for `exerper`, `exerchk` and their messages;
- dying to a monster and answering `y` to every DYWYPI question; quitting;
  escaping from DL1. These carry no dice worth replaying but record C's exact
  text for the endings, the tombstone and the score. O1 records them first:
  in `libnh`, `done()` may end the process before everything is written. If an
  ending cannot be recorded, the engine's tests for it encode C's text from the
  source, and the report says why there is no trace.

Where C state cannot be set from Lua (attributes are rolled), the trace header
records the values and the Rust test builds the same hero. A mechanic M2 ports
that no scenario reaches gets a hand-written test that encodes C, and its
report says why there is no trace.

**Seam (O2).** The world gets C-named draws: `rn2`, `rnd`, `rn1`, `rnl`, `d`,
`rne`, `rnz`. In live play each keeps today's sampling call, so the goldens do
not move. All 126 direct draws in `crates/nethacked-sim` move onto them. The
core's injected `rn2` closures are fed from the same seam.

**Tape and replay (O3).** In a test, the world's source can be a tape built
from a trace. Each draw checks that the function and the bound match the next
recorded C draw and returns C's result. A mismatch fails with both call sites.
A replay test sets up the scenario from the trace header, runs the same
commands through `SimulationWorld::step_player_action` (or the session, for
prompts), and compares draws, messages and the resulting state. The spike's
door port and its 13 traces are the first replay test.

**Whole turns (O4).** The hero-side per-turn draws of C's `moveloop_core` are
made in C's order (Part 2), in live play exactly as under the tape, so a turn
in which only the hero acts replays draw for draw. Turns with monsters moving
stay per-mechanic until M5 ports monster movement. The traces are recorded
with C's own debug flags (`mongen` off, and `hunger` off except in the long
rest); the world mirrors those two flags where C reads them, so the replay
runs the same code as play.

### Part 2. Progression

**Experience** (`exper.c`). One kill path gives experience for every kind of
kill (melee, ranged, wand, spell), once. `more_experienced` also keeps score
experience. `newpw` gains the Wis term. Starting HP and Pw come from `newhp`
and `newpw` at level 0, with the race part. Rank titles come from the C role
tables through the extraction pipeline (`rank_of`). Level-based intrinsics
(`adjabil`) are gained and lost with their C messages. The potion of gain level
and the wraith corpse raise the level as in C, including the cursed potion
taking the hero up through the ceiling.

**Attributes** (`attrib.c`). The hero gets C's temporary, bonus and exercise
fields (old saves load with zeros). `acurr` and `acurrstr` give the effective
value, with the branches C has inside them (gauntlets of power, dunce cap).
Everything that reads an attribute for a rule (to-hit, damage, carrying
capacity, regeneration, door opening) reads the effective value. `adjattrib`
works in both directions with C's messages; `gainstr`, `losestr` and
`restore_attrib` exist; `exercise`, `exerper` and `exerchk` replace the stub.
The potions of gain ability and restore ability use them. Encumbrance changes
print C's `encumber_msg` wherever carried weight changes.

**Turn loop** (`allmain.c`). The hero-side part of `moveloop_core` runs in C's
order, and each draw has its real effect:
- the random monster generation chance (1 in 70, or C's other rates) spawns a
  monster out of the hero's sight through the existing generator; choosing
  the species by difficulty stays M5 **(call)**;
- `regen_hp` and `regen_pw` with C's encumbrance and level rules;
- `exerper` and `exerchk` on their schedules;
- `u_wipe_engr` wipes the engraving under the hero;
- the per-turn part of `gethungry`, where Rust's differs from C's.

If a draw decides something Rust cannot do yet, the slice reports it and the
row stays 🟡; no draw is made only to keep the stream aligned. Monster speed
and movement allocation stay as they are (M5).

**Repeat counts and occupations.** A count before a command (`20s`, `n20s`
with number_pad) repeats it as C's `multi` does, stopping when C stops it: a
monster appears next to the hero, the hero is hit, or a message interrupts.
Multi-turn actions that exist (eating) become occupations that the same events
interrupt, with C's messages ("You stop eating."). The count lives in the
session; the interruption tests (`monster_nearby`, `stop_occupation`) live in
the sim.

### Part 3. Endings

**One death path.** Every way the hero can die goes through one function that
records C's killer (format and name, as `done_in_by` and `losehp` build them)
and the end type (died, choked, starved, stoned, and the rest of C's list that
the engine can reach). Life saving is checked there, with C's messages, and
uses up the amulet. Victory and escape end the game through the same path:
offering the Amulet on the Astral altar ends the game as ascended; so does
taking it up from DL1, a shortcut that stays until the Planes exist (M6; in C
those stairs lead to the Plane of Earth). Climbing DL1's up stairs without it
asks "Beware, there will be no return!  Still climb?" and ends the game as
escaped.

**After the end.** The session asks C's DYWYPI questions in C's order as
yes/no prompts (possessions, attributes, vanquished, genocided, conduct,
overview), then shows the tombstone and the high-score list. Disclosed lists,
the tombstone and the high-score list are text pages, a new reply kind that
frontends draw like C's text window. The sim side of the end comes first, in one slice (S1a): the death path,
score experience (`u.urexp`, kept by `more_experienced`), per-species death
counts (C `mvitals`), the deepest level reached and the final score, next to
the conduct record that exists. The attributes page shows the sections of C's
final `enlightenment` the engine has data for (background, characteristics,
status); the overview lists what the engine knows of each visited level. Full
enlightenment and `#overview` are M8, so the DYWYPI row may stay 🟡 for those
two parts only.

**Score and high scores** (`topten.c`). The engine computes the final score
from score experience, gold, deepest level and the end type, as `done` does.
It also builds the high-score entry and ranks it against a list it is given,
and formats C's high-score text. Frontends only store the list: the terminal in
a record file in its data directory, the browser in local storage. The
tombstone's year is passed in by the frontend, since the engine has no clock.

**Quit and dumplog.** Quit is a session command, C's `#quit` with "Really quit
without saving?", ending the game as quit with DYWYPI. The dumplog is text the engine
builds from the same pieces as `dump_everything`; the terminal writes it next
to the record file and the browser offers it as a download.

### Part 4. Status line

The session builds a `Status` with C's fields (title with rank, St/Dx/Co/In/Wi/Ch
with C's 18/xx form, alignment, dungeon level, gold, HP, Pw, AC, experience level
and points, turns, hunger, encumbrance, and the conditions the sim tracks, in
C's order) and C's two classic lines as text, localized. C's defaults hide
turns and experience points; the two flags are frontend display toggles
**(call)**, so a player who wants the turn counter keeps it. The wasm getters
for single status fields are replaced by one status export.

### Part 5. Save and restore

`S` asks "Really save?" and, on yes, the session returns the saved game as
bytes and ends. The envelope holds a magic string, a format version, the crate
version, the world's save JSON (with its RNG and map memory) and the session
state that matters to play (message history, pending count). Restoring
rejects other versions with a clear message and greets with C's "welcome back"
line. The terminal keeps one save per character name in its data directory and
deletes it after a successful restore, as C does. The browser keeps one save
per name in local storage, also deleted on restore. Tests: save at turn N,
restore and play M more steps gives the same fingerprint as N+M steps without
saving; a save from before M2's new hero fields still loads.

### Part 6. M1 leftovers

- The engine supplies `--More--` and "Not carrying anything."; the browser's
  copies go.
- `.` and `s` answer a direction prompt with "self" (C `NHKF_GETDIR_SELF`,
  `NHKF_GETDIR_SELF2`), through the generated key table.
- The old canvas path (`get_canvas_render_data_json`, `web/js/game.js`) is
  removed if the site does not load it, or draws from `Screen` if it does.
- `look_here` and `check_here` get C's blind branches; `^P` shows C's packed
  previous lines.
- The fourth column of `parity/flow-ui.md` section A is refreshed by a chore at
  the first wave gate.
- The welcome message is C's text from the engine, with the role's greeting
  ("Velkommen …, welcome to NetHack!  You are a neutral human Valkyrie."). The
  game's name stays "NetHack" in it, since 5.0 hard-codes it **(call)**; the
  terminal's own welcome text goes.

### Part 7. Order of work

Lanes own files:

| Lane | Owns |
|---|---|
| Oracle | `scripts/oracle/`, `tests/oracle/` |
| Sim | `crates/nethacked-{sim,core,data,types,dungeon,arena}`, `data/`, `scripts/extract/{c_tables,gen_rust}.py`, `Cargo.lock`, the golden test, `crates/nethacked-i18n/src/hero.rs` (new) |
| Agent | `crates/nethacked-agent` (not the golden test), the rest of `crates/nethacked-i18n` |
| Terminal | `crates/nethacked-tui` |
| Browser | `crates/nethacked-wasm`, `web/play`, `web/js`, `web/index.html`, `scripts/build-cf.sh` |
| Chores | `docs/` |

The sim lane only adds public API. A sim change that would break a caller in
another lane's crate stops and reports instead.

A slice may depend on a slice in another lane. Before dispatching it, the
orchestrator merges that lane's branch into the dependent lane's worktree; the
files are disjoint, so the merge is clean.

| Wave | Sim | Agent | Oracle, frontends |
|---|---|---|---|
| 0 | S0a seam (Sonnet) → S0b tape, replay harness, door (after O1) | A0a save and restore → A0b leftovers, welcome, text pages | O1 kit and traces · W0 old canvas path |
| 1 | S1a death path and endings state → S1b attributes → S1c experience | A1a endings flow, quit, score (after S1a) → A1b status line (after S1c) | T1, W1: save, restore, welcome, pages, engine strings |
| 2 | S2a turn loop, regeneration, O4 → S2b occupations | A2 repeat counts (after S2b) | T2, W2: status line, endings, high-score storage, dumplog |
| Review | | | R, one repair pass per lane, wave chore, pull request |

About 18 slices, three wave chores and one review. Engine slices are Opus
except S0a, which is mechanical; the review runs on Fable.

**Goldens.** The fingerprints hash event logs, so a new message moves them as
much as a new draw. The sim slices of waves 1 and 2 (S1a, S1b, S1c, S2a, S2b)
may change them: each updates the expected values on its lane branch, so the
branch stays green, and lists the old and new values and the cause in its
report. Any other slice that changes one has a bug. The pull request into
`main` is the single golden update and lists every cause. (`docs/workflow.md`
is reworded to say "slices" for this.)

## Exit

The roadmap's M2 exit ("Experience and Attributes rows ✅, flow-ui section B
✅") includes rows whose missing part the roadmap itself assigns to later
milestones. M2's exit is therefore stated row by row **(call)**, and the
roadmap is corrected to match:

- hero.md **Experience**: all seven rows ✅.
- hero.md **Attributes**: "St/Dx/Co/In/Wi/Ch tracked", "Exercise / abuse",
  "Attribute gain/loss" ✅ ("Luck timeout" already is). "Str/Dex to-hit and
  damage" and "Carry capacity" stay 🟡 for two-handed and dual scaling and
  equipment (M3) and polymorph forms and riding (M7); "Luck value" stays 🟡
  for its sources (M7); "Moon phase" stays for M8.
- hero.md **Starting character**: "Starting HP" and "Starting Pw" ✅.
- hero.md "HP regeneration" and "Energy regeneration" ✅ ("HP regeneration" may
  stay 🟡 only for polymorphed forms, M7).
- flow-ui.md **B**: all rows ✅ except "Main turn loop" (🟡, monster speed, M5),
  "Bones on death in a real game" (🟡, M8) and "Ascension ending" (🟡: the
  ending is C's, but it is reached by the DL1 shortcut until the Planes, M6).
  "DYWYPI" may stay 🟡 only for full enlightenment and the overview (M8).
- flow-ui.md **C**: all "Status:" rows ✅ from the engine; "conditions" may
  stay 🟡 for conditions the sim does not track yet, each named.
- Replay tests exist for the door, level gain and loss, the potions of gain
  level, gain ability and restore ability, the wraith corpse, resting turns and
  exercise.

### Exit after the closeout (2026-12-11)

v0.5.0 shipped with 11 of these rows 🟡. The closeout wave closed every part
the engine can hold. Checking each remaining part against the engine showed it
needs a source that does not exist yet: an item, a monster field, or a system
that a later milestone brings. Those parts move to that milestone, and each row
stays 🟡 with a note naming it **(call)**. A row goes ✅ when its milestone
lands.

| Row | Moved on | To |
|---|---|---|
| hero "Level loss / drain" | drain resistance (artifacts, polymorph forms) | M7 |
| hero "Potion/wraith gain level" | the vault ceiling (vaults), the Planes' ceilings, teleport regions in generated levels | M5, M6 |
| hero "Exercise / abuse" | the sites of actions the engine lacks: engulfing, seduction, being held, wounded legs (M5); eggs (M4); prayer, corpse effects, overeating, lycanthropy, silver (M7) | M4, M5, M7 |
| hero "HP regeneration" | the Regeneration intrinsic and the sleep bonus (rings, amulets); the eel form (polymorph) | M3, M7 |
| hero "Energy regeneration" | Energy_regeneration and Magical_breathing (amulets, artifacts) | M3, M7 |
| flow-ui "Occupations" | mimics, hiders and sleeping monsters (M5); rotten food (M4) | M4, M5 |
| flow-ui "Death cause" | shopkeeper names, invisible, named and imitating monsters, the high priest (M5); hallucinated names (M8) | M5, M8 |
| flow-ui "Life saving" | the sickness cure (M7); releasing a holder (M5) | M5, M7 |
| flow-ui "Score" | artifact points (M7); pets that escape with the hero (M5) | M5, M7 |
| flow-ui "Dumplog" | a caster's spell lines and the Skills section (M7); the gamelog and the start time (M8) | M7, M8 |

"Status: hunger" closes in the wave ("Fainted").

## Done when

- The exit rows above are as stated, each ✅ with its test, or 🟡 with only
  the parts listed under "Exit after the closeout" missing.
- `tests/oracle/traces/` and the replay tests are committed; CI runs the
  replay tests and nothing from C.
- A game can be played from the welcome message to the tombstone and the
  high-score list, and saved and restored, in the terminal and in the browser;
  each lane's report says how it was exercised.
- The pull request lists the golden changes with their causes.
- One review is done and its findings are fixed or listed.
- v0.5.0 is released and the site deployed from the tag.

## Risks and what would change the plan

- C scenario setup may not reach a state a test needs (attributes cannot be
  set from Lua). The header-copy workaround covers attributes; if another gap
  blocks a scenario, that mechanic gets a hand-written test and stays 🟡.
- Whole-turn replay (O4) may expose draws that Rust makes and C does not, or
  the reverse, outside M2's code. They are reported, not chased; the turn
  replay then covers the turns it can.
- Two engine lanes depend on each other mid-wave. If a cross-lane merge
  conflicts, ownership was broken: the orchestrator stops and asks.
- Save files written during M2 development are not promised to load in v0.5.0;
  the version check refuses them cleanly.

## Left to the builder

Type and field names, the trace line format, the tape's API, the envelope's
field names, where the terminal's data directory is, how a frontend draws a
text page, test names, and which C end types the engine can actually reach.
