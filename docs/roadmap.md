# NetHackED Roadmap

*NetHackED — from Yemelianov (Emelyanov Dmytro)*

## Where NetHackED stands

NetHackED is a partial reimplementation of NetHack 5.0 in Rust. The [parity tables](parity/README.md) compare it with the C source feature by feature, with evidence for every row. At the 2026-10-05 baseline, 542 player-visible features were audited:

| ✅ Present | 🟡 Partial | ❌ Missing | ❔ Unsure |
|---:|---:|---:|---:|
| 58 (11%) | 175 (32%) | 306 (56%) | 3 |

Content coverage at the same baseline:
- 383 of 383 monster species as data (generated from `monsters.h`), although most monster behaviour is still missing;
- all 440 object types and 33 artifacts as data (generated from the C source), most without effects yet;
- 9 of 13 roles;
- 85 commands in C, of which 7 work as in C.

What already works well:
- a deterministic engine with save-compatible state and replayable seeds;
- C-faithful melee dice, peacefulness and alignment rules;
- the invocation endgame;
- rule packs that are byte-identical between the CLI and the browser;
- browser, terminal, MCP, JSON-RPC and GraphQL frontends;
- Lean 4 models of selected mechanics. They are machine-checked but not formally linked to the Rust code.

The roadmap below orders the remaining work by what a player notices first. Each milestone is defined by the parity-table rows it must turn green.

## Full-parity planning update — 2026-10-06

The initial counts above are historical. The checked-in parity summary has changed, and recent repairs are not fully reconciled with all rows. See the [full-parity scope and execution map](plans/2026-10-06-full-parity.md) for evidence limits, complete workstreams, dependencies and the first ten bounded units. This update preserves the M1–M8 milestone order; no current overall completion percentage or schedule is claimed.

## Rules this roadmap follows

1. **The tables are the source of truth.** A feature is ✅ only when its row says so, with Rust evidence and a test that encodes the C behavior. The README and release notes never claim more than the tables.
2. **Every change cites C.** Changed Rust functions cite `file.c:line` in the NetHack 5.0 tree. Where the engine deliberately differs, the gap goes into "Known divergences" in [formal-mechanics-spec.md](formal-mechanics-spec.md) and the row stays 🟡.
3. **Determinism is kept on purpose.** The golden determinism fingerprints change only when a milestone changes mechanics, such as new RNG draws. That change is stated in the pull request and the release notes.
4. **Old saves and packs keep loading.** New state fields use `#[serde(default)]` with a load test, and renamed formats keep a reader for the old one.
5. **Each milestone is a release.** It ships as a minor version. The release notes give the before and after counts from `scripts/parity-summary.py` and list the rows that changed.
6. **Status is updated in the same PR.** A PR that changes behavior updates its rows and the summary, and CI checks that the summary matches the tables.

## Done

| Release | What it delivered |
|---|---|
| v0.1.0 | Engine, frontends and Lean 4 models baseline |
| v0.2.0 | Fidelity D1–D3: C data tables for monsters, items and pantheons; C monster attack resolution; `peace_minded`; per-role alignment records; `set_malign`; kill-based alignment and god anger. Rule packs P1. |
| v0.3.0 | Renamed to NetHackED; browser terminal at [nethacked.yemelianov.dev](https://nethacked.yemelianov.dev/); rule pack manager and editor; `install`/`list`/`info` |
| v0.4.0 | M1 core loop ([PR #25](https://github.com/dmytro-yemelianov/NetHackED/pull/25)): one mechanics core and one command API for the terminal and the browser; map memory per level; C glyphs; `:` `;` `/`; `^P`; doors block diagonal moves; the C logic map. Also: monsters, objects and generation from C data; hero damage-type handlers; attributes and experience from C role tables; full Ukrainian UI in the browser terminal; pixel renderer from [pixel-ssh](https://github.com/dmytro-yemelianov/pixel-ssh); this roadmap and the parity tables. |
| v0.5.0 | M2 hero progression and endings ([PR #28](https://github.com/dmytro-yemelianov/NetHackED/pull/28)): the C oracle (28 traces from the real C game, replayed draw by draw in CI); C's dice on one ISAAC64 stream; death, life saving, escape and quit as C; attributes, exercise, experience, rank titles, starting HP and Pw; C's turn loop with regeneration, hunger and random monsters; occupations and repeat counts; DYWYPI, tombstone, high scores and dumplog; the status line from the engine; save and restore in the terminal and the browser. Exit met in part: 11 exit rows stay 🟡 (see [status](status.md)). |
| v0.5.1 | M2 closeout ([PR #30](https://github.com/dmytro-yemelianov/NetHackED/pull/30)): fainting and C's hunger state with Weak's Str loss; exercise at monster-hit sites; occupation interrupts; life saving's helplessness; ghost and priest killers; valuables in the score; `fixup_death`; the dumplog's end time. Each part still missing is assigned to a later milestone. |
| v0.6.0 | M3 equipment ([PR #32](https://github.com/dmytro-yemelianov/NetHackED/pull/32)): C's properties (`u.uprops`) and worn slots; armor, rings and amulets with C's delays and effects; wielding, two weapons and the quiver; weapon skills and `#enhance`; throwing and firing (`dothrow.c`); encumbrance; C's starting kits. Parity 84 → 122 ✅ of 543. |
| v0.7.0 | M4 identification and items ([PR #33](https://github.com/dmytro-yemelianov/NetHackED/pull/33)): looks shuffled for each game and what the hero knows of each object; C's names (`xname`, `doname`) with articles, plurals and their Ukrainian forms; objects created as `mksobj` and `mkobj` create them; stacks, letters and weights of the pack; the wishing parser; scrolls, potions, wands and the altar that identify; `\`, the backtick, `I`, `C`, `#name`, `#adjust`, the pick-up menu; questions inside an action; the tty menu window in the terminal and the browser, with touch controls. Parity 122 → 131 ✅ of 543. |
| v0.8.0 | M5a living monsters, part 1 ([PR #34](https://github.com/dmytro-yemelianov/NetHackED/pull/34)): the monsters' turn as C's (`movemon`, `dochug`, `m_move`); birth with groups, weapons and inventory; death, corpses, drops and `grow_up`; migration between levels; C's sight with the `I` of an unseen monster and mimics that give nothing away; the pet's `makedog`, `dog_move`, eating and apport, with a pet picker and `C` in both frontends; the turn replay of C's monster traces, 881 commands draw by draw. 6 of the 36 exit rows ✅, 30 🟡 moved on to M5b–M8 (owner, 2026-12-18) |
| v0.9.0 | M5b monsters' attacks ([PR #35](https://github.com/dmytro-yemelianov/NetHackED/pull/35)): every melee attack type of `mattacku` and `mattackm`; rays, breath and explosions; missiles, spit and knockback; theft and seduction; engulfing, gazes and passive counter-attacks; the items monsters use (`muse.c`); were creatures, monster spells, demons and minions; the Wizard of Yendor and long worms; C's whole call graph (clang) joined to the engine (`syn`), so every C function has a port or an owner and every observable call of a port is made or owned. 13 of the 60 exit rows ✅, 47 🟡 moved on to M5c–M8 (owner, 2026-12-20) |
| v0.10.0 | M5c shops, temples and vaults ([PR #40](https://github.com/dmytro-yemelianov/NetHackED/pull/40)): C's ordinary level with its doors, corridors and vault; shops by type with their stock, keepers and names; the bill, prices, paying, selling, credit and usage fees; damage and its repair, theft and the Keystone Kops; temple priests, their donations and wrath; the vault's guard and his corridor; `#chat` and the level's sounds; running, travel and `lookaround`; every question of these in the terminal, the browser and the APIs. Parity 145 → 149 ✅ of 543: 6 of the 47 exit rows ✅, 41 🟡 with open items of M6 to M8; 18 of the 41 were planned ✅ and moved on (owner, 2026-12-22) |
| v0.11.0 | M6a traps and terrain ([PR #49](https://github.com/dmytro-yemelianov/NetHackED/pull/49)): C's traps of every type for the hero, monsters and objects; water, lava and ice; fountains, sinks, thrones and graves; digging; teleport, level teleport and falling; locks, `#force` and `#untrap`; gas clouds; MCP over HTTP. Parity 149 → 150 ✅ of 543: 2 of the 29 exit rows ✅, 27 🟡 with open items of M6b to M8 |
| v0.12.0 | M6b levels ([PR #63](https://github.com/dmytro-yemelianov/NetHackED/pull/63)): C's `dungeon.lua` and level files read as they are by our own Lua interpreter (`nethacked-lua`), checked against 229 records of the real C game; branches, special and themed rooms, mazes, the special levels, Gehennom and the planes, the Quest's levels and texts. Parity 150 → 177 ✅ of 543. |
| v0.13.0 | M6c the endgame, and the handbook H1 ([PR #69](https://github.com/dmytro-yemelianov/NetHackED/pull/69)): the drawbridge that opens, closes and falls; all of `music.c` with the passtune; the invocation; the Planes with their fumaroles, bubbles and clouds; the guardian angel, the rival adventurers and the offering of the Amulet, the only way to win; the scroll of charging; `#loot` and `#tip`; the handbook with its price calculator, on a page and as MCP resources. Parity 177 → 183 ✅ of 543. |
| v0.14.0 | M7a magic ([PR #80](https://github.com/dmytro-yemelianov/NetHackED/pull/80)): spells with C's failure and forgetting; prayer, sacrifice, altars, gifts and crowning; the rest of wands and potions; engraving and the magic marker; the hero's change into another form and back; the host's clock; the handbook's calculators of spell failure and prayer. Parity 183 → 212 ✅ of 543. |
| v0.15.0 | M7b characters ([PR #84](https://github.com/dmytro-yemelianov/NetHackED/pull/84)): all thirteen roles and C's choice of role, race, gender and alignment in the terminal and on the page; food, tins and what corpses give; lamps, candles and oil; digging with a wand; artifacts and `#invoke`; every scroll, genocide and detection; the first-person view's deaths. Parity 212 → 234 ✅ of 543. |
| v0.16.0 | M7c forms, riding and tools ([PR #92](https://github.com/dmytro-yemelianov/NetHackED/pull/92)): the fight in another form and `#monster`; what each form can wear, lift, eat and pass; saddles and `#ride`; the leash, whistles and stethoscope; towels, grease, figurines, traps set by hand, horns, the whip, pole-arms and the grappling hook; the Quest's speakers. M7 is complete. Parity 234 → 251 ✅ of 543. |

## Milestones

Size is a rough guide to effort: **S** is days, **M** is about a week, **L** is a few weeks, **XL** is longer. Each milestone gets a spec and a plan in `docs/superpowers/` before work starts.

### M1 — Playable core loop · M · v0.4.0

**Goal.** The game reads and controls like NetHack.

**Scope:**
- map memory, so explored tiles stay drawn;
- item prompts in the terminal (`What do you want to eat? [a-c or ?*]`), the same as the browser;
- look commands `;` `:` `/` and "You see here";
- message history `^P`, and every message shown, not just the last;
- monsters and objects drawn with their C glyphs, not the first letter of their name;
- doors blocking diagonal moves;
- the `z` command choosing which wand to zap.

**Exit criteria.** The matching rows in [flow-ui.md](parity/flow-ui.md) sections A and C, and the map memory row in [objects-dungeon.md](parity/objects-dungeon.md), are ✅. Both frontends behave the same way. Vision (line of sight) is not in M1's scope and stays 🟡.

**Result (2026-12-10, [PR #25](https://github.com/dmytro-yemelianov/NetHackED/pull/25)).** Met in part. Map memory (flow-ui), monster glyphs, `;` and diagonal doors are ✅. `:`, "You see here", `/`, Farlook, `^P`, `z` and the objects-dungeon map memory row stay 🟡, each with its gap on the row. The open items are listed in [status.md](status.md).

### M2 — Hero progression and endings · L · v0.5.0, closeout v0.5.1 (exit in part)

**Goal.** The hero grows, and a game ends the way NetHack's does.

**Scope:**
- experience points and level gain or loss with HP and Pw growth (`exper.c`);
- natural HP and Pw regeneration;
- attributes St/Dx/Co/In/Wi/Ch with Str bonuses to hit and damage and a carry-weight limit (`attrib.c`);
- the full status line: Xp level, attributes, encumbrance, and the conditions blind, confused, stunned and hallucinating;
- cause of death, `disclose()` (DYWYPI: possessions, attributes, vanquished, genocided, conduct, overview), the tombstone (`rip.c`), score and the high-score list (`topten.c`);
- ascension ending the game;
- save and restore.

**Exit criteria.** Stated row by row, because some of these rows' missing parts belong to later milestones ([design](superpowers/specs/2026-12-10-m2-progression-endings-design.md)):
- [hero.md](parity/hero.md) "Experience": all seven rows ✅; "Starting HP" and "Starting Pw" ✅.
- hero.md "Attributes": "St/Dx/Co/In/Wi/Ch tracked", "Exercise / abuse" and "Attribute gain/loss" ✅. "Str/Dex to-hit and damage" and "Carry capacity" stay 🟡 for two-handed and dual scaling and equipment (M3) and for polymorph forms and riding (M7). "Luck value" stays 🟡 for its sources (M7), and "Moon phase" waits for M8.
- [flow-ui.md](parity/flow-ui.md) section B: all rows ✅ except "Main turn loop" (🟡, monster speed, M5) and "Bones on death in a real game" (🟡, M8). "DYWYPI" may stay 🟡 only for full enlightenment and the overview (M8).
- flow-ui.md section C: every "Status:" row ✅, drawn from the engine. "conditions" may stay 🟡 for conditions the engine does not track yet.
- After v0.5.0 a closeout wave closed what the engine can hold. The parts that need a later source moved to that milestone, and their rows stay 🟡 until it lands; the [design](superpowers/specs/2026-12-10-m2-progression-endings-design.md) lists each part and its milestone ("Exit after the closeout").
- Replay tests against recorded C traces exist for the door, level gain and loss, the potions of gain level, gain ability and restore ability, the wraith corpse, resting turns and exercise.

Golden fingerprints are updated on purpose; the pull request lists each cause.

### M3 — Equipment · L · v0.6.0

**Goal.** What you carry is not what you wear.

**Scope:**
- wear, take off, put on and remove;
- rings and amulets added to the catalog, with their properties: magic resistance, reflection, free action and others;
- item properties granting intrinsics;
- encumbrance;
- a throw command with launchers and multishot (`dothrow.c`).

**Exit criteria.** [hero.md](parity/hero.md) "Armor and accessories" and "Wielding" rows are ✅. Ring and amulet coverage reaches C's 28 and 13.

### M4 — Identification and items · L · v0.7.0 (exit in part)

**Goal.** Bring back the identification game.

**Scope:**
- shuffled appearances and per-game knowledge (`o_init.c`);
- the discoveries list `\` and its class list `` ` ``;
- names with BUC, enchantment, erosion and charges, plus stacks and quantities (`objnam.c`);
- random loot with BUC and enchantment rolls (`mkobj.c`);
- container contents;
- a wishing parser with C's enchantment cap and quantities.

**Exit criteria.** The identification, naming and generation rows in [objects-dungeon.md](parity/objects-dungeon.md), stated row by row, because some of their missing parts belong to later milestones ([design](superpowers/specs/2026-12-11-m4-identification-design.md)):
- ✅: "Randomized appearances", "Object stacking/merging", "BUC at creation", "Initial enchantment/charges", "Container contents at creation".
- 🟡 "Discoveries list": artifacts (M7) and the prices shopkeepers name (M5).
- 🟡 "Per-object knowledge flags": five of the ten `learnwand` sites of `zap.c`, with the effects of their wands (M7).
- 🟡 "Object naming": unpaid and price marks (M5), lit and leash marks (M7).
- 🟡 "Pluralization, articles, quantities": the fruit test and hallucinatory names in `the` (M8).
- 🟡 "#name / #call": monsters (M5) and artifact names (M7).
- 🟡 "Wishing parser": artifacts by name (M7). "Wish restrictions": the refusal of quest and existing artifacts, with its draw (M7).
- 🟡 "Random object generation on levels": the placement of `mklev.c` (M6).

Golden fingerprints are updated on purpose; the pull request lists each cause.

### M5 — Living monsters · XL

**Goal.** Monsters act like NetHack monsters.

**Three releases** (owner, 2026-12-13): M5 is too much for one release. The
C lines are counted over whole functions of the C source. The
[call clusters](parity/call-clusters.md) showed 17,870 when M5 was split, because
they hold only functions that draw, print or ask and leave out those the engine
cites; the page counts what is still open, so its figure falls as the releases land.

| Release | Part | What it holds | C lines |
|---|---|---|---:|
| v0.8.0 | [M5a](superpowers/specs/2026-12-13-m5a-monsters-design.md) | how monsters move, wake, appear and grow; what the hero sees; the pet | 16,239 |
| v0.9.0 | [M5b](superpowers/specs/2026-12-19-m5b-attacks-design.md) | monsters' attacks, their use of items, the Wizard of Yendor | 14,914 |
| v0.10.0 | [M5c](superpowers/specs/2026-12-20-m5c-shops-design.md) | shops, vault guards, temple priests | 7,874 |

Each part has its own specification, plan, branch review and pull request.

**Scope:**
- monster speed and regeneration;
- sleeping and waking monsters;
- monsters opening doors;
- monster inventory and wielded weapons, and monsters using items (`muse.c`);
- side effects for every `AD_*` damage type (poison, level drain, stoning, paralysis, theft, erosion, engulfing, exploding);
- generation by difficulty and ongoing spawns (`makemon.c`);
- the starting pet; pets taming, following on stairs, eating and fetching;
- shops with selling, price identification, Keystone Kops and usage fees;
- vault guards;
- the Wizard of Yendor and his harassment.

**Exit criteria.** The [monsters-combat.md](parity/monsters-combat.md) sections makemon, monmove, mhitu, muse, dog, shk, vault and wizard are ✅.

### M6 — Dungeon breadth · XL

**Goal.** The full NetHack dungeon.

M6 owns 25,806 lines of C that the engine does not have (2026-12-22), so it is
three releases, as M5 was:

| Release | Part | What it holds | C lines |
|---|---|---|---:|
| v0.11.0 | [M6a](superpowers/specs/2026-12-22-m6a-terrain-design.md) | traps and terrain on the levels the engine has: every trap type, water, lava and ice, fountains, sinks, thrones and graves, digging, teleport and falling, locks, `#force` and `#untrap`, gas regions | 14,548 |
| v0.12.0 | [M6b](superpowers/specs/2026-12-23-m6b-levels-design.md) | C's dungeon from `dungeon.lua` and every level file read as it is, Gehennom, the Castle, Fort Ludios, the towers and the planes among them; special rooms, themed rooms, mazes and caves, the dungeon overview | 13,623 |
| v0.13.0 | [M6c](superpowers/specs/2026-12-24-m6c-endgame-design.md) | what happens on those levels: the drawbridge that opens and breaks, the passtune, fumaroles, the moving bubbles and clouds, the invocation, the way into the planes, the guardian angel | 2,690 |

M6a comes first: the levels of M6b and M6c are full of the traps, doors and
furniture that it brings.

**Exit criteria.** The level, trap and branch rows in [objects-dungeon.md](parity/objects-dungeon.md) are ✅. Level definitions come from the C `dat/*.lua` maps.

### H1 — The handbook · after v0.12.0 (owner, 2026-12-23)

**Goal.** A page beside the game that answers what an item, a monster or a level is, and counts what a player would count by hand. It is generated, so it cannot drift from the engine.

- [x] **The base.** A generator writes the page's data from `data/nethack-5.0/*.toml` and the level files: every item, monster and artifact with C's numbers, and a search. No table is typed by hand.
- [x] **The ways.** The branches and special levels with the depths they can lie at, and what a level file always puts on them. How often an item or a monster turns up at a depth is counted over generated levels, with the number of levels and the seeds beside it.
- [x] **The price calculator.** From a price that a keeper asks or offers, charisma and what the hero wears: the items it fits. It calls the engine's own formulas (`shk/cost/price.rs`) through wasm; the page holds no copy of one.
- [ ] **Two languages,** names from i18n. A sentence on what an item does is written by people or checked by them, and marked where it is missing.
- [x] **Not in the game itself:** it is a spoiler. The page links to it, nothing in play opens it.
- [x] **For agents:** the same data as MCP resources, apart from the tools that play.
- [ ] **With M7, not before:** the chance that a spell fails, by role, armour and level; which effects add up, what resists what, how long an effect lasts; to-hit, damage and armour class in full.

It is a frontend card and holds up neither M6c nor M7. Released with v0.13.0. Left: the sentences on what an item does, a person's check of the Ukrainian, and the calculators of M7.

### M7 — Content breadth · XL

**Goal.** C's full catalogs and the remaining hero systems.

**Scope:**
- effects for the object types (all species and object types are done as data);
- all 13 roles, with race, gender and alignment choice and the full starting kits;
- spells with C failure rates and memory;
- weapon skills with practice and `#enhance`;
- prayer fixing troubles;
- corpse effects and intrinsics;
- polymorph and lycanthropy;
- the timed afflictions (stoning, sliming, sickness, strangulation, levitation);
- riding with a saddle;
- artifacts with their targets and `#invoke`.

**Releases** (owner, 2026-12-24; [design](superpowers/specs/2026-12-24-m7-content-design.md)): v0.14.0 spells, prayer, sacrifice, the rest of wands, potions and engraving; v0.15.0 roles and character choice, food, artifacts and `#invoke` (the kick is on `main` already); v0.16.0 polymorph, lycanthropy, `#monster`, riding. The parts are ported in parallel on one branch.

**Exit criteria.** The content coverage table in [parity/README.md](parity/README.md) shows 100% for monsters, objects and roles, and the remaining [hero.md](parity/hero.md) sections are ✅.

### M8 — Text, flavor and meta · M

**Goal.** The parts that make NetHack NetHack.

**Scope:**
- rumors and fortune cookies;
- Oracle consultations;
- the full quest text (`questpgr.c`);
- moon-phase and Friday-13th luck (`calendar.c`);
- `#overview` and enlightenment;
- conduct and achievement display;
- options;
- bones on every frontend.

**Exit criteria.** [flow-ui.md](parity/flow-ui.md) sections D and F are ✅.

## Order and dependencies

```
M1 core loop ──► M2 progression & endings ──► M3 equipment ──► M4 identification
                                    │                                  │
                                    └──────────► M5 living monsters ◄──┘
                                                       │
                                     M6 dungeon breadth ◄┘ ──► M7 content breadth ──► M8 flavor
```

- M2 depends on M1's message and status plumbing.
- M3 needs M2's attributes for encumbrance and to-hit.
- M4 builds on M3's item properties.
- M5's monster inventory reuses M4's object generation.
- M6 levels need M5's generation by difficulty.
- M7 widens every catalog that M3–M6 make work.

Small fixes can land in any order.

## Out of scope for now

- Multiplayer and tournament servers, beyond the existing agent APIs.
- Interface options with no gameplay effect, such as window ports and curses layout options.
- Formal links between the Lean models and the Rust code. The Lean models stay as specifications and a basis for property tests.

## Changing this roadmap

Reorder milestones only through a pull request that edits this file and states why. Re-run the parity audit before each milestone release, so the tables catch regressions as well as progress.
