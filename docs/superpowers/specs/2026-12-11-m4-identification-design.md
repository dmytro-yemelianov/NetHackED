# M4: identification and items, with C's object knowledge

Status: design, 2026-12-11, written while M3 finishes (`feat/m3` at `94dad66`). Plan: [m4 plan](../plans/2026-12-11-m4-identification.md).
Roadmap: [M4 — Identification and items](../../roadmap.md#m4--identification-and-items--l).

## Intent

M3 let the hero wear and wield what they carry. In M4 the hero no longer knows
what they carry. A new game shuffles the looks of potions, scrolls, rings, wands
and the rest. A ring is "a granite ring" until it is put on and shows itself, a
dagger is "a dagger" until its enchantment is known, and three daggers picked up
one by one become one stack. Loot is rolled as C rolls it, and a wish for
"3 blessed +2 daggers" is read as C reads it.

The owner's standing goal is a game indistinguishable from NetHack 5.0, with each
mechanic checked against C. M4 keeps M3's way of working:
- read C through the logic map;
- take texts from `logic-messages.tsv`;
- check against C oracle traces and tables;
- start each batch from a generated engine map;
- review with a find-then-refute Workflow.

## What was measured (2026-12-11, `feat/m3` at `94dad66`)

**Engine** (`crates/nethacked-{arena,sim,core,data,i18n,agent}`, excluding the
disabled `owner_persistence` runtime):
- **The object record.** `ItemRecord` (`crates/nethacked-arena/src/lib.rs`) holds a name, class, BUC, one enchantment byte, one erosion byte, `proofed`, `quantity`, `poisoned`, `locked`, `trapped` and `trap_known`. It has no C `o_id`, none of the knowledge bits (`known`, `dknown`, `bknown`, `rknown`, `cknown`, `lknown`), no second erosion kind, no grease, no inventory letter and no user-given name.
- **Per-game knowledge.** There is none. No code shuffles appearances, and every type shows its true name. `nethacked-core` (`identification`, deleted by Z1) is a lattice nothing reads.
- **Names.** Object names are built in six places:
  - `crates/nethacked-i18n/src/weapons/objnam.rs` (`xname`, `doname` with the worn phrase, over `ObjName { name, quan, spe }`, which holds the true name only);
  - `crates/nethacked-i18n/src/weapons/{throw,wield,skip}.rs` and `worn_menus.rs` (21, 10, 3 and 2 uses of `ObjName`; `throw.rs` has its own `doname2`, `mshot_xname` and `the`);
  - `crates/nethacked-sim/src/wear/names.rs` (its own `xname` with "pair of" and "set of", `doname`, `prinv_worn`);
  - `crates/nethacked-sim/src/wield/names.rs` (`prinv`, the letter by carried index);
  - `crates/nethacked-agent/src/naming.rs` (a private copy);
  - `item_line` in `crates/nethacked-agent/src/command.rs` (the `i` list: no quantity, an old worn suffix).
  The agent crate builds `ObjName` too (`messages.rs`, `naming.rs`). The article and plural helpers (`an`, `makeplural` in `crates/nethacked-i18n/src/lib.rs`) cover regular words only. `wear/names.rs` already has `xname(&self)`, `an_xname`, `the_xname` and `doname(&self)` on `SimulationWorld`, with 8 callers, all in `wear/` (M3 merged `prinv_worn` into `wield/names.rs`'s `prinv`, commit 9a55eef).
- **Generation.** It lives in the data crate (`crates/nethacked-data/src/{item_init,containers,generation}.rs`) behind `rn2` closures and context structs. It covers a part of `mksobj_init` through 13 hand-made profiles (`ItemInitProfile`, chosen in `scripts/extract/gen_rust.py`). It has no food case, no erosion or grease rolls, and no `next_ident` draw (only `splitobj` draws it, in `crates/nethacked-sim/src/wield/split.rs`).
- **Stacks.** Nothing merges. Pickup moves one whole object (`handle_pickup`, `crates/nethacked-sim/src/actions/inventory.rs`); inventory letters are the carried index.
- **Wishing.** `handle_wish` (`crates/nethacked-sim/src/actions/items.rs`) needs a carried wand of wishing, parses only BUC and `+N`, matches the name exactly, ignores a count and drops the object on the floor.
- **M3's markers.** 78 comment lines in 31 files name M4 as the owner of something M3 left out (`git grep -n 'M4)' crates`), most of them `// not modelled: ... (M4)` in `crates/nethacked-sim/src/wear/`.

**Data.** `data/nethack-5.0/objects.toml` already holds `appearance` (C `OBJ_DESCR`) for 324 of the 463 objects (255 distinct looks) and C's bit flags. Its flag `no_name_known` is misnamed: it is C's `nmkn` bit, set on exactly the 139 objects that have no appearance, so it means the name is known from the start. `gen_rust.py` emits neither appearances nor the `mergeable`, `uses_known`, `charged`, `no_wish` and `tough` bits. `ItemKindId` (473) is not C's `objects[]` index: it keeps the 440 named objects and then 33 `ART_*` kinds (`gen_rust.py:287-288`), and the 23 unnamed objects (scroll labels SC01 to SC20 and wand looks WAN1 to WAN3) have no kind, although C shuffles them (o_init.c:293-309).

**Parity and coverage** (generated):

| Measure | Now |
|---|---|
| objects-dungeon.md, the 13 M4 exit rows | 1 ✅ / 5 🟡 / 7 ❌ |
| `o_init.c` mechanics functions referenced / tested | 0 / 0 of 7 (27 functions) |
| `objnam.c` | 2 / 1 of 9 (87 functions) |
| `mkobj.c` | 7 / 3 of 23 (99 functions) |
| `invent.c` | 12 / 3 of 37 (119 functions) |
| `pickup.c` | 8 / 5 of 32 (66 functions) |
| `do_name.c` | 0 / 0 of 12 (55 functions) |

The second column is from `logic-coverage.md`. Only 9 of `objnam.c`'s 87 functions make a draw or print a message, so the logic index, the call clusters and `engine_map.py --size --card` do not see the naming code. Sizes in this spec and the plan are C lines from `engine_map.py`'s own resolver over each card's function list (index or C source).

**Size.** The functions M4 ports are about 11,240 C lines: 4,898 in wave 1, 5,309 in wave 2 and 1,035 in wave 3 (M3: 11,164; the first draft had 11,100, before the review moved functions between cards). `docs/parity/call-clusters.md` shows 3,627 lines in 9 M4 clusters, because it lists unported mechanics functions only.

**C facts the plan rests on** (each read in the source):
- `newgame` (allmain.c:766) runs `init_objects()` (allmain.c:783) before everything else, `mklev()` at allmain.c:807, `u_init_inventory_attrs()` at allmain.c:816 and `u_init_skills_discoveries()` at allmain.c:824. So C makes the kit after the first level. Finding F26 says the opposite; see *Risks*.
- `init_objects` (o_init.c:151) sets the gem probabilities and colors, then calls `shuffle_all()` (o_init.c:230), then draws `rn2(2)` for the wand of nothing's direction (o_init.c:234).
- `shuffle` (o_init.c:113) swaps the description, toughness and color of two types, and the material when asked, with at least one `rn2` per unknown type (o_init.c:129).
- `mksobj` (mkobj.c:1179) takes its `o_id` from `next_ident()` (mkobj.c:1187), which draws `rnd(2)` (mkobj.c:521), before `mksobj_init` rolls anything. Every object creation therefore moves the RNG.
- `mksobj_init`'s food case makes two of most foods one time in six (mkobj.c:970-972). This is finding F25.
- `discover_object` (o_init.c:454) exercises Wisdom (o_init.c:483) when the hero is credited. This is finding F56.
- `xname_flags` marks an object as seen through `observe_object(obj)` (objnam.c:628): naming changes knowledge.
- A wish's count is kept only when `d.cnt < rnd(6)` or the type is one C allows in bulk (objnam.c:5073-5077). For armor, weapons, weapon-tools and charged rings wished with a sign, C draws `rnd(5)`; `d.spe` becomes 0 when it is over both that draw and the rolled `spe` of the object (objnam.c:5099-5103), and a wish over +2 with bad Luck turns `d.spesgn` negative (objnam.c:5104). Other classes draw nothing and are capped at the rolled value (objnam.c:5106-5116). Wizard mode skips the count test (objnam.c:5073) and the whole enchantment rule (objnam.c:5097), and takes the other side of every other `wizard` test of `readobjnam` too (Part 8).

**The oracle kit.** `obj.new` in C's Lua (`l_obj_new_readobjnam`, nhlobj.c:350) calls `readobjnam` for a string (nhlobj.c:360) and `mksobj` or `mkobj` for a table (nhlobj.c:370, nhlobj.c:375), and an object's `totable` lists every field M4 adds. C's Lua also exposes `makeplural`, `makesingular` and `an`. So C can be asked directly. Three limits: the kit records only between `log on` and `log off`, so the shuffle at process start is not recordable today; the kit runs in wizard mode, which skips the wish caps and the other `wizard` tests of `readobjnam`; and a scenario runs after `des.finalize_level()` with `moves` at 1, where C makes no erosion draw and every sack is empty (mkobj.c:180, mkobj.c:324), so those scenarios pass a turn first.

## Decisions already made (by the owner)

- Each milestone ships as a minor release. M4 is v0.7.0.
- Reviews run as a find-then-refute Workflow, on Fable. Until 2026-12-18 they run on Opus, because the Fable limit is spent (owner, 2026-12-12); from 2026-12-18 on they run on Fable again. This covers the plan review, every gate review and the final pass.
- Every plan, card and agent prompt uses the logic map, the message table, oracle traces and the engine map by default.
- Work runs in batches of two or three cards per agent, sized by C lines. `scripts/check-all.sh` runs once per batch.
- Opus only ports C into the engine. Sonnet does tools, frontends and mechanical work. Haiku does chores.
- Saves need no backward compatibility during development. No slice writes migrations or old-save tests.
- Goldens may move in mechanics slices. Each move names its old and new value and its cause, checked by reverting the change.
- The orchestrator merges its own PRs once CI is green.

## Owner decisions on execution (2026-12-11)

The owner approved four changes to how a milestone runs. M4 is the first to apply them.

1. **Review per gate, not at the end.** After each gate's merge a find-then-refute Workflow reviews only that gate's diff. Finders go one per touched area, and each finding gets a refuter in its own worktree, both on the review model (Opus until 2026-12-18, Fable from then on). A confirmed finding becomes a card in the next batch, or a small repair card run beside it. The final review keeps a short whole-branch pass and the PR.
2. **API and command cards are split in two.** M3's Commands batch took 187 minutes for 527 C lines, and its first edit came at 15 minutes, because each card mixed C prompt logic with wiring. From M4 on, an Opus card ports the C logic (`getobj` filters, prompts, texts, refusals) and a Sonnet card does the wiring (keymap, the MCP step enum, GraphQL, the wasm `TEXT_ACTIONS`, the agent fixtures). Each has its own model line.
3. **Briefs are generated.** A new tool, `scripts/plan/brief.py`, builds each agent's prompt from the card, the engine map or the API flow, the earlier reports' handoffs and the standard rules. The orchestrator dispatches every batch with its output.
4. **Staging for frontends and tests.** A dev-only `stage` text action in the agent stages items with a quantity, worn items, intrinsics and timeouts, a monster and skill slots. M4's frontend and test cards use it for live checks of identification states (an unidentified look, a known BUC, known charges), not scratch saves.

The brief generator and `stage` are built by Sonnet tool lanes before M4 starts; Prep checks that both are on `main`.

## Owner answers (2026-12-12)

The owner answered the five open questions of the first draft and one more. The plan applies each answer.

1. **Questions asked inside an action** (the identify menu, the wish's second try). The scroll of identify rolls how many items it identifies and then shows a menu, and a failed wish asks again (`makewish`). The engine cannot ask inside an action yet (M3 moved teleport control to M6 for this reason). *Answer:* M4 builds one pending-question state, used by the identify menu and the wish prompt; M6 reuses it.
2. **Ukrainian for the 255 appearance words.** *Answer:* a Sonnet card translates them in M4 (Y1), with the kit names of finding F30.
3. **The `\` key in the terminal.** *Answer:* `\` is C's discoveries list (`known`) and the backtick its class list (`knownclass`); the language switch keeps `L`. The backtick used to toggle the terminal's turn counter, which now needs another key (*Open owner questions* D). A0 rebinds the keys, so that `cargo test -p nethacked-tui` stays green.
4. **Naming monsters** (`do_mgivenname`, `christen_monst` and `alreadynamed`, 142 C lines; flow-ui.md "Name a monster / pet"). *Answer:* M5. C's `C` menu has six rows (`docallcmd`, do_name.c:499-548): `m` a monster, `i` and `o` an object in the pack or its type (only when the pack is not empty), `f` a floor object's type, `d` a type on the discoveries list, and `a` a level annotation (`donamelevel`, dungeon.c:2571). M4's menu leaves out `m` (M5) and `a` (M8, with `#overview`, roadmap M8), each with a `// not modelled` note.
5. **The old generator and the pack key `initialization`.** *Answer:* delete both. No backward compatibility during development: the key leaves `ItemDef`, the wire format, the schema and the docs, and a pack that still has it fails to load (the pack parser rejects unknown keys). Z1 does it.
6. **X0 and X1 on Sonnet.** *Answer:* by the model rule, since they port no C.

## Owner answers A–D (2026-12-12)

Each was a scope decision only the owner could make. Answered on 2026-12-12: A (a), B (a), C (a), and D `O` (C's options key toggles the `time` option until the M8 options menu).

**A. The engine has nine roles; C's knowledge lists cover thirteen.**
- *Facts.* `RoleId` has Valkyrie, Wizard, Barbarian, Rogue, Knight, Monk, Healer, Tourist and Archaeologist (`crates/nethacked-data/src/roles.rs:10-20`). Caveman, Priest, Ranger and Samurai are not roles of the engine. C's starting knowledge is 47 call lines (18 in `u_init_role`, u_init.c:637; 29 in `u_init_race`, u_init.c:792). The Cleric's BUC rule (`xname_flags`, objnam.c:629-630), the Samurai's Japanese names and the Samurai clause of `discover_object` need those roles. The roadmap gives all 13 roles to M7.
- *Options.* (a) M4 ports the lines of the nine roles and all of `u_init_race`; the four other roles' lines become `// not modelled: role not in the engine (M7)`; the naming view carries `cleric` and `samurai` flags that are false for every engine role, tested in the i18n table, not in the sim. (b) M4 adds the four roles first (kits, skills, pets, quests: M7's scope, a large card). (c) M4 ports all 13 roles' lines as unreachable code.
- *Recommended:* (a). It follows the roadmap, and (c) would carry code no test can reach.

**B. Items that packs add: do they take part in generation?**
- *Facts.* Room loot today is `Ruleset::room_item_definition` (`crates/nethacked-data/src/generation.rs:230`): it walks the ruleset's items, C ids first and then pack items in pack order, weighted by the pack-owned `ItemDef.generation_weight` (`ruleset.rs:255`). A pack item has `id: None`, so it has no `ItemKindId`, no row in C's `objects[]` and no `oc_prob`. The Knowledge rule reads probability only through X1's accessors. Tests that steer generation by `generation_weight`: `room_item_tests` in `crates/nethacked-sim/src/actions/stairs.rs` (from line 1267) and `crates/nethacked-sim/tests/corpse_recipe_attachment.rs`.
- *Options.* (a) X1's per-game state gets one row for each pack item after the C rows. Its probability starts from `generation_weight`, a pack's weight on a vanilla item replaces that item's starting `oc_prob`, `mkobj` walks C rows and then pack rows, and `mksobj_pack` runs the class's handler. (b) Packs lose generation in M4: pack items are never generated as loot until a later milestone, `generation_weight` is ignored, and the two tests above are rewritten.
- *Recommended:* (a). It keeps what packs can do today, at the price of rows in X0, X1, G1 and G2.

**C. Where the djinni's wish lives.**
- *Facts.* The djinni is in `handle_rub` (`crates/nethacked-sim/src/actions/items.rs:157`). When the lamp's wish comes up it gives a blessed scroll of identify (`items.rs:187-195`), not a wish. The exit rows of the spec list "Magic lamp rub / djinni (the wish)" as a row that moves with M4. D3 (lane `ident`) edits `handle_read` in the same file in wave 2.
- *Options.* (a) X2 moves `handle_rub` into the wish lane's new file `actions/wish.rs`, and Q2's one wish entry (`makewish`) is what the djinni's wish branch calls; the djinni's other outcomes stay as they are today. (b) The djinni stays as it is in M4 and gets its wish with the rest of the lamp in M7; Q2 serves the wand and the text action only, and that exit row stays 🟡.
- *Recommended:* (a). The row is in the exit list, and the move costs one function.

**D. The terminal's turn-counter key.**
- *Facts.* The backtick toggles the turn counter (`LocalKey::ToggleTime`, `crates/nethacked-tui/src/keys.rs:26`), and `~` toggles the experience points. Owner answer 3 gives the backtick to C's class discoveries list.
- *Options.* (a) `!`, which C uses for the shell escape and the engine does not offer. (b) An extended command (`#time`). (c) No key until the options screen (M8).
- *Answer:* `O`, C's options key (cmd.c:1780). Until the options menu of M8 it toggles the `time` option (optlist.h:762). A0 applies it.

## Goals, non-goals, anti-goals

**Goals:**
1. **Per-game object knowledge, C's.** One state holds what C keeps in its mutable `objects[]` and `disco[]`: the shuffled description, color, material and toughness of each type, `oc_name_known`, `oc_encountered`, the user's type name, the gem probabilities and the discovery order. `init_objects` fills it at game start with C's draws.
2. **Per-object knowledge, C's.** Each object carries `known`, `dknown`, `bknown`, `rknown`, `cknown` and `lknown`, an `o_id`, both erosion kinds, grease and its own name. `unknow_object` sets them at creation and `observe_object`, `discover_object`, `makeknown`, `set_bknown` and `fully_identify_obj` change them where C does.
3. **Starting knowledge.** `knows_object` and `knows_class` per role and race, and the kit's discoveries (`ini_inv_use_obj`).
4. **One naming implementation.** `xname_flags`, `doname_base` and their callers are ported once: appearances, "called" and "named", BUC with C's `implicit_uncursed` rule, enchantment, erosion words, charges, quantities, containers, "pair of" (finding F58). The five copies call it. English is exactly C's; Ukrainian is built from the same facts.
5. **C's English grammar:** articles, possessives, verb agreement, `makeplural` and `makesingular` with their exception tables.
6. **Generation as `mkobj.c`:** `mksobj`, `mksobj_init` for every class, `mkobj`'s class and type choice, `mkbox_cnts`, the erosion rolls, bless and curse, `weight`, and one `next_ident` counter. The starting kit and the room loot call it; class-only kit items take C's exact draws.
7. **Stacks as `invent.c`:** `mergable`, `merged`, `addinv` with C's inventory letters, `splitobj` and `unsplitobj`, `hold_another_object`; pickup by count (`carry_count`, finding F52) and the pickup menu.
8. **Wishing as `readobjnam`:** quantity, BUC, enchantment with C's caps, erosion and proofing words, appearances and alternate spellings, C's refusals; the wished object goes into the pack and merges.
9. **Discoveries and names:** the `\` and `` ` `` lists, `#name` and `C` for an object, a type and a floor object, and renaming from the discoveries list (rows `i`, `o`, `f` and `d` of C's `C` menu; `m` is M5 and the level annotation `a` is M8).
10. **Identification in play:** by use at every place M3 marked, on an altar (`doaltarobj`), and by the scroll of identify (*Owner answers* 1).
11. **Inventory as C shows it:** class headings, C's letters, `doname` lines, `I`, and `#adjust`.
12. **Frontends** draw the engine's lists, menus and prompts and hold no rules.

**Non-goals** (each names the milestone that owns it):
- Shop prices, price identification, `paydoname`, `costly_alteration`, unpaid marks in names. M5.
- Monster inventories and monsters' use of items; monster names (*Owner answers* 4). M5. M4's `mksobj` is what M5 calls.
- Object placement by `mklev.c` (`makelevel`, niches, vaults), `flooreffects`, water, lava and fire damage to objects, buried objects, kicked objects (clusters M4-08, U-01, U-04, U-07). M6.
- The erosion process (`erode_obj`). M5 for monster attacks, M6 for traps and water. M4 stores both erosion kinds and names them.
- Globs, the horn of plenty, light sources in names, polymorphed objects, artifact naming by `#name`. M7.
- `mk_tt_object` (it reads the record file). M8.
- The wizard-mode terrain wish (`wizterrainwish`, 363 C lines). The engine has no wizard mode; not planned.

**Anti-goals:**
- A name built anywhere but in the one implementation.
- A fact about an object type read from the static table where C reads the per-game one.
- A roll in generation written from memory, not from the `--sheet` of its C function.
- A frontend that decides what the hero knows.

## Approaches considered

**Where the per-type facts live:**
- **A. In `ItemDef`.** Add appearance and the bits to the ruleset's item definition. This changes the pack format and the ruleset hash, and packs do not need it yet.
- **B. A generated lookup by `ItemKindId`.** As M3 did for `item_skill_id`. A pack's own item (no C id) has no appearance, a known name, and its class's defaults.

**Pick B.** Packs gain the fields when a pack needs them.

**Where generation lives:**
- **A. Grow the data-crate generator.** It stays pure, behind closures. But C's `mksobj` reads the turn counter, the level, the artifact count, the id counter, the genocide table and the per-game probabilities, and each of those is already a context struct there. M5 would add monster inventories on top.
- **B. `mksobj` in the sim.** `impl SimulationWorld`, C's shape, dispatching on class. It calls the data crate's pieces that are already checked against C (corpse timers, monster choice, artifact creation) and replaces the rest.

**Pick B.** The data-crate entry points lose their callers; a cleanup card in wave 3 deletes them (*Owner answers* 5).

**How the lanes split.** The tasks of wave 1 fall into four lanes by C file, and after the seam tasks they edit disjoint files:
- `ident`: `o_init.c`, the identify half of `invent.c`, and M3's markers;
- `names`: `xname` and `doname` from `objnam.c`;
- `grammar`: the grammar half of `objnam.c` (pure text, `nethacked-i18n` only), and then the other name forms, which need both the grammar and `xname`;
- `mkobj`: `mkobj.c` and the kit.

One lane would put about 4,800 C lines in a row. M3's 4,300-line batch took four times as long as its 2,000-line one. With four lanes and five batches, the longest batch of wave 1 is 1,447 lines.

Where one lane calls another lane's function in the same wave, X1 leaves a stub with a fixed signature: the caller calls the stub, the owner fills it, and the test of the pair is written at gate 1.

**Test fixtures.** Once names read knowledge, a unit test that stages a ring and expects its true name would fail.
- **A. Staged objects are unknown, as C's.** Hundreds of fixtures change in the engine lanes, on Opus.
- **B. Staged objects are fully known.** An object built by the direct constructors has every knowledge bit set, and a world offers `discover_all()` for tests. Only `mksobj` makes objects as C does. Tests that replay a trace use `mksobj` and C's text.

**Pick B.** X1's per-game state starts with every name known, so a lane's own tests keep passing. `init_objects` (I1) turns C's knowledge on. The two meet at gate 1, where a Sonnet task (F1) fixes the fixtures: about 30 test files name a magic item kind today.

## Design

### Part 1. Extraction and seams (cards X0 and X1, lane `sim`, Sonnet)

X0 extracts; X1 adds state and seams. Neither ports C logic, and neither moves a golden.

- **Per type** (generated lookup by C's object index, `ObjIdx`, 463 rows, with `ItemKindId::obj_index` mapping a kind to its row: `ItemKindId` skips the 23 unnamed objects that C shuffles): appearance, `oc_name_known` (the TOML flag renamed `name_known`), `oc_merge`, `oc_uses_known`, `oc_charged`, `oc_nowish`, `oc_tough`, `oc_color`, and the spell level of books.
- **C's static tables**, extracted and generated, never typed: from `objnam.c` the tables `Japanese_items` (objnam.c:105), `wrp` and `wrpsym` (objnam.c:2517, objnam.c:2523), `special_subjs` (objnam.c:2550), `one_off` (objnam.c:2662), `as_is` (objnam.c:2689), `already_plural` (objnam.c:2905), `ch_k` (objnam.c:3172), `no_men` and `no_man` (objnam.c:3199, objnam.c:3207), `o_ranges` (objnam.c:3346) and `spellings` (objnam.c:3377); from `o_init.c` the tables `shuffle_classes` and `shuffle_types` (o_init.c:325, o_init.c:330), `uniq_objs` (o_init.c:543) and `disco_orders_descr` (o_init.c:600); from `invent.c` the class names `names` (invent.c:4789); from `mkobj.c` the list `dknowns` (mkobj.c:828). The grammar tables go to `crates/nethacked-types/src/generated/`, because `nethacked-i18n` depends only on `nethacked-types`, together with `CAPITAL_MONS`, the `mons[]` half of C's `CapMons` list that `the` reads (`init_CapMons`, rumors.c:836).
- **Per object:** one grouped field on `ItemRecord` with `o_id`, `known`, `dknown`, `bknown`, `rknown`, `cknown`, `lknown`, `oeroded2`, `greased`, `nomerge`, `age`, `oeaten`, `odiluted`, `obroken`, `invlet`, `oname` and `corpsenm` (the species of an egg, tin, statue or figurine; corpses keep `corpse_species`). Today's `erosion` is C's `oeroded`, read by the engine as `greatest_erosion`: X1 adds that reader. Its default is the staging default: every knowledge bit set.
- **Per game:** the object-class state of Goal 1 on the world, with one accessor per C field. Until I1 lands it is the identity: nothing shuffled, every name known. The readers of a type's material, color and erosion move to it in X1's step.
- **The id counter:** C's `svc.context.ident`, starting at 2 (allmain.c:773). X1 adds the counter; G1 adds the one `next_ident()` that `splitobj` calls. The revival record's draw is a monster's id and stays with the monsters (M5).
- **Actions:** the new `ActionAst` variants with stubs, and their text action names.
- **Call sites, so that later lanes never share a file:** `init_objects()` before the kit in `crates/nethacked-sim/src/world.rs`; `oinit()` on every level arrival in `crates/nethacked-sim/src/actions/stairs.rs`, where a new level is filled and where a cached level is restored (C calls it in `makelevel`, mklev.c:1264, in sp_lev.c:6007, and when the hero returns to a visited level, `goto_level` do.c:1713: the gem probabilities follow the level the hero is on); the role's and race's starting knowledge and the kit's discoveries from `crates/nethacked-sim/src/u_init.rs`. Each calls a stub in the module its lane owns.
- **The skeleton map:** `scripts/plan/c_rust_map.toml` gains the new object fields and class accessors, so wave 1's skeletons arrive with C expressions mapped.

C runs `init_objects` before `mklev`. The engine's first level is made before the world exists, by a generator that is not C's until M6, so the call sits at the first point where the world can draw. M6 moves it.

### Part 2. Appearances and knowledge (`ident`)

- **I1** ports `init_objects` and what it calls. It sets each type's known-name flag to C's starting value and shuffles. A trace replay sets the state to C's for a recorded game.
- **I2** ports `discover_object` with its Wisdom exercise, `observe_object`, the starting knowledge of each role and race (the nine roles of the engine: *Open owner questions* A), the kit's discoveries, `skill_based_spellbook_id` (a Wizard's spellbook knowledge), full identification (`fully_identify_obj`, `identify`, and the count and identify-everything branches of `identify_pack`) and the end-of-game identification of the pack (`really_done`, end.c:1257). The menu branch of `identify_pack` is D3's (*Owner answers* 1).
- **I3** ports the C call at each place M3 marked: `makeknown`, `learnring`, `set_bknown`, the `known` flag of worn armor, the tests on a known curse, `speed_up` (finding F33), the discovery lines of `dopotion`, and the call sites of `learnwand` and `learnscroll` in the engine's zap, read and engrave code.

### Part 3. Names (`names`, then `grammar`)

The sim collects what C's naming functions read of an object into one plain view; `nethacked-i18n` renders the view. English follows `xname_flags` and `doname_base` line by line. Ukrainian reads the same view.
- **N1** `xname_flags` with the type names (`obj_typename`, `simple_typename`), the Samurai's names and "pair of".
- **N2** `doname_base`: the quantity or article, "empty", BUC, "trapped", the lock state, "greased", contents, the worn phrases M3 wrote, erosion words, enchantment and charges. Also the garment names, and the old copies in the sim and `nethacked-i18n` become calls of the one implementation.
- **N3** (on the `grammar` lane, from N1's commit) the other forms: corpses, `killer_xname`, `short_oname`, `distant_name`, `minimal_xname` and `mshot_xname`.

Naming changes knowledge in C (`observe_object`). Each naming entry has two forms: `xname_observe` and `doname_observe` observe and then name, and the existing `xname(&self)` and `doname(&self)` of `wear/names.rs` give the same text and store nothing, for callers that cannot change the world. The names differ because two inherent methods of one name on `SimulationWorld` do not compile.

The end-of-game disclosure identifies the pack as `really_done` does (I2). The view's `override_ID` flag belongs to `stage` and `^I`, as in C.

`flags.implicit_uncursed` is C's default (on); the engine has no option for it yet.

### Part 4. Grammar (`grammar`)

- **E1** articles and verbs: `just_an`, `an`, `the` (with `CapitalMon` over `CAPITAL_MONS`; its fruit test is not modelled, M8), `otense` and `vtense`.
- **E2** `makeplural` and `makesingular` with `singplur_lookup`, `singplur_compound`, `ch_ksound` and `badman`.
- **E3** (after N3) the object forms: the `yname` and `aobjnam` families, the simple names and `safe_qbuf`.

E1 and E2 are tested against a table recorded from C over every object name, appearance and monster name. They keep the signatures of today's `an` and `makeplural`, so the `names` lane calls those and gets C's grammar at the merge.

### Part 5. Generation (`mkobj`)

- **G1** `mksobj` and `mksobj_init` for every class, `unknow_object`, `next_ident`, `mkobj_erosions`, and the callees whose draws `mksobj` reaches: bless and curse, `rndmonnum`, `set_corpsenm` with the egg's hatch-time draws, `can_be_hatched`, `set_tin_variety`, `assign_candy_wrapper`, `noveltitle` and `weight`. `mksobj` returns an `ItemId` spawned at `ItemLocation::Limbo`, because a container's contents and a corpse's timer cannot hang on a free `ItemRecord`.
- **G2** `mkobj` and the probabilities it reads (`setgemprobs`, `init_oclass_probs`, `oinit` on every arrival), `mkbox_cnts`, `rnd_class`, `mkgold`, `mkcorpstat` and the small callees `mkobj` reaches.
- **G3** the callers: the kit (`ini_inv` with C's draws for class-only items, the knowledge bits of `ini_inv_adjust_obj`, findings F25 and F26) and the room loot.

### Part 6. Stacks, wishing, lists and inventory (wave 2)

Written as full tasks while wave 1 runs, and corrected at gate 1 against the code that exists then. A short seam task (X2) comes first: the pending-question state (*Owner answers* 1), the wish and the djinni moved into their own file, and wave 2's empty modules. X3 then routes the product creation sites through `mksobj`.
- **Stacks** (`stacks`): merging and C's inventory letters, `prinv` with a count and `xprname`, and drop by count (K1); pickup by count with C's texts (K2, finding F52); `pickup` over a list of picks (K3).
- **Wishing** (`wish`): the parser's phases (Q1), then `readobjnam` and `makewish` behind one entry that the wand, the djinni (*Open owner questions* C) and the text action share (Q2, a batch of its own after Q1 and K1).
- **Lists** (`ident`): the two discoveries lists (D1); naming and calling (D2, with `trycall`); the scroll of identify, `doaltarobj` and `gem_accept` (D3).
- **Inventory** (`invent`): `display_pickinv` and the class headings (V1); `#adjust` (V2). T13's duplicate `prinv` is already gone (M3, 9a55eef): K1 gives the one `prinv` its count.

**M3's markers.** Each `(M4)` marker either becomes C's call or is re-labelled:

| Marker | Fate |
|---|---|
| `makeknown`, `learnring`, `set_bknown`, the `known` flag, `bknown` tests, `dknown`, `oc_tough`, `speed_up`, the mirror's and the egg's luck | M4, wave 1 (I3) |
| spellbook discoveries in `skill_init` | M4, wave 1 (I2) |
| the looks in `wear/names.rs` | M4, wave 1 (N2) |
| `unsplitobj`, greased objects, a full pack | M4, wave 2 (K1, K2) |
| `trycall`, `doaltarobj`, `gem_accept` | M4, wave 2 (D2, D3) |
| `bknown` in the agent's filters | M4, wave 3 (A2) |
| `flooreffects`, glass armor cracking (`erode_obj`) | M6 |
| `weaphit`, `hmon_hitmon_misc_obj` | M5 |
| the wand of stasis | M7 |

**The call clusters.** `docs/parity/call-clusters.md` gives M4 nine clusters. Their functions go to:

| Cluster | In M4 | Elsewhere |
|---|---|---|
| M4-01 | `do_oname`, `namefloorobj`, `rename_disco` (D2); `docallcmd`, `name_from_player` (A1) | `do_mgivenname`, `alreadynamed`: M5 (*Owner answers* 4) |
| M4-02 | `randomize_gem_colors`, `shuffle` (I1); `dodiscovered`, `doclassdisco`, `choose_disco_sort` (D1) | |
| M4-03 | `mkobj_erosions` (G1); `rndmonnum_adj` (G2) | `costly_alteration`: M5; `rider_revival_time`, `start_glob_timeout`, `shrink_glob`: M7; `rnd_treefruit_at`: M6; `maybe_adjust_light`: no task names it (see below) |
| M4-04 | `rnd_otyp_by_namedesc`, `rnd_otyp_by_wpnskill` (Q1) | `wizterrainwish`, `dbterrainmesg`: not planned |
| M4-05 | `readobjnam_postparse1` (Q1) | |
| M4-06 | `readobjnam_preparse`, `readobjnam_postparse2` (Q1) | |
| M4-07 | `merged` (K1); `display_used_invlets` (V1); `doorganize`, `doorganize_core`, `adjust_split` (V2) | |
| M4-08 | `doaltarobj` (D3) | `flooreffects`, `fire_damage`, `lava_damage`, `obj_meld`, `catch_lit`, `obj_nexto_xy`: M6 |
| M4-09 | `mkgold` (G2) | `mk_tt_object`: M8; `obj_timer_checks`, `peek_at_iced_corpse_age`: M6; `hornoplenty`, `pudding_merge_message`: M7 |

`init_objects` (I1) is no longer in a cluster: it is ported (`o_init.rs`). `boulder_hits_pool` (M6) is in U-04, no longer in an M4 cluster. In M4-08 `doaltarobj` (D3) shares a cluster with M6 functions, and in M4-09 `mkgold` (G2) with functions of M6, M7 and M8; the assignment above stands, so the cluster ids do not follow the tasks there. `maybe_adjust_light` (mkobj.c) is new in M4-03; the spec and the plan do not name it, and light sources in names are M7 (Non-goals).

The clusters first called from M4 are U-01 to U-10. They hang off M4-01 (U-10), M4-04 (U-09, `wizterrainwish` and `dbterrainmesg`, not planned), M4-08 (U-01, U-04, U-07: buried, sunk and kicked objects, M6) and M4-09 (U-02), and U-03 (`impossible`) off most of them. They leave with those clusters, except the M4 functions in two of them: U-02 holds `hold_another_object` (K1), `identify_pack` (I2), `menu_identify` (D3) and `display_inventory` (V1), and U-10 holds `noveltitle` (G1). Those tasks port them; the cluster's other functions (`silly_thing`, `sync_perminvent`, `rndghostname`, `x_monnam`, `roguename`) stay out of M4.

### Part 7. Commands and frontends (wave 3)

Command work is split in two (*Owner decisions on execution* 2):
- **Wiring** (`agent`, Sonnet). A0, beside wave 1: the new `Command` variants and keymap rows (with the terminal's local keys: `\` and the backtick are C's lists now, and the turn counter moves to another key), the MCP step enum, GraphQL, the wasm `TEXT_ACTIONS`, a heading flag on menu rows, the M4 fields of the `stage` action, and the agent fixtures. A3, in wave 3: `inventory()` and the GraphQL fields built from the engine's lines.
- **C logic** (`agent`, Opus). A1 and A2 port what C decides in each command: the `getobj` filters, prompts, texts and refusals of `i`, `I`, `\` and `` ` ``, `C` and `#name`, `#adjust`, the pickup menu and count, the wish prompt and the identify menu.
- **Terminal and browser** (Sonnet): draw them; page a menu longer than the screen. Their live checks stage identification states with `stage`.
- **Ukrainian looks** (Sonnet, *Owner answers* 2).

### Part 8. Oracle (`oracle`, Sonnet)

The kit gains two things: recording from process start with a mark at each `newgame` step, and table output for the grammar functions.

| Trace or table | What it records | Replayed by |
|---|---|---|
| `startup-valkyrie-01` … `-06` | process start to the first prompt; then every type's description, color, `name_known`, `encountered`, `uname` and `tough`, the `\` menu (the order of discovery: no Lua call exposes `disco[]`), and each kit object's `totable` fields. Recorded until one run has two food rations | I1, I2, G3 |
| `startup-wizard-01` … `-03` | the same for a Wizard: class-only kit items and their retries | I1, I2, G3 |
| `mksobj-all-01` … `-03` | `obj.new` by id for every object type, each followed by its fields; recorded at `moves` >= 2 | G1, G2 (the containers) |
| `mksobj-all-move1` | the same on the first move, where C makes no erosion draw | G1 |
| `mkobj-random-01` … `-03` | 300 random-class objects each; `moves` >= 2 | G2 |
| `mkbox-contents` | 20 each of chest, large box, ice box, sack and bag of holding, with contents; `moves` >= 2, because on the first move a sack is empty | G2 |
| `names-pack` | a pack of about 30 objects staged by wish text; `i`, then `^I` | N2, F1 |
| `names-events` | pick up, drop, wield and wear lines for stacks and unknown objects | F1, K1 |
| `discover-by-use` | put on unknown rings and an amulet, quaff the three attribute potions the engine ports (gain ability, restore ability, gain level); `\` before and after | I3, D1 |
| `stack-merge` | pick up daggers one by one; throw and pick up; `#adjust` to split | K1, V2 |
| `pickup-partial` | a stack too heavy to lift whole | K2 |
| `wish-forms` | about 40 wishes by `^W`: counts, BUC, enchantment, erosion, appearances, spellings, refusals | Q1, Q2 |
| `identify-scroll` | blessed, uncursed and cursed scrolls of identify | D3 |
| the new table `tests/oracle/grammar/cases.jsonl` | `makeplural`, `makesingular` and `an` over every object name, appearance and monster name, and C's word lists read from the C source by the recorder (not from X0's output, which reaches `feat/m4` at gate 0) | E1, E2 |

**Moves.** A scenario runs through `#wizloadlua` after `des.finalize_level()`, which clears `in_mklev` (mklev.c:1551), with `moves` at 1. Then `may_generate_eroded` is false (mkobj.c:180), so `mkobj_erosions` draws nothing, and `mkbox_cnts` empties every sack and oilskin sack (mkobj.c:324). The scenarios `mksobj-all`, `mkobj-random` and `mkbox-contents` therefore pass at least one turn before `log on`, and the trace header reads `moves` >= 2. One extra run of `mksobj-all` stays at move 1 to pin the first-move rule the kit depends on.

**Wizard mode.** The kit runs in wizard mode, and `readobjnam` takes the other side of every `wizard` test, which the engine (no wizard mode) must take on its non-wizard side: the gold cap (objnam.c:4537), the venom class symbol (4550), the unique-item swaps (5002-5026: the Amulet becomes the fake, the Candelabrum a candle, the Bell, the Book of the Dead, the magic lamp and `oc_nowish` types), the quantity test (5073-5077), the enchantment rule (5097-5102), the wand of wishing's charges (5181-5182, 5293), the unique-monster figurine, statue and corpse (5209-5216), Luck-dependent BUC and proofing (5262-5265, 5287), the tin variety (5343), the artifact refusal (5373-5374), "trapped" (4040) and the glob limit (5064). `wish-forms` must not reach those branches, so Q2 tests every one of them from the sheet.

### Part 9. Order of work

| Wave | Engine and command logic (Opus) | Tools, wiring and frontends (Sonnet) |
|---|---|---|
| 0 | | X0 extraction → X1 state and seams; O4 oracle |
| 1 | Ident: I1, I2, I3 (660 C lines) · Names: N1, N2 (1,447) · Grammar: E1, E2 (748), then Forms: N3, E3 (623) · Mkobj: G1, G2, G3 (1,420) | A0 command wiring; gate 1: F1 fixtures |
| 2 | Stacks: K1, K2, K3 (1,652) · Wish: Q1 (1,151), then Wish 2: Q2 (600, after K1) · Lists: D1, D2, D3 (1,124) · Invent: V1, V2 (782, after K1) | X2 seams for wave 2, then X3 creation sites |
| 3 | Commands: A1, A2 (1,035) | A3 wiring → T1, W1; Y1 Ukrainian looks; Z1 cleanup |
| Close | a short whole-branch review pass, PR, v0.7.0 | |

Every gate ends with a find-then-refute review of that gate's diff; its confirmed findings join the next wave (*Owner decisions on execution* 1).

## Exit

M4 is done when each row below is ✅ with its test. A part that needs a system
from a later milestone may stay out only if it is named in a "Moved on" note on
the row, together with its milestone.

**objects-dungeon.md, 13 rows:**
1. "Randomized appearances (shuffled descriptions)".
2. "Discoveries list".
3. "Per-object knowledge flags (known/bknown/dknown/oc_name_known)".
4. "Object naming: doname (BUC/+N/erosion/charges/"(being worn)")". Moved on: unpaid and price marks (M5), lit marks (M7).
5. "Pluralization, articles, quantities".
6. "Object stacking/merging". Moved on: shop bills on a split (M5), glob merging (M7).
7. "#name / #call". Moved on: monster names (M5, *Owner answers* 4), artifact naming (M7).
8. "Wishing parser". Not planned: the wizard-mode terrain wish. Every `wizard` branch of `readobjnam` is tested from the sheet on its non-wizard side, because the oracle runs in wizard mode (Part 8).
9. "Wish restrictions (AoY -> fake, quest artifacts and invocation items unwishable)": stays ✅ through the new parser, tested from the sheet, not from a trace (the oracle's wizard mode gives the real Amulet).
10. "Random object generation on levels". Moved on: placement by `mklev.c` (M6).
11. "BUC at creation (blessorcurse/curse rates)".
12. "Initial enchantment/charges".
13. "Container contents at creation".

**Rows that move with them:**
- objects-dungeon.md: "Pickup" (menu and count), "Rings (whole class)" (its appearances note), "Magic lamp rub / djinni" (the wish; *Open owner questions* C), "Erosion and erodeproofing" (both kinds stored and named; the process stays 🟡).
- flow-ui.md: `i`, `I`, `\` and `` ` ``, `C` and `#call`, `#name`, `#adjust`, "Fixed inventory letters", "Inventory grouped by class with headers", "Quantity/stacks in inventory", "BUC/enchantment shown only when known", "Unidentified appearances in inventory", "Item pick-up menu for piles", "Name an object / artifact naming", "Call an object type", "Discoveries list", "Starting inventory per role", "Starting intrinsics/knowledge".
- hero.md: "Starting inventory" (the class-only draws), and the rings and amulets rows lose their note on the missing exercise draw.

**Findings closed:** F25, F33, F52, F56, F58; F26 closed or fixed by the startup traces; F30 with *Owner answers* 2.

## Done when

- Each exit row is ✅, or 🟡 with only named later-milestone parts missing.
- Every new trace replays and the grammar table passes.
- No `(M4)` marker is left in `crates/`.
- Each gate's review has run on its diff, and every confirmed finding is fixed.
- CI is green, the PR is merged, and v0.7.0 is tagged and deployed.

## Risks and what would change the plan

- **Names change across the engine at gate 1.** Every message that names an unknown ring, potion or wand changes, and with it every golden. The gate's fixture task and the golden agent carry this. About 30 test files are expected to change; if it is more than twice that, the gate stops and the fixture rule is reviewed.
- **F26 may be wrong.** C makes the kit after the level (allmain.c:807, allmain.c:816). G3 compares the kit's `o_id`s with `startup-*` and then closes the finding or fixes the order.
- **The startup traces cannot be replayed end to end.** The engine's first level is not C's until M6. They are replayed by `newgame` step: the `init_objects` step and the kit steps.
- **Wizard mode hides more than the wish caps** (every `wizard` branch of `readobjnam`), **and the first move hides the erosion and sack rolls.** See Part 8.
- **Object ids drift from C's until M5.** C's counter is shared by objects and monsters (mkobj.c:521), and the engine's monster draws (`ruleset.rs:800`, the revival record) do not advance `SimulationWorld.ident`. G3 compares kit ids from the step mark's `ident` and reports the offset.
- **Waits inside a batch are not allowed.** A task that needs another lane's commit starts its own batch (Wish 2 after K1; the grammar table of O4 reads C directly). The plan review found two tasks that waited inside a running agent.
- **The seam tasks run on Sonnet**, because they port no C logic (M3 ran X0 on Opus). If X1's stubs or accessors do not fit a wave-1 task, that task stops and reports, and X1 is repaired before the wave goes on.
- **Lanes call each other through stubs in wave 1.** `xname` calls `observe_object`, `init_objects` calls the gem probabilities, the names call today's `an` and `makeplural`. Each pair is first tested together at gate 1 (F1). A pair that fails there becomes a repair task beside wave 2.
- **The Forms batch starts from a commit inside a running batch** (N1's). If N1 is late, Forms waits and the `grammar` lane becomes the long path.
- **The brief generator and `stage` are built outside M4.** If the generator is not on `main` at Prep, the orchestrator assembles the same brief by hand from the parts the plan lists. If `stage` is missing, the frontend tasks' live checks wait for it; nothing in waves 0 to 2 needs it.
- **`engine_map.py --size --card` miscounts** tasks whose functions make no draw (it resolves index functions only): it prints 2,316 lines for wave 1, not 4,804. A Prep task fixes the tool.
- **A mid-action question is new to the engine.** The owner chose to build it (*Owner answers* 1). If X2's state proves too large, D3 and the retry of Q2 leave M4 only by an owner decision.

## Left to the builder

- **The names and layout** of the grouped object field and of the per-game state, as long as each accessor cites its C field.
- **The naming view's fields.** They follow the two sheets.
- **Module splits** that the 500-line cap forces.
- **Which data-crate pieces `mksobj` keeps calling**, decided per function by comparing each with its sheet; the report lists kept and replaced.
