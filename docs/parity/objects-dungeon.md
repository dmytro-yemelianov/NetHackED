# Gap audit: Objects and the Dungeon (NetHack 5.0 C vs NetHackED)

Limited refresh, 2026-10-07: P01a reconciles 15 rows across three tables. The [obligation register](obligations/2026-10-07-p01a.json) separates implemented subsets, test evidence and remaining gaps; other rows retain their historical audit.

Date: 2026-10-05. C: the NetHack 5.0.0 source tree (src/, include/objects.h, dat/*.lua). Rust: `crates/*`.
Paths below are relative to the NetRust repo unless they start with `C:`.

## Object counts

C counts come from `include/objects.h` expanded by the C preprocessor (`scripts/extract/c_tables.py` → `data/nethack-5.0/objects.toml`, 463 entries after the strange object and the generic class placeholders). The 23 unnamed entries (20 extra scroll labels, 3 extra wand appearances) are appearances, not object kinds, which gives **440 object types**. Artifacts come from `include/artilist.h` (33, `artifacts.toml`).
NetHackED generates its catalog from that data (`crates/nethacked-data/src/generated/items.rs`): every object type and every artifact exists as data. Behaviour is a separate question: most kinds have no use/zap/quaff/read effect yet (see the feature rows below).

| Class | C types | NetHackED (data) |
|---|---|---|
| Weapon | 71 | 71 |
| Armor | 84 | 84 |
| Ring | 28 | 28 |
| Amulet | 13 | 13 |
| Tool | 50 | 50 |
| Food | 33 | 33 |
| Potion | 26 | 26 |
| Scroll | 23 | 23 |
| Spellbook | 44 | 44 |
| Wand | 25 | 25 |
| Coin | 1 | 1 |
| Gem/stone | 36 | 36 |
| Rock (boulder/statue) | 2 | 2 |
| Ball | 1 | 1 |
| Chain | 1 | 1 |
| Venom | 2 | 2 |
| **Total** | **440** | **440** + 33 artifacts |

## Feature table

Current status totals are generated in the [inventory summary](README.md); the original audit totals are historical.

| Feature | C reference | NetHackED status | Evidence | Player impact |
|---|---|---|---|---|
| Object type catalog | objects.h / objects.c | ✅ PRESENT | data/nethack-5.0/objects.toml → generated/items.rs (440 types + 33 artifacts) | Every item exists as data; effects are tracked per class below. |
| Rings (whole class) | objects.h RING() | ✅ PRESENT | the 28 rings (`crates/nethacked-data/src/generated/items.rs`); `crates/nethacked-sim/tests/accessory_tests.rs` (`every_ring_and_amulet_puts_on`) | Appearances (M4) remain; open from the October run: OB08-amulet-kinds. |
| Helms, boots, gloves, shields, other cloaks, dragon mail | objects.h HELM/BOOTS/GLOVES/SHIELD | ❌ MISSING | items.rs:16-21 has 5 armor kinds | AC builds and slot strategy are not possible. |
| Launchers and ammo (bows, arrows, crossbow, sling) | objects.h BOW/PROJECTILE | ✅ PRESENT | `crates/nethacked-sim/src/throw.rs`; `crates/nethacked-sim/tests/throw_tests.rs` | - |
| Gems and gray stones (except luckstone) | objects.h GEM/ROCK | ❌ MISSING | items.rs:79-80 | No gem identification, unicorn gifts, loadstone or touchstone. |
| Iron ball and chain (punishment) | objects.h BALL/CHAIN, ball.c | ❌ MISSING | ItemClass::Ball/Chain exist (types lib.rs:504-505) but have no archetypes | Punishment is not possible. |
| Randomized appearances (shuffled descriptions) | o_init.c shuffle_all/setgemprobs | 🟡 PARTIAL | `sim/o_init.rs` `init_objects`, `shuffle_all`, `randomize_gem_colors`; `i18n/objnam/looks.rs` `look_uk`; `tests/look_words.rs` | `startup-valkyrie-01` and `startup-wizard-01` replay with every look, color and material equal; names show the look, in Ukrainian too (every look has a word, in the gender of the class word); open: the inventory list |
| Discoveries list (`\``) | o_init.c dodiscovered | 🟡 PARTIAL | `sim/obj_classes.rs` `disco`, `sim/o_init.rs` `discover_object` | the list keeps C's order; no command shows it yet |
| Per-object knowledge flags (known/bknown/dknown/oc_name_known) | obj.h, objnam.c | 🟡 PARTIAL | `arena/obj_state.rs` `ObjState`, `sim/o_init.rs`, `sim/identify.rs`, `sim/identify/by_use.rs`, `by_zap.rs` | set by discovery, identification, use and the end of the game; a zap teaches its wand at 5 of the 10 `learnwand` sites of zap.c (`identify/by_zap.rs`); generated objects as C's (`mksobj_tests`); open: altars |
| Price identification | shk.c get_cost/o_id surcharge | 🟡 PARTIAL | inventory_interaction.rs:105-182 has the formulas; economy.rs:94 says "No identification model exists" | Price math exists, but there is nothing to identify. |
| Object naming: doname (BUC/+N/erosion/charges/"(being worn)") | objnam.c doname/xname | 🟡 PARTIAL | `i18n/objnam/` (`xname`, `doname`, `corpse_xname` and the forms), `sim/objnam/` | the engine's lines and the see-worn and `A` menus use C's `xname` and `doname`; open: inventory list (`item_line`), prices (M5), lit and leash marks (M7) |
| Pluralization, articles, quantities | objnam.c makeplural/an/the | 🟡 PARTIAL | `i18n/grammar/` (`an`, `the`, `makeplural`, `makesingular`, `otense`, `vtense`), 7,793 rows recorded from C (`tests/grammar.rs`) | English articles, verbs, plurals and singulars are C's (`grammar/`); open: Ukrainian plurals, the fruit test and bogusmon `the` (M8) |
| Object stacking/merging | invent.c merged/mergable | ✅ PRESENT | `sim/invent/merge.rs` `mergable`, `merged`, `stackobj`; `sim/invent/hold.rs` `addinv`; `sim/wield/split.rs`; `stacks_tests` (`what_is_put_in_joins_its_stack`) | Objects that agree make one stack in the pack, on the floor and in a container, with C's letters, splits and the line that teaches by comparing; globs lie apart until M7, and what monsters drop does not stack yet (M5) |
| #name / #call | do_name.c | ❌ MISSING | no ActionAst variant (core ast.rs:16-62) | Not needed while items are pre-identified. |
| Wishing parser | objnam.c readobjnam | 🟡 PARTIAL | sim wish/{prefix,parse,lookup,names,make,state}.rs, actions/wish.rs; wish_tests.rs wish_forms_replays (trace wish-forms, 56 answers) | readobjnam is C's from end to end with C's draws, caps and Luck, and the object goes through hold_another_object. Open: artifacts by name (M7), named fruits and the wish history (M8). |
| Wish restrictions (AoY -> fake, quest artifacts and invocation items unwishable) | objnam.c readobjnam | 🟡 PARTIAL | sim wish/make.rs; wish_tests.rs what_only_debug_mode_gives_is_replaced | The unique items and the magic lamp are replaced, and an oc_nowish type fits nothing, as in C. Open: the refusal of quest and existing artifacts and its draw (M7). |
| Random object generation on levels | mkobj.c mkobj/mkobj_at, mklev.c | 🟡 PARTIAL | `sim/mkobj.rs`, `sim/mkobj/` (`mksobj`, `mksobj_init`, `mkobj`, `rnd_class`, `mkbox_cnts`), `sim/actions/stairs/room_loot.rs` (`create_object`, `mongets`), `sim/difficulty.rs`, `mkobj_tests::random_objects_are_cs`, `kit_tests::room_loot_goes_through_mkobj`, `fixed_object_tests`, `difficulty_tests` | mkobj and mksobj as C's, and the objects of fixed places (Bell, Candelabrum, Amulet, Book, prizes, candles, boulders) have mksobj's random state; contents and gold read C's level_difficulty. open: rooms' placement by `somexyspace` and the other contents of `fill_ordinary_room` (finding F65), M6 |
| BUC at creation (blessorcurse/curse rates) | mkobj.c mksobj_init | ✅ PRESENT | `sim/mkobj.rs`, `sim/mkobj/` (`mksobj`, `mksobj_init`, `mkobj`, `rnd_class`, `mkbox_cnts`) | all 440 types replay as C (`mksobj_tests`, 4 traces) |
| Initial enchantment/charges | mkobj.c mksobj_init | ✅ PRESENT | `sim/mkobj.rs`, `sim/mkobj/` (`mksobj`, `mksobj_init`, `mkobj`, `rnd_class`, `mkbox_cnts`) | all 440 types replay as C (`mksobj_tests`, 4 traces) |
| Erosion and erodeproofing | mkobj.c, trap.c erode_obj | 🟡 PARTIAL | `sim/mkobj/erosion.rs`; `ObjState.oeroded2`; `enchantment.rs` `apply_erosion` | both kinds, proofing and grease at creation; erosion in play is one kind |
| Corpse aging/rotting | mkobj.c, eat.c rottenfood | 🟡 PARTIAL | `sim/mkobj/corpstat.rs`, `sim/mkobj/species.rs`; `calculate_total_weight` and the once-per-turn aging in `arena/lib.rs` | creation age and timers as C's, age kept through nested ice boxes and cached levels; Rider revival, zombies and rot effects missing |
| Container contents at creation | mkobj.c mkbox_cnts | ✅ PRESENT | `sim/mkobj/contents.rs` `mkbox_cnts` | boxes hold what C puts in them (`mkobj_tests::boxes_hold_what_c_puts_in_them`) |
| Potions: quaff effects | potion.c dodrink/peffects | 🟡 PARTIAL | `sim/identify/by_use.rs` `dopotion`, `peffects`; `sim/identify/by_quaff.rs` `peffects_unseen`, `peffect_acid`; `gr1_ident_tests` `a_potion_without_an_effect_says_what_c_says_of_nothing` | healing (flat), speed, polymorph and acid work, and a potion without an effect says what C says when nothing is seen; open: the effects of the others and the rest of `dodrink` (M7), healing and polymorph do not teach their type |
| Potion vapors, breaking, thrown potions | potion.c potionbreathe/potionhit | 🟡 PARTIAL | `crates/nethacked-sim/src/throw.rs` (throw path); `crates/nethacked-sim/tests/throw_tests.rs` | Vapors and breaking remain (M7-36). |
| Dipping (holy/unholy water, dilution) | potion.c dodip | 🟡 PARTIAL | `sim/identify/by_dip.rs` `dip_into_water`, `water_dilutes`; core `buc.rs` `dip_water`; `look_lines_tests` `a_dipped_object_glows_by_its_blessing` | the glow and the dilution name the object by its look and teach its blessing as C; open: water lifts and blesses in one step, what water does to scrolls, books and iron (M7), Excalibur (no fountains) |
| Alchemy | potion.c mixtype | 🟡 PARTIAL | core `enchantment.rs` `mix_alchemy`; `sim/identify/by_dip.rs` `potions_mix`; `look_lines_tests` `potions_that_mix_show_the_look_of_the_mixture` | the lines are C's and show the look of the mixture; open: most recipes, stacks, the explosion and the random result (M7) |
| Scrolls: read effects | read.c seffects | 🟡 PARTIAL | `sim/identify/by_read.rs` `doread_scroll`; `sim/identify/by_glow.rs` `chwepon`, `recharge_glows`; `gr1_ident_tests` `a_scroll_without_an_effect_only_disappears` | teleportation, remove curse, enchant weapon, enchant armor, charging and genocide work and teach themselves; the glows name the look; a scroll without an effect only disappears; open: the effects of the other types (M7) |
| Scroll of genocide (BUC branches) | read.c do_genocide | ✅ PRESENT | items.rs:604-690; core genocide.rs | Works for the bestiary NetHackED has. |
| Scroll of charging / wand recharge explosion | read.c recharge | ✅ PRESENT | artifacts_wands.rs:87-157; items.rs:480-600 | Matches C's explosion formula. |
| Remove curse BUC/confused semantics | read.c seffects SCR_REMOVE_CURSE | 🟡 PARTIAL | `sim/identify/by_read.rs` `seffect_remove_curse`, `remove_curse_finds`; `gr1_ident_tests` `an_uncursed_remove_curse_reaches_only_what_is_in_use` | an uncursed scroll reaches only what is in use and loadstones, a cursed one nothing, a confused one blesses or curses as C; open: a leash in use, the saddle, unpunishing (M5, M7) |
| Confused/blind scroll reading | read.c | 🟡 PARTIAL | `sim/identify/by_read.rs` `cannot_read_blind`, `doread_scroll`; `gr1_ident_tests` `a_blind_hero_cannot_read_what_she_never_saw` | a blind hero cannot read a scroll she never saw and pronounces one she did; a confused one gets the words wrong; open: the confused effects except remove curse (M7) |
| Spellbook reading/learning | read.c / spell.c study_book | 🟡 PARTIAL | `sim/identify/by_read.rs` `study_book`, `learn`; `gr1_ident_tests` `studying_a_spellbook_discovers_it` | a studied book is discovered and exercises wisdom, a blank one teaches nothing; open: only force bolt and healing are there, another book's spell stands in as cure light wounds (M7) |
| Wand of create monster | zap.c WAN_CREATE_MONSTER; makemon.c create_critters | 🟡 PARTIAL | Owned positive-charge uncursed dryland ordinary public Zap uses original-role placement before selection, C count draws and shared initialization ([P10 contract](../plans/2026-10-07-group-creation.md)); P10a2/P10b accepted evidence; [OB01-WAND-ID1](obligations/2026-10-07-ob01-wand-id1/README.md) adds reviewed canonical/custom owned identity independent of display/artifact names, exact precharge unavailable-identity refusal, and save/bones continuation. Fresh1009 tests, all12 gates and all3 frozen goldens pass. | Selected creation preserves charge/time and save/RNG continuation. P10b adds reviewed owned small groups with hero-level count divisor and selected-species follower placement. Other groups, revenge state, wand variants, water, polymorph and perception remain incomplete.; open from the October run: OB07-zap-context, OB07-zap-objects |
| Wand selection when zapping | zap.c dozap getobj | 🟡 PARTIAL | [P11a-S1](obligations/2026-10-07-p11a-selected-wand/README.md) adds backend/native/shared-parser explicit carried-inventory index, optional captured generational token, exact no-time refusal/selection-cancel and owned definition ordering; fresh1021/all3 frozen goldens/all12 gates pass. Legacy first-wand Zap/defaults remain.  [API1](obligations/2026-10-07-p11a-charge-api1/README.md) adds a reviewed pure signed-charge primitive and positive-only native routing with boundary/save fixtures; fresh1,026 tests/all3 unchanged goldens/all12 gates pass; verified delivery completes prerequisite acceptance. [Retained-debt API1](obligations/2026-10-07-p11a-billing-api1/README.md) adds reviewed public whole-wand disposal/frozen receipts or explicit legacy unknowns, deterministic views and atomic clearing/Pay refusal; no wand activation or settlement.  [SAVE1](obligations/2026-10-07-p11a-billing-save1/README.md) adds reviewed pre-timer receipt validation/cache remapping and scoped save continuation; general populated-skill native byte ordering remains open. | TUI/browser prompts, machine inventory/schema advertisements and charged continuation remain M/MC/F/D1; signed charges/wrest/backfire and hands/capacity/unpaid remain C1/B1/P1. No full frontend or family closure. |
| Ray wands (buzz): path and wall bounce | zap.c buzz/bhit | 🟡 PARTIAL | dungeon raycast.rs:11-60 reflects off walls; items.rs:1038-1150 stops at the first monster; no hero self-hit on bounce | Rays do not pass through monsters, and a bounce never hits the hero. |
| Ray damage, resistances and reflection vs monsters | zap.c zhitm | 🟡 PARTIAL | items.rs:1080-1086 fixed 12/18/100 damage, no resist check | Death rays kill undead and resistant monsters alike; no d(6,6) damage. |
| IMMEDIATE wand effects (bhitm) | zap.c bhitm | 🟡 PARTIAL | items.rs:1088-1112: teleport "no effect", polymorph always gives a goblin, striking ignores MR | Wand of teleportation is useless against monsters; polymorph is fixed. |
| Wand of digging (dig through walls, dig down) | zap.c zap_dig | ❌ MISSING | items.rs:1088-1096 prints a message only | No escape by digging down and no tunnelling. |
| Wand of secret door detection | detect.c findit | ✅ PRESENT | items.rs:999-1029 (7x7 area, not C's BOLT_LIM radius) | Works, but the main dungeon has no secret doors. |
| Zapping while engulfed | zap.c zap_over_floor / u.uswallow | ❌ MISSING | no engulf state; `grep -i engulf crates/nethacked-sim/src` no match | Engulfers do not exist as a mechanic. |
| Breaking wands (apply) / item destruction by rays | apply.c do_break_wand; zap.c destroy_items | ❌ MISSING | no handler | No last-ditch wand break; fire does not burn scrolls. |
| Lamps, lanterns, candles | apply.c use_lamp; light.c | 🟡 PARTIAL | `sim/identify/by_apply.rs` `use_lamp`, `use_candle`; `look_lines_tests` `a_lamp_does_not_tell_magic_from_oil` | lamps, lanterns and candles go on and off with C's lines and do not tell magic from oil; open: fuel, cursed lamps, water (M6) |
| Magic lamp rub / djinni | apply.c dorub; potion.c djinni_from_bottle | 🟡 PARTIAL | sim actions/wish.rs; wish_tests.rs the_djinni_does_as_the_curse_has_it | The five outcomes are C's and the wish is a real one. Open: taming (M7, peaceful instead), the smoky potion's djinni, wielding the lamp first, an oil lamp's line. |
| Invocation tools (Bell, Candelabrum, candles) | apply.c use_bell/use_candelabrum | ✅ PRESENT | inventory.rs:332-380; core gehennom.rs:13-106 | The ritual is playable. |
| Keys, lock picks, credit cards | lock.c pick_lock | ❌ MISSING | no items, no action | Locked doors and boxes cannot be opened by skill. |
| #force (open locked box with weapon) | lock.c doforce | ❌ MISSING | no ActionAst variant | |
| Locked doors in levels | mklev.c dodoor | ❌ MISSING | generator.rs:54-121 places no doors; DoorState::Locked is used only in hand-made quest levels (quest.rs:74-81) | Doors barely appear in the main dungeon. |
| Horns, whistles, flutes, harps, drums | apply.c / music.c | ❌ MISSING | no items | No frost/fire horn rays, no taming music, no magic whistle for pets. |
| Mirror | apply.c use_mirror | ❌ MISSING | no item | Mirror trick vs Medusa and nymphs is not possible. |
| Stethoscope | apply.c use_stethoscope | ❌ MISSING | no item | No free monster HP/AC probe. |
| Pick-axe / mattock digging | apply.c use_pick_axe; dig.c | ❌ MISSING | no item | Mines, Sokoban and vault digging strategies are not possible. |
| Unicorn horn, towel, blindfold, leash, saddle, tinning kit, figurine, grease, camera, crystal ball | apply.c | ❌ MISSING | no items; ranged.rs:22 can_mount takes has_saddle but there is no saddle object | Status cures (unihorn) and pet tools are absent. |
| Magic marker writing | write.c dowrite | ❌ MISSING | item exists (items.rs:1119) but no handler (`grep "magic marker" crates/nethacked-sim/src` no match) | Marker is dead weight. |
| Digging (dig.c: dig down, holes, through rock) | dig.c | ❌ MISSING | no dig code in sim | No digging for victory and no holes. |
| Kicking doors | dokick.c dokick | 🟡 PARTIAL | doors.rs:78-111: a kick always shatters any door; no Str/Dex roll, no "WHAMM" failures, no locked-shop anger | Doors are trivial to break. |
| Kicking objects, monsters, boxes, fountains/sinks/thrones | dokick.c | ❌ MISSING | handle_kick only checks door/wall | No kicking things open, no sink kicking. |
| Kick wall damage / hurt self | dokick.c | ❌ MISSING | doors.rs:104-108 prints a message without damage | |
| Throwing arbitrary items (t) | dothrow.c dothrow | ✅ PRESENT | `ActionAst::Throw{item, shotlimit, dir}` → `SimulationWorld::throw` (`crates/nethacked-sim/src/throw.rs`); `crates/nethacked-sim/tests/throw_tests.rs` | - |
| Fire from quiver | dothrow.c dofire | 🟡 PARTIAL | agent `Command::Fire` (command.rs) runs `fire` in `arms/weapons.rs`; `SimulationWorld::fireassist(dir)` (`crates/nethacked-sim/src/throw.rs`); `crates/nethacked-sim/tests/throw_tests.rs` | owner runtime still runs the old Fire path (K2K3; `owner_persistence/runtime/default_commands.rs:971`) |
| Multishot, launchers, ammo breakage | dothrow.c throw_obj/m_shot | ✅ PRESENT | `crates/nethacked-sim/tests/throw_tests.rs` (`daggers_multishot_split_the_stack`) | - |
| Returning throws (Mjollnir, boomerang, aklys) | dothrow.c | 🟡 PARTIAL | `crates/nethacked-sim/tests/throw_tests.rs` | Mjollnir (M7) remains. |
| Pickup | pickup.c pickup | 🟡 PARTIAL | `sim/pickup.rs` `pickup_object`, `pickup`; `sim/pickup/lift.rs` `carry_count`, `lift_object`; `pickup_tests` | The hero lifts what she can of a stack, is asked before a heavier load and told what she cannot carry; gold goes into the purse and weighs with it. Autopickup (an option) and shop prices (M5) remain |
| Containers: put in / take out | pickup.c in_container/out_container | 🟡 PARTIAL | `sim/actions/inventory.rs` `handle_put_in_container`, `handle_take_from_container`; `sim/identify/by_apply.rs` `put_into_line`; `look_lines_tests` `a_container_is_named_by_its_look` | the lines name object and container by their look; open: the bag of holding's explosion drops the contents at the hero's square, lifting trouble when taking out (M7) |
| #loot floor containers, #tip, cursed BoH item loss | pickup.c doloot/dotip | ❌ MISSING | no loot/tip ActionAst | Chests on the floor cannot be opened in place. |
| Trap type catalog | trap.h (23 types) | 🟡 PARTIAL | types lib.rs:189-203 has 13 types; no squeaky board, bear trap, land mine, rolling boulder, hole, trap door, magic portal, statue, magic trap or vibrating square trap | |
| Trap generation on levels | mklev.c mktrap | ❌ MISSING | TrapRecord is built only in tests and demo.rs:542; no `traps.insert` in sim/dungeon src | Normal play has no traps at all. |
| Trap effects | trap.c dotrap/trapeffect_* | 🟡 PARTIAL | movement.rs:339-385: arrow/dart deal 2 damage; teleport, level teleport and pit are message-only ("Teleport logic omitted"); other types get a generic message | Even placed traps do almost nothing. |
| Flying/levitation vs floor traps; seen-trap escape | trap.c floor_trigger, dotrap | ✅ PRESENT | core traps.rs:10-42 | Matches C rules. |
| Searching (s) | detect.c dosearch0 | 🟡 PARTIAL | `dosearch0` (`crates/nethacked-sim/src/actions/mod.rs`, takes `aflag` and `events`) | Secret corridors (SCORR) remain (M6). |
| #untrap | trap.c dountrap | 🟡 PARTIAL | actions/mod.rs:104-125 always succeeds; no failure or set-off chance | |
| Monsters triggering traps | trap.c mintrap | ❌ MISSING | movement.rs:45 comment says monster traps are not modelled | |
| Detection (gold, food, object, monster, trap, magic mapping, clairvoyance, crystal ball) | detect.c | ❌ MISSING | no handlers; telepathy only (core lighting.rs:97 can_detect_monster) | No mapping or detection tools. |
| Teleport within level | teleport.c tele/safe_teleds | 🟡 PARTIAL | `crates/nethacked-sim/src/props/effects/tele.rs` (teleportitis); scroll moves the hero to a random room centre (items.rs:379-387) | Teleportitis is done. No trap teleport. |
| Teleport control | teleport.c tele (Teleport_control) | 🟡 PARTIAL | `crates/nethacked-sim/src/props/effects/tele.rs` (question asked; the hero stays) | Choosing the position (getpos) is M6. |
| Level teleport | teleport.c level_tele | ❌ MISSING | the trap prints a message only (movement.rs:361-367) | |
| Teleporting monsters / no-teleport levels | teleport.c u_teleport_mon, noteleport_level | ❌ MISSING | items.rs:1089-1091 comment "not modelled" | |
| Room-and-corridor generation | mklev.c makerooms/makecorridors/join; rect.c | 🟡 PARTIAL | generator.rs:54-121: 4-6 rooms, rooms joined in sequence by L-shaped corridors cut straight through walls, no doors, no nroom/rect algorithm | Levels look nothing like NetHack (no doors, no dead ends). |
| Doors, secret doors, secret corridors | mklev.c dodoor/dosdoor, SCORR | ❌ MISSING | no Tile::Door/SecretDoor placement in generator.rs; no SCORR tile | Doors and secret doors are missing from the main dungeon. |
| Vaults and vault guards, niches, closets | mklev.c makevtele/makeniche | ❌ MISSING | no code | |
| Lit/dark rooms | mklev.c litstate_rnd | 🟡 PARTIAL | Room::is_dark (room.rs:48-72), but generator.rs never sets it | All generated rooms are lit. |
| Fountains, sinks, thrones, graves, trees, iron bars, ladders, altars in rooms | rm.h / mklev.c mkfount/mksink/mkaltar/mkgrave | 🟡 PARTIAL | Tile enum (types lib.rs:364-405) has altar/pool/moat/lava/drawbridge only | No quaffing from fountains, no sink-kicking, no thrones. |
| Shops (by type) | mkroom.c mkshop, shknam.c shtypes | 🟡 PARTIAL | one RoomType::Shop (room.rs:40-44); only the starting level spawns a shopkeeper and a fixed 5-item stock (world.rs:213-262); deeper "shop" rooms are empty because stairs.rs:659-770 spawns no shopkeeper; no shop types | Shopping is a single fixed general store on DL1 (plus Minetown). |
| Temples / priests | mkroom.c mktemple; priest.c | 🟡 PARTIAL | generator.rs:107-115 places an altar; priests are spawned only in Minetown and the Sanctum (stairs.rs:318, :492) | Random temples are unattended. |
| Zoos, throne rooms, beehives, barracks, graveyards, morgues, leprechaun halls, cockatrice nests, anthills, swamps | mkroom.c mkzoo/mkswamp etc. | ❌ MISSING | RoomType has Normal/Shop/Temple only (room.rs:40-44) | No special-room surprises. |
| Themed rooms | dat/themerms.lua | ❌ MISSING | no match for "themerm" | |
| Dungeon structure (dungeon.lua, branch placement) | dungeon.c, dat/dungeon.lua | 🟡 PARTIAL | core branch.rs:6-36: Dungeons of Doom is 5 levels; Mines at DL3, Sokoban and Quest at DL4, Gehennom at DL5 (Gehennom 6 levels, stairs.rs:16) | Very short game; no randomized branch depths. |
| Gnomish Mines filler levels | mkmap.c; dat/minefill.lua | 🟡 PARTIAL | dungeon mines.rs:24 own cavern generator; mines levels 1-5 (stairs.rs:313-380) | Mines are shorter, with no gnome/dwarf population tables. UNSURE about monster fill. |
| Minetown variants (7) | dat/minetn-1..7.lua | 🟡 PARTIAL | one fixed layout (dungeon mines.rs:83-160) with a lawful temple and a shop | No Orcish Town, no other variants, no random altar alignment. |
| Mines' End variants (3) + luckstone | dat/minend-1..3.lua | 🟡 PARTIAL | dungeon mines.rs:165; luckstone spawn stairs.rs:338-343 | One variant. |
| Sokoban (4 levels x 2 variants, C puzzles) | dat/soko1-1..soko4-2.lua | 🟡 PARTIAL | dungeon sokoban.rs:10: one synthetic level (4 boulders, 1 pit row) that ignores the `_floor` arg; core sokoban.rs push_boulder | No real puzzles, no Sokoban luck penalties, no bag/amulet prize choice. |
| Oracle | dat/oracle.lua; rumors.c | ❌ MISSING | no match for "oracle" in dungeon/sim level code | No consultations or centaur fountains. |
| Big Room (13 variants) | dat/bigrm-*.lua | ❌ MISSING | no match | |
| Rogue level | extralev.c | 🟡 PARTIAL | generator.rs:150 generate_rogue_level just calls the normal generator and is never wired into the sim | No Rogue tribute level. |
| Quest per role (home/locate/goal + fillers, 13 roles) | dat/<Role>-*.lua; quest.c | 🟡 PARTIAL | dungeon quest.rs:29-220: 3 generic levels; the role only switches lava/moat for the goal (quest.rs:190); per-role leader/nemesis/artifact config exists | Quest maps are the same for every role and have no filler levels. |
| Fort Ludios | dat/knox.lua | ❌ MISSING | generator.rs:143 stub (empty stone with stairs) never wired | |
| Medusa's level (4 variants) | dat/medusa-1..4.lua | ❌ MISSING | no level; Medusa gaze exists as a monster (sim monsters.rs:451) | No Medusa island. |
| Castle (drawbridge, wand of wishing) | dat/castle.lua | 🟡 PARTIAL | dungeon endgame.rs:13 generator exists, used only by demo, not reachable in the sim (`grep -i castle crates/nethacked-sim/src` no match) | No Castle in play. |
| Drawbridge (open/close by tune, destroy) | dbridge.c | 🟡 PARTIAL | core endgame.rs:11-40 model; the sim only destroys it with striking (items.rs:1054-1061); no passtune or playing | |
| Valley of the Dead | dat/valley.lua | 🟡 PARTIAL | dungeon gehennom.rs:14 (3 chambers); the Bell of Opening is placed here (stairs.rs:400-407), unlike C where it comes from the quest nemesis | |
| Gehennom mazes | mkmaze.c makemaze/walkfrom; hellfill.lua | 🟡 PARTIAL | dungeon gehennom.rs:71 builds 4-6 chambers with lava, not a true maze | No mazes. |
| Demon lairs (Juiblex, Orcus, Asmodeus, Baalzebub), fake wizard towers | dat/juiblex/orcus/asmodeus/baalz/fakewiz*.lua | ❌ MISSING | no generators | |
| Vlad's Tower | dat/tower1-3.lua | ❌ MISSING | generator.rs:136 stub, not wired; the Candelabrum spawns on the vibrating-square level (stairs.rs:440-473) | |
| Wizard's Tower | dat/wizard1-3.lua | ❌ MISSING | generator.rs:129 stub, not wired; the Book of the Dead spawns on the VS level | |
| Vibrating square / invocation | mkmaze.c, do.c invocation | ✅ PRESENT | Gehennom depth 5 (stairs.rs:414-480); core gehennom.rs | Ritual is playable in a compressed form. |
| Moloch's Sanctum | dat/sanctum.lua | 🟡 PARTIAL | dungeon gehennom.rs:150; stairs.rs:481-528 | Simplified layout. |
| Elemental Planes (Earth, Air, Fire, Water) | dat/earth/air/fire/water.lua; mkmaze.c movebubbles | ❌ MISSING | only the `EndgamePlane` enum (types lib.rs:229-235); no generators | |
| Astral Plane | dat/astral.lua | 🟡 PARTIAL | dungeon endgame.rs:92 generator used only by demo.rs:441; not reachable from the sim | No real endgame. |
| Tutorial levels | dat/tut-1/2.lua | ❌ MISSING | no match | |
| Special-level engine (sp_lev.c + Lua des.* API) | sp_lev.c, nhlua.c | ❌ MISSING | special levels are hard-coded Rust functions | Levels cannot be ported data-driven from dat/*.lua. |
| Stairs and branch stairs | stairs.c | ✅ PRESENT | Tile::Stairs/BranchStairs (types lib.rs:383-390); stairs.rs:775-1150 | Works within the compressed topology. |
| Level persistence on revisit | save.c savelev/getlev | ✅ PRESENT | stairs.rs:122 pack_current_level, :233 unpack_or_generate_level | Levels are kept. |
| Vision / line of sight | vision.c clear_path/view_from | 🟡 PARTIAL | dungeon fov.rs:11-80 symmetric raycasting with radius 8 (world.rs:628) instead of C's lit-room/unlimited LOS | Lit rooms are not fully visible from the doorway. |
| Light sources | light.c do_light_sources | 🟡 PARTIAL | dungeon fov.rs:83 compute_illumination; world.rs:609-630 carried lamps only; no floor light sources or light-emitting monsters | |
| Map memory (remembered terrain, objects, invisible markers) | display.c, rm.glyph/levl[][].seenv | 🟡 PARTIAL | the TUI draws only currently visible cells (nethacked-tui/src/main.rs:955-976); no remembered-glyph store (`grep -i remember crates/*/src` no match) | Terrain, objects and seen traps are remembered per level; 'I' markers and engravings are not (engine gaps); the terminal draws remembered cells dim; browser done |
| Engravings: types | engrave.c (DUST, ENGRAVE, BURN, MARK, ENGR_BLOOD, HEADSTONE) | 🟡 PARTIAL | core engraving.rs:9-14 has Burned/Carved/Marked/Dust; no blood or headstone | |
| Engravings: Elbereth and degradation | engrave.c, monmove.c onscary | ✅ PRESENT | core engraving.rs:31-110; sim actions/engrave.rs | Works. |
| Engrave-testing wands | engrave.c doengrave zapwand | ❌ MISSING | the medium is passed directly in ActionAst::Engrave (ast.rs:34-37) | No wand engrave-ID (moot without unidentified wands). |
| Gas clouds / regions | region.c | ❌ MISSING | `grep -i "gas cloud\|region" crates/nethacked-sim/src crates/nethacked-core/src` no match | No stinking cloud or poison-gas regions. |
| Bones files | bones.c savebones/getbones | 🟡 PARTIAL | [OB01-WAND-ID1](obligations/2026-10-07-ob01-wand-id1/README.md) preserves canonical/custom item identity and separate artifact metadata through local/native/remote bones and actual pickup/Zap; legacy missing identity remains omitted. Existing curse rolls/ghost and broader bones fidelity remain partial; stored in memory (world.rs:96) or on a network bones server (nethacked-agent/src/bones/) and only called from agent code (bones/mod.rs:28,45) | No local bones files in normal TUI play. UNSURE whether the web build calls it.; open from the October run: UI05-BONES-INPUTS |
| Polypiling | zap.c do_osshock/poly_obj | 🟡 PARTIAL | core polypile.rs:9 polypile_stack exists but the sim never calls it (`grep polypile_stack crates/nethacked-sim/src` no match) | Zapping polymorph at piles does nothing. |
