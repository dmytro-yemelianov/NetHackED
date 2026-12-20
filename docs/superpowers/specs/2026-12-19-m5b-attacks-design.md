# M5b: monsters that strike, use items and summon, and the Wizard

Status: design, 2026-12-19, on `feat/m5b` at `d6a39cf2`; revised the same day after the plan's review. Plan: `docs/superpowers/plans/2026-12-19-m5b-attacks.md` (new).
Roadmap: [M5 — Living monsters](../../roadmap.md#m5--living-monsters--xl), part M5b, release v0.9.0.

## Intent

After M5a a monster sees, walks, sleeps, carries and dies as in C, but when it
reaches the hero it strikes with the engine's own code: one round of to-hit and
damage, and a hand-written effect for some damage types, on the hero only. It
never breathes, throws, casts, steals, engulfs, explodes or uses what it carries.
A monster that strikes another monster does plain damage.

After M5b a monster's attack is C's: each of its attacks by type, with every
damage type's effect, against the hero and against other monsters alike. Dragons
breathe, soldiers fire arrows, kobold shamans cast, nymphs steal and teleport
away, an ochre jelly engulfs, a gas spore explodes, a floating eye paralyses
the hero who hits it. A monster quaffs, zaps, reads and wears what it carries. A
demon may be bribed. A long worm drags its tail. The Wizard of Yendor steals,
teleports, comes back and harasses the hero who killed him.

The owner's standing goal is a game indistinguishable from NetHack 5.0, with each
mechanic checked against C. The way of working is that of M5a.

**What M5b leaves as it is.** Shops, vault guards and temple priests are M5c
(v0.10.0). Trap effects, special levels and the Wizard's tower are M6. The hero's
polymorph, the hero's lycanthropy, the cures of afflictions and the hero's own
wands and spells are M7.

## What was measured (2026-12-19, `feat/m5b` at `d6a39cf2`)

**Size.** The M5a design counted M5b at 14,914 C lines over whole functions:
`mhitu.c`, `mhitm.c`, `mcastu.c`, `mthrowu.c`, `muse.c`, `wizard.c`, `minion.c`,
`steal.c`, `were.c` (11,260) and the damage functions of `uhitm.c` (3,654). This
design moves some of that out (the guardian angel, the polymorphed hero's attacks,
the hero's lycanthropy) and some in (the calls below: the ray, erosion,
explosions, three afflictions, long worms). The plan's cards add up to 18,521
lines (wave 0: 284; wave 1: 9,960; wave 2: 8,277; after the review of the wave 2 cards at gate 1, wave 2 is 9,289 and the plan 19,533), counted by `scripts/plan/engine_map.py
--size` over their **Ports** lines, functions with a counterpart included. Of the 9,782 lines in the nine files' functions with mechanics, 3,186 have
an engine counterpart already (`data/nethack-5.0/logic-index.json`).

**Engine:**
- **The seams of M5a.** `crates/nethacked-sim/src/mattack.rs` has `mattacku`, `mattackm` and `gazemu` as stubs: the first two run today's attack code, `gazemu` misses. `crates/nethacked-sim/src/muse.rs` has `find_defensive` and `find_misc`, which find nothing. Each calls `entered_stub`, so a test can see that a stub ran.
- **Today's attack code.** `resolve_monster_attacks` (`crates/nethacked-sim/src/combat.rs`) runs one round for any attacker and defender: to-hit `rnd(20 + i)` per melee slot, damage, absorption by the hero's armor. It draws a hit on the hero as n calls of `rnd(d)` where C calls `d(n, d)` (finding F137), and it has no knockback.
- **Damage types.** `hero_ad_damage` (`crates/nethacked-sim/src/ad_effects.rs`, a file of 518 lines) is one `match` over 36 damage types, for a monster that hits the hero. A monster that hits another monster does plain damage. Of C's 39 `mhitm_ad_*` handlers, four have a `// C:` citation (`mhitm_ad_blnd`, `mhitm_ad_deth`, `mhitm_ad_heal`, `mhitm_ad_plys`), each for the hero's side only.
- **No ray and no explosion.** No engine function is a counterpart of `dobuzz`, `zhitm`, `zhitu` or `explode`. A breath at the hero is a shortcut (`monster_breathes` in `crates/nethacked-sim/src/monsters.rs`): C's draws for the hit and the damage, with no path, bounce or burnt items; nothing breathes at a monster.
- **The hero held or engulfed.** `HeroPlight` (`crates/nethacked-sim/src/sight/plight.rs`) has C's `u.ustuck` and `u.uswallow`. `set_ustuck` holds the hero only when the hero hits a hidden mimic; no monster holds or engulfs the hero. There is no `u.uswldtim`.
- **Theft.** `steal`, `mpickobj`, `relobj`, `mdrop_obj` and the worn-item removal of `steal.c` have counterparts; `stealgold`, `stealarm`, `stealamulet` and seduction (`doseduce`) have none.
- **Items in monsters' hands.** The three random items of creation (`rnd_defensive_item`, `rnd_offensive_item`, `rnd_misc_item`) and `searches_for_item` are C's (M5a). Nothing uses them.
- **Markers.** 140 lines of product code name M5b as the owner of something left out.

**Data.** Every species' attacks are in `MonsterDef` (from `include/monsters.h`), and `nethacked-types` has `AttackType` and `DamageType` with every `AD_*` of C and every `AT_*` but the wildcard `AT_ANY`. Not yet generated: `mcast_data`, `mon_cleric_spells` and `mon_wizard_spells` (mcastu.c:20-36), `elementals` (minion.c:11), `random_insult` and `random_malediction` (wizard.c:824-845), `hallublasts` (mthrowu.c:31), `flash_types` (zap.c:71), `destroy_strings` (zap.c:5778) and `explosion` (explode.c:11).

**Parity.** The sections of [monsters-combat.md](../../parity/monsters-combat.md) that are M5b's hold 44 rows: `mhitu.c` 35–57, `mhitm.c` 58–60, `mcastu.c` 70–71, `muse.c` 72–74, `mthrowu.c` 75–77, `steal.c` 89–91, `minion.c` 92–93, `worm.c` 109, `wizard.c` 110–112, `explode.c` 113. 4 are ✅, 14 🟡, 26 ❌. Row 65 (`passive`) is M5b's too. M5a moved parts of 19 more rows of this file and of two rows elsewhere here (its *Exit* table).

**C facts the plan rests on** (each read in the source):
- `mattacku` (mhitu.c:491-952) works out where the monster takes the hero to be, then goes over the monster's attacks in order and sends each by its type: melee to `hitmu`, `AT_GAZE` to `gazemu`, `AT_EXPL` to `explmu`, `AT_ENGL` to `gulpmu`, `AT_BREA` to `breamu`, `AT_SPIT` to `spitmu`, `AT_WEAP` at range to `thrwmu`, `AT_MAGC` to `buzzmu` or `castmu` (mhitu.c:812-930). Missing a displaced or invisible hero is `wildmiss`.
- `hitmu` (mhitu.c:1144) and `mdamagem` (mhitm.c:1016) both call `mhitm_adtyping` (uhitm.c:4782), which sends the damage type to its `mhitm_ad_*` handler. Each handler has three branches: the hero attacks a monster, a monster attacks the hero, a monster attacks a monster. The hero's branch is reached only from `damageum`, the attacks of a polymorphed hero.
- `mattackm` (mhitm.c:293-592) is `mattacku`'s twin for two monsters, with `hitmm`, `gazemm`, `explmm`, `gulpmm` and, after each attack made within reach, the defender's `passivemm` (mhitm.c:572-575).
- A breath, a ray spell and an attack wand of a monster are one call: `buzz` and `dobuzz` (zap.c:4780), which walks the ray, bounces it and calls `zhitm` (zap.c:4238) or `zhitu` (zap.c:4401) for whoever it meets and `zap_over_floor` (zap.c:5141) for the floor.
- `explode` (explode.c:199) burns, freezes or poisons a 3×3 area around a point. A monster's own explosion goes through `mon_explodes` (explode.c:1019): the `AT_EXPL` attack of a light or a sphere from `explmu` and `explmm`, and a gas spore's `AT_BOOM` from its death (mon.c:3233).
- `castmu` (mcastu.c:130) chooses a spell with `choose_monster_spell` and casts it through one `mcast_*` function per spell.
- `use_defensive` (muse.c:796), `use_offensive` (muse.c:1824) and `use_misc` (muse.c:2383) act on what `find_defensive`, `find_offensive` and `find_misc` chose.
- `tactics` (wizard.c:369) is the turn of a covetous monster: it goes for the Amulet or another artifact, or teleports away to heal. `intervene` (wizard.c:785) and `resurrect` (wizard.c:715) run after the Wizard dies.
- `cutworm` (worm.c:372) cuts a long worm in two; `worm_move` (worm.c:195) drags its tail.

**The oracle kit** records the hero's commands, the draws, the messages, a `level` block and one `mon` line per monster each turn (M5a). A scenario places a named monster with `des.monster`. No recorded trace has a monster that breathes, casts, steals or uses an item.

## Decisions already made (by the owner)

- M5 ships in three releases, each with its own specification, plan, branch review and pull request (2026-12-13).
- A lane's agent checks only the crates it changed and those that depend on them (`scripts/check-lane.sh`); the full check runs on the merged tree at a gate.
- No agent kills a process by name. The C tree is read-only. No browser with a window.
- Opus ports C. Sonnet does tools, wiring, frontends and mechanical work. Haiku does chores. Batches run as the agent types `porter`, `worker` and `chore`, from the output of `scripts/plan/brief.py`; the owner's profile sets the effort: `xhigh` for `porter` and `chore`, `medium` for `worker` (2026-12-18).
- A review runs after every gate, on that gate's diff, and the milestone ends with a short review of the whole branch. While the Fable limit is out (until 2026-12-25) a review runs on Opus and does not wait (2026-12-18).
- The spec and plan of M5b are drafted on Opus, in a new session (2026-12-18).
- Saves need no backward compatibility during development. The orchestrator merges its own pull requests once CI is green.

## Calls made in this design

The owner agreed to all nine on 2026-12-19.

1. **C's ray goes into M5b**: `buzz`, `dobuzz`, `zhitm`, `zhitu`, `zap_hit`, `zap_over_floor`, `burn_floor_objects` and `resist` (zap.c, about 1,100 lines). A breath, a ray spell (`buzzmu`) and a monster's attack wand all go through it, and no milestone has it. The hero's wands (M7) will call the same function. `resist` was M7's in M5a's exit table (row 3); it comes here because `zhitm` needs it.
2. **Erosion and burnt items go into M5b**: `erode_obj` (trap.c:171), `erode_armor` (uhitm.c:126), `destroy_items` and `maybe_destroy_item` (zap.c), about 540 lines. The rust, corrosion and rot of `AD_RUST`, `AD_CORR` and `AD_DCAY`, and the potions and scrolls that fire, cold and lightning destroy, need them.
3. **Three afflictions, start to end**: C's setters `make_stoned`, `make_slimed`, `make_sick` (potion.c:137-240) and their countdowns `stoned_dialogue`, `slime_dialogue`, `sickness_dialogue` (timeout.c), with their branches of `nh_timeout`, about 240 lines. The roadmap gives the timed afflictions to M7; their causes come with M5b, and a stoning that never ends is not C's. The cures (a lizard, an acidic corpse, prayer) stay M7.
4. **Explosions**: `explode`, `explosionmask`, `engulfer_explosion_msg` and `mon_explodes` (explode.c), about 700 lines, for a monster's explosion (call `mon_explodes` above) and for a monster unsliming itself with a scroll of fire (`muse_unslime`, muse.c:3150). The scroll of fire as `use_offensive`'s weapon is `#if 0` in C. `scatter` and burning oil stay with their callers (M6, M7).
5. **The polymorphed hero's attacks stay M7**: `hmonas`, `damageum`, `explum`, `gulpum` (uhitm.c, about 760 lines). The hero's branch of each `mhitm_ad_*` handler is ported with the rest of the handler, because it is the same function, and is compared with C through the kit's record of single calls.
6. **Lycanthropy**: the monster's side of `were.c` (`were_change`, `counter_were`, `were_beastie`, `new_were`, `were_summon`) is M5b. The hero's side (`you_were`, `you_unwere`, the change at night) is M7. `AD_WERE` on the hero calls `set_ulycn`, as C does, and nothing changes the hero before M7.
7. **Placed by their levels, later**: the guardian angel (`gain_guardian_angel`, `lose_guardian_angel`) is M5c, as M5a's exit table says. Player monsters (`mplayer.c`, row 114) and Vlad, Croesus and Medusa (row 119) come with their levels in M6.
8. **The Wizard is staged, not placed.** His tower is M6. M5b ports his turn, his harassment and what the Amulet does to the hero who carries it; tests stage him with the `stage` action.
9. **Long worms are M5b** (all of `worm.c`), as M5a's design decided (its call 4).

**Calls the plan's review added** (2026-12-19; the owner left them to the orchestrator, who kept all five):

10. **Shared helpers first (H0).** `hitmsg`, `mhitm_mgc_atk_negated`, `magic_negation`, `u_slip_free`, `mdamageu`, `xdrainenergym`, `slept_monst`, `mswings_verb`, `cvt_adtyp_to_mseenres`, `cvt_prop_to_mseenres`, `monstseesu` and `monstunseesu` are called by more than one wave-1 lane, so one Opus card ports them after X1, and the lanes call them as ported. `magic_negation` covers a monster's armor too (monsters-combat row 56).
11. **The calls of wave-2 functions are written at gate 0**, as stubs at their C call sites, so no wave-2 lane edits another lane's file: `dochug` (`tactics`, `demon_talk`, the muse calls, `castmu`, `wormhitu`, `cuss`), `m_move`, `m_calcdistress` (`were_change`), `normal_shape` (`new_were`), `m_detach` (`wizdeadorgone`, `thiefdead`), the turn loop (`amulet`, `intervene`), `known_hitum` and `thitmonst` (`cutworm`). `resurrect` from `goto_level` waits for the endgame (M6).
12. **Moves between cards:** `explmu` and `explmm` to the attack loops (H1, H2), `rustm` and `failed_grab` to H1, `mon_to_stone` to D2, `doseduce` and `mayberem` to C2 (with the summoning of demons), `mhitm_ad_were`, `set_ulycn` and `usmellmon` to W1, `make_corpse`'s special drops to L1.
13. **Left for M7:** the hero's theft from a monster (`steal_it`), and the damage of a non-weapon or a potion the hero hits with (`hmon_hitmon_misc_obj`, `hmon_hitmon_potion`).
14. **The markers no card owns** are listed by file in the plan (Q2), each ported or moved to a named milestone.

**Calls made at gate 1** (2026-12-19, by the orchestrator, when the cards of wave 2 were written):

15. **One task records the traces of wave 2 (O8)**, before the wave, in lane `oracle`. Each lane would otherwise edit the kit's `record.py`, `orcattack.h` and `rnglog.patch` at once.
16. **Four pieces of state are added after X1**: `AttackGlobals.off_map` and `mon_currwep` (X5, at gate 1; see 19), and by their cards `PlnMsg::Enum` (U1) and a question variant with the stop and resume of a monster's move (C2). No other.
17. **`com_pager` for the common texts is Y1's**, with the lines `angel_cuss` and `demon_cuss` extracted from `dat/quest.lua` by X4. The rest of `questpgr.c` stays M8.
18. **X5 makes the seams of wave 2 at gate 1** (two fields of `AttackGlobals`, the `off_map` skip in `m_at`, `known_hitum`'s out-parameter, the stubs `make_blinded` and `make_confused`, `night` and `noteleport_level` visible, `WIZAPP`, `no_of_wizards` in the loader), so no two lanes of wave 2 change one signature.
19. **`mon_currwep` is the fourth piece of state of wave 2**; X5 adds it with `off_map`.
20. **`demon-minion` cannot be staged in C** (no `msummon` path reaches a hostile Angel); C2's minion is tested in the world only. `worm_nomove` likewise (no call in any trace).
21. **Y1 and L1 are two batches of lane `wizard`** (1,071 and 1,271 C lines; 2,342 together, over the cap of 2,200). L1 is a new agent in the same worktree after Y1's commit. Moving L1 to lane `misc` instead would make that lane's chain longer (2,494) and gives nothing: the shared lines are settled in the wave 2 preamble either way.
22. **F1's open gaps get owners in M5b.** The flight of a badly hurt target in `known_hitum` (uhitm.c:625-633) goes to L1, which already writes that body. `u.ux0`, `u.uy0` and `URETREATING` go to Q1, not M7: C's only reader is `thrwmu`, an M5b function, four turn traces stop at it, and the kit already records the two fields. `touch_artifact` for a monster's `select_hwep` stays M7, with the artifacts. The nine tests M5a left ignored for the attack cards go to Z1. F150 and F151, the trace loader's, go to F2.

## Goals, non-goals, anti-goals

**Goals:**
1. **C's attack loop** against the hero and between monsters, with misses at an image, knockback, and the defender's passive answer.
2. **One handler per damage type**, shared by the hero and the monsters, with every side effect C has: poison, level drain, stoning, sliming, sickness, paralysis, sleep, blinding, theft, teleport, erosion, burnt items, engulfing, digestion, holding, lycanthropy, polymorph.
3. **Ranged attacks:** thrown and fired missiles, spit, breath and the ray, gazes, explosions.
4. **Spells:** the mage's and the cleric's lists, the ray spells, summoning.
5. **Items in use:** a monster heals, escapes, attacks and helps itself with what it carries, as `muse.c` decides.
6. **Theft and seduction**, with C's teleport away and armor taken off.
7. **Demons and minions:** summoning, demon princes' talk and bribes, minions of an angry god.
8. **The Wizard of Yendor**, covetous monsters, the Amulet's effects, the harassment after his death.
9. **Long worms and were creatures** as C moves, cuts and changes them.
10. **Both frontends** show what is new: the hero engulfed, a worm's tail, a ray, an explosion, the lines of each attack.

**Non-goals** (milestone in brackets):
- Shopkeepers, guards and priests as C moves them; the guardian angel. (M5c)
- Traps acting on monsters, the special levels, the Wizard's tower, player monsters, the riders' and the bosses' levels. (M6)
- The hero's polymorph and lycanthropy, the cures of afflictions, the hero's wands and spells, artifacts' powers. (M7)
- Hallucinatory names of monsters and rays. (M8)

**Anti-goals.** M5b fails, even with green tests, if:
- a damage type has two implementations, one for the hero and one for monsters;
- `hero_ad_damage` or `resolve_monster_attacks` still runs after gate 1;
- a ray, an explosion or a spell is written for one caller instead of C's shared function;
- a replay passes because the harness skips what differs.

## Approaches considered

**How the new attacks replace the old.**
- **A. Grow `ad_effects.rs`** damage type by damage type. Always playable, but the hero and the monsters keep two codes, and no monster-against-monster trace replays until the end.
- **B. Port C's dispatch first and fill it by card.** Wave 0 writes `mhitm_adtyping` with C's table, each entry a stub that runs today's code for the hero and plain damage for a monster. Each card of wave 1 replaces the stubs of its handlers; the attack loops replace the two seams. The old code goes when its last caller does, at gate 1.

**Pick B.** Every lane stays playable, and each handler is compared with C on its own before the loops that call it land.

**How an attack is replayed.**
- **A. Build each scene in a Rust test.**
- **B. The kit records scenes** (a named monster next to the hero, with what it carries) and the replay compares every draw, message and `mon` line, as for M5a; a handler is also recorded as a single call, with the state before and after.

**Pick B.** One loader serves all three parts of M5, and the single calls let wave 1 compare a handler before its caller exists.

## Design

### Part 1. Extraction, state and seams (lane `sim`, Sonnet)

- **X0** generates the tables listed under *Data*.
- **X1** adds state and seams; its defaults change no golden:
  - C's `struct mhitm_data` and `mhitm_adtyping` with one stub per handler, as above;
  - `u.uswldtim` beside `u.ustuck` and `u.uswallow`, and the fields of `struct you` and `struct monst` the wave 1 and wave 2 cards read and the engine lacks (the plan lists them, from `engine_map.py`);
  - a stub with a fixed signature for every function one lane calls in another (the plan's table: the handlers, `buzz`, `explode`, `mon_explodes`, `m_throw`, `m_lined_up`, `msummon`, `castmu`, `buzzmu`, `cutworm` and the rest);
  - the calls of wave-2 functions at their C call sites (call 11);
  - empty modules for every card.
- **H0** (Opus, after X1) the shared helpers of call 10.

### Part 2. The attack loops (lane `hit`)

- **H1** `mattacku` and `hitmu`: where the monster thinks the hero is, `wildmiss`, the swing and miss lines, `could_seduce`, `mhitm_ad_phys`, `mhitm_adtyping`, `explmu`, `rustm`, `failed_grab`. It calls `summonmu` (C2), the offensive items (U2) and the knockback (M1) through their stubs, and deletes `todays_attack_on_hero` with the shortcuts it ran.
- **H2** `mattackm` and its family: `hitmm`, `mdamagem`, the noises heard unseen, `attk_protection`, `explmm`, the defender's `passivemm` after each attack within reach. It deletes `resolve_monster_attacks`.

### Part 3. Damage (lanes `damage` and `grab`)

- **D1** fire, cold, lightning, acid; rust, corrosion, rot, disenchanting and energy drain; erosion of what is worn and wielded; burnt and frozen items.
- **D2** poison, level drain, stoning, sleep, paralysis, slowing, confusion, stun, blinding, death, sliming, and the three afflictions of call 3; `monstone` and `mon_to_stone`.
- **G1** the handlers of theft (gold, items, the Amulet, seduction) and `steal.c`: `steal`, `stealgold`, `stealarm`, `stealamulet`, the worn-item removal, `thiefdead`. The foocubus's `doseduce` is C2's.
- **G2** teleport, curse, brain eating, polymorph, healing, hallucination, legs, famine, pestilence, disease.

### Part 4. The ray and explosions (lane `ray`)

- **R1** `dobuzz` with its hits on monsters, the hero and the floor, `resist`, breath (`breamu`, `breamm`).
- **R2** `explode` and `mon_explodes`, which `explmu`, `explmm` (H1, H2) and the gas spore's death call.

### Part 5. Missiles (lane `throw`)

- **M1** `thrwmu` and `m_throw`: choosing and firing missiles, multishot, the hit on the hero and on monsters, catching, spit, iron bars, a boomerang's return. Knockback (`mhitm_knockback`, `m_is_steadfast`) and the flight it causes (`hurtle`, `mhurtle`).

### Part 6. Engulfing, gazes and passives (lane `engulf`, wave 2)

- **E1** `gulpmu`, `expels`, `gulpmm`, digestion, holding (`mhitm_ad_stck`, `mhitm_ad_wrap`); `gazemu`, `gazemm`; `passiveum`, `passivemm`, `passive`. Sight and movement read `u.uswallow` where C does (S1 left "being engulfed" to M5b).

### Part 7. Items in monsters' hands (lanes `muse` and `misc`, wave 2)

- **U1** defensive: `find_defensive`, `use_defensive` and the messages of quaffing, reading, zapping and blowing.
- **U2** offensive: `find_offensive`, `use_offensive`, `mbhit`, `mbhitm`.
- **U3** the rest: `find_misc`, `use_misc`, looting a container, curing stoning and sliming.
- **W1** were creatures: `were_change`, `new_were`, `were_summon`, the `AD_WERE` handler with `set_ulycn`, what the hero smells (`usmellmon`).

### Part 8. Spells, demons, the Wizard, worms (lanes `cast` and `wizard`, wave 2)

- **C1** `castmu`, `choose_monster_spell`, every `mcast_*`, `buzzmu`.
- **C2** `msummon`, `summon_minion`, `demon_talk`, `bribe` and the demon lords; the foocubus's `doseduce` and `mayberem`.
- **Y1** `wizard.c`: the Amulet, covetous monsters, `nasty`, `clonewiz`, `resurrect`, `intervene`, `cuss`.
- **L1** `worm.c`, and `make_corpse` with C's special drops.

### Part 9. Commands and frontends (wave 3)

- The engine names every new line in both languages, as `impl Messages` functions.
- `stage` places a monster with items, a hero held, engulfed, stoning or slimed, and the Wizard.
- The terminal and the page draw the hero engulfed (C's `swallowed`), a worm's tail, a ray and an explosion, from the screen the engine gives them.

### Part 10. Oracle (lane `oracle`, Sonnet)

The kit records the scenes, and the loader stages them:

| Trace | What it records | Replayed by |
|---|---|---|
| `hit-*` | a monster of each melee damage type next to the hero, 50 turns | H1, D1, D2, G1 |
| `mm-*` | two hostile monsters, and a pet, fighting | H2 |
| `calls-mhitm` (call records) | every `mhitm_ad_*` handler, all three branches, and the helpers of H0 | H0, H1, D1, D2, G1, G2, E1, W1 |
| `ray-*` | a dragon's breath at the hero and at a monster, bounces, a wand of fire in a monster's pack | R1, U2 |
| `boom-*` | a gas spore killed next to the hero, a yellow light | R2 |
| `throw-*` | a soldier with arrows, a dart thrower, a cobra's spit | M1 |
| `steal-*` | a nymph, a leprechaun, an incubus | G1, C2 |
| `engulf-*` | a fog cloud, an ochre jelly, a purple worm; the hero hitting a floating eye and a gelatinous cube | E1 |
| `muse-*` | monsters with healing potions, a wand of digging, a wand of striking, a potion of invisibility | U1, U2, U3 |
| `cast-*` | a kobold shaman, an orc shaman, a high priest | C1 |
| `demon-*` | a succubus summoning, a demon prince's bribe | C2 |
| `wizard-*` | the Wizard staged with the hero carrying the Amulet; after his death | Y1 |
| `worm-*` | a long worm for 200 turns, cut by the hero | L1 |
| `were-*` | a werejackal for 300 turns | W1 |

The kit also fixes finding F135 (the corpse timer and the order of the floor).

### Part 11. Order of work

| Wave | Opus (C lines, about) | Sonnet |
|---|---|---|
| 0 | Helpers: H0 (284), after X1 | X0 tables → X1 state and seams; O7 the kit's scenes; X2 the loader; F139; the guard hooks in the repo |
| 1 | Hit: H1, H2 (2,030) · Damage: D1, D2 (2,081) · Grab: G1, G2 (2,080) · Ray: R1, R2 (1,985) · Throw: M1 (1,784) | F1 fixtures at gate 1 |
| 2 | Engulf: E1 (1,740) · Muse: U1, U2 (1,927) · Misc: U3, W1 (1,223) · Cast: C1, C2 (2,057) · Wizard: Y1 (1,071), then L1 (1,271) as a second batch | X5 seams at gate 1; F2 fixtures at gate 2 |
| 3 | the hero inside an engulfer; the repairs of findings F78, F83, F95, F110, F132, F136, F137, F138 (`meverseen` mid-turn), F140; the markers left | wiring, terminal, page, cleanup |

No batch is over 2,200 lines (the plan's *Batching*, from `--size`). Wave 1 has five Opus lanes, the most the run protocol allows at once.

## Exit

The targets marked *moved on* were ✅ or "✅ when their other milestones' items are done" until the close of M5b. `scripts/plan/exit_rows.py` checked each row against the code and the call tree: every open item belongs to a later milestone or to the interface (ui), none to a card of M5b, and the owner moved them on (2026-12-20).

| Row | Target |
|---|---|
| monsters-combat 35, 42, 49, 52, 57, 58, 70, 71, 89–92, 121 | ✅ |
| monsters-combat 36 AD_PHYS | 🟡, moved on: artifact_hit and shade_miss are M7's |
| monsters-combat 37 AD_FIRE / AD_COLD (resistance zeroes damage) | 🟡, moved on: the hero as the attacker (damageum, M7-18: only a polymorphed hero reaches that branch); ignite_items after her pack burns (M7). burnarmor is ported (`sim/elements.rs:75`) and called where C calls it (zap, explode, mcastu, gazemu); C's mhitm_ad_fire does not call it |
| monsters-combat 38 AD_DRST / DRDX / DRCO (poison, attribute loss, instadeath) | 🟡, moved on: the hero as the attacker (damageum, M7-18: only a polymorphed hero reaches that branch) |
| monsters-combat 39 AD_DRLI (level drain) | 🟡, moved on: the hero as the attacker (damageum, M7-18: only a polymorphed hero reaches that branch) |
| monsters-combat 40 AD_STON (stoning touch) | 🟡, moved on: the hero's own stoning touch (trap.c minstapetrify), the new moon, the delayed killer's name, flooreffects of a boulder that falls out (M6) |
| monsters-combat 41 AD_SLOW / AD_PLYS / AD_STUN | 🟡, moved on: riding's line (the steed, M7); the potion (potion.c, M7) and the chest trap (trap.c, M6) set their reasons with their own code |
| monsters-combat 43 AD_SGLD / AD_SITM / AD_SEDU (gold and item theft) | 🟡, moved on: the hero's own theft (steal_it, with hmonas, M7-18); shop bills for stolen goods (M5c) |
| monsters-combat 44 AD_SSEX (seduction, foocubi) | 🟡, moved on: a polymorphed hero's body parts in the lines (M7), the date of February 29 (ld) |
| monsters-combat 45 AD_ELEC / AD_ACID / AD_MAGM / AD_SLEE / AD_DISN | 🟡, moved on: the hero as the attacker (damageum, M7-18: only a polymorphed hero reaches that branch) |
| monsters-combat 46 AD_RUST / AD_CORR / AD_DCAY / AD_ENCH (equipment damage) | 🟡, moved on: the hero as the attacker (damageum, M7-18: only a polymorphed hero reaches that branch) |
| monsters-combat 47 AD_BLND / AD_CONF / AD_HALU | 🟡, moved on: the hero as the attacker (damageum, M7-18: only a polymorphed hero reaches that branch) |
| monsters-combat 48 AD_TLPT / AD_LEGS / AD_STCK / AD_WRAP / AD_DGST (engulf-digest) | 🟡, moved on: wounded legs are not set (set_wounded_legs, F164); a polymorphed hero's Swimming against a drowning wrap, the steed and the leash and the ball and chain of gulpmu (M7); snuff_lit of her lit objects and reset_utrap (M6); reset_occupations (M5c) |
| monsters-combat 50 AD_DISE / AD_PEST / AD_FAMN / AD_DETH (Riders) | 🟡, moved on: no Riders yet (M6) |
| monsters-combat 51 AD_SLIM / AD_POLY / AD_HEAL / AD_DRIN / AD_CURS / AD_RBRE | 🟡, moved on: the hero's own polymorph by AD_POLY (polyself, M7); no wall clock, so a gremlin never curses the hero (night() is false, M7) |
| monsters-combat 53 Explode-on-hit (AT_EXPL, `explmu`) | 🟡, moved on: ugolemeffects of a golem form (M7); is_waterwall of the Plane of Water (M6) |
| monsters-combat 54 Gaze attacks (`gazemu`) | 🟡, moved on: ugolemeffects and poly_when_stoned of a golem form, and ignite_items of a pyrolisk's fire (M7) |
| monsters-combat 55 Hero passive vs monster (`passiveum`) | 🟡, moved on: the hero has no monster form before M7 (polymon, rehumanize, split_mon of the hero) |
| monsters-combat 56 Magic cancellation (MC) | 🟡, moved on: the artifacts' SPFX_PROTECT (M7) |
| monsters-combat 72 Defensive item use (healing potions, teleport, digging to escape) | 🟡, moved on: trap doors, holes and ladders (M6); the hole a wand of digging makes (maketrap is not ported, trap.c, M6); bhito on objects (M7) |
| monsters-combat 73 Offensive item use (attack wands, potions, scrolls) | 🟡, moved on: the boulders of the scroll of earth (M7); potionhit on what a potion hits (M7); in_your_sanctuary (M5c); the Rogue level and the Plane of Earth (M6) |
| monsters-combat 74 Misc item use (speed, invisibility, polymorph) | 🟡, moved on: a monster that loses its next move ends at movement 0, not below it (ActorRecord.movement is unsigned; finding F179, M5c) |
| monsters-combat 111 Post-Amulet harassment (`intervene`, `nasty`, `aggravate`, `cuss`) | 🟡, moved on: the magic portal the worn Amulet feels (`amulet`, wizard.c:74-86, M6); the Wizard's Tower (M6); a hallucinated glow colour (M8); the Ukrainian texts of the pager (the tables are English; F195, M6) |
| monsters-combat 112 Covetous `tactics` (steal and teleport) | 🟡, moved on: the Wizard's Tower (M6); ladders (M6); a shopkeeper or priest at home (M5c) |
| monsters-combat 110 Wizard of Yendor placement and resurrection (`resurrect`) | 🟡, moved on: nothing places him in his Tower (M6); the call when she changes level (do.c:1889, M6) |
| monsters-combat 59 Hostiles attacking pets, monster infighting (`fightm`) | 🟡, moved on: gas clouds (update_monster_region, M6) |
| monsters-combat 60 `passivemm`, `gulpmm` | 🟡, moved on: snuff_lit of a swallowed monster's lights (M6) |
| monsters-combat 65 Floating-eye passive paralysis, acid passive, etc. (`passive`) | 🟡, moved on: a golem form's ugolemeffects, poly_when_stoned and hliquid (M7) |
| monsters-combat 75 Monster throws or fires missiles (`thrwmu`, `m_throw`, `monmulti`) | 🟡, moved on: iron bars and sinks (M6); potionhit and shade_miss (M7) |
| monsters-combat 76 Spit (`spitmu`) | 🟡, moved on: the sound of the rattle (Soundeffect, ui) |
| monsters-combat 77 Breath (`breamm`) | 🟡, moved on: the poison gas cloud (create_gas_cloud, M6); the steed (M7); ignite_items (M7); shop damage (M5c) |
| monsters-combat 93 `summon_minion` (god's minion on prayer or anger) | 🟡, moved on: its callers, prayer and the altar (M6, M7) |
| monsters-combat 109 Long worms (segments, `cutworm`) | 🟡, moved on: the hero hidden under a tail (M7); count_wsegs in dig.c and trap.c (M6); sp_lev's flips and mkmaze's remove_worm calls (M6); riding (M7); mstatusline's wseg_at (M8); detect_wsegs (M7); size_wseg and the sanity checks (M8) |
| monsters-combat 113 Monster explosions (gas spore, light) and fireball area damage | 🟡, moved on: scatter and burning oil (M6, M7); golems and ignition (ugolemeffects, ignite_items, M7); shop damage (M5c) |
| monsters-combat 3 "MR %" | 🟡, moved on: the hero's own wands and spells that hit a monster outside the ray code (bhitm, spelleffects) do not call it yet (M7, zap.c and spell.c); shieldeff_mon of a resisted blow (M8) |
| monsters-combat 26 Lifesaving, vampire shifting, stoning monsters (`monstone`) | 🟡, moved on: the hero's bare touch of a cockatrice that stones a monster at once (minstapetrify, F159); a boulder that fills a pool (flooreffects, M6); the end_burn of a lit object and the snuff_lit of a statue's pack (light sources, M6); the hero swallowed by a digester who jumps through the new statue (M5c); a stoned vampire that rises (vamp_stone, M7) |
| monsters-combat 10 Starting weapons (`m_initweap`) | 🟡, moved on: the monarch of elves on the Plane of Earth and the Rogue level (M6) |
| monsters-combat 14 Monster growth from kills (`grow_up`) | 🟡, moved on: the threshold of the elemental planes (is_home_elemental, M7) |
| monsters-combat 16 Corpse on death (`make_corpse`, `corpse_chance`) | 🟡, moved on: burying and graveyards (CORPSTAT_BURIED, bury_an_obj, M6); bypass_obj (M6); a revived horn's degraded_horn and the globs' SHRINK_GLOB timers (M7); globby_bill_fixup (M5c) |
| monsters-combat 20 Shapeshifters (chameleon, `newcham`) | 🟡, moved on: the Rogue level's upper case and second draw (M6); wiz_force_cham_form (M6); mselftouch of a cockatrice corpse in hand and bypass_obj (M6); the steed, the leash, a monster's cancellation and an endgame player monster's title (M7) |
| monsters-combat 27 Approach hero | 🟡, moved on: shk_move, gd_move, pri_move, quest_talk and a vault guard that vanished (M5c); gas clouds (m_in_out_region), the demon court's noteleport_level, trees that need an axe, W_NONDIGGABLE walls (M6); a hero who mimics an object or throws boulders (M7) |
| monsters-combat 31 Sleeping or waiting monsters, `disturb` | 🟡, moved on: the buried zombies that disturb_buried_zombies wakes (mon.c:4398, M6); the hider that wakeup uncovers under forcefight (mon.c:4344-4348; the engine keeps no forcefight flag, F109); the priest and the shopkeeper in wakeup's tail (M5c); the Wizard's Tower in aggravate (wizard.c:497-503, M6) |
| monsters-combat 80 Pets follow on stairs (`keepdogs`, `losedogs`) | 🟡, moved on: the leash (M7), the Wizard and shopkeepers who follow (M5c) |
| monsters-combat 83 Pet goal and movement (`dog_goal`, `dog_move`) | 🟡, moved on: the leash and the steed (M7); a guardian angel (lose_guardian_angel, M5c); EMIN and EPRI alignments (M5c); dog_move's calls of goodpos, pronoun_gender, set_apparxy and whimper, and mon_offmap after dog_invent (M5c wave 0: dogmove.c is a done file) |
| monsters-combat 85 Pet displacement | 🟡, moved on: the god's anger (u.ugangr, M7) |
| monsters-combat 87 Abuse, `wary_dog`, untaming, killing-pet penalty | 🟡, moved on: a kick (dokick.c:72, kick_monster is not ported, M5c wave 0: dokick.c is a done file); a pet freed from a bear trap (trap.c:5486, M6); a wand's blow at a pet (zap.c:415, M7); a revived corpse's or a statue's wary_dog (zap.c:1005 M7, trap.c:766 M6); m_unleash (M7); make_happy_shk (M5c); spoteffects and flooreffects of a kill (M6) |
| objects-dungeon "Vision / line of sight" | 🟡, moved on: under water and gas clouds, the Rogue level and detection through water (M6); a hero in a glowing shape and Warn_of_mon (M7) |
| flow-ui "Main turn loop" | 🟡, moved on: the sounds of a level (dosounds, M5c); polymorph and the hero's lycanthropy (the delayed change of teleportitis_and_polymorph, M7) |

## Done when

- Every row above has its target, with a test or a replayed trace as evidence (`scripts/check-parity-evidence.py`).
- Every trace of Part 10 replays without a skip that the report does not list.
- `hero_ad_damage`, `resolve_monster_attacks` and `todays_attack_on_hero` are gone, with the shortcuts they ran (`monster_breathes`, `monster_ranged_breath`, `monster_gazes`, `cast_monster_spell`, `seduce_hero`), and every damage type goes through `mhitm_adtyping`.
- No product line names M5b: each marker is ported or names a later milestone.
- `scripts/check-all.sh`, the docs check, the page tests, the Linux clippy and `cargo check -p nethacked-py` pass.
- Each gate's review has no open confirmed finding.
- Both frontends were checked in a headless run with a breathing dragon, a nymph and the hero engulfed.
- v0.9.0 is released, and the pages serve it.

## Risks

- **The game gets much harder.** Breath, wands, theft and spells arrive at once. This is C's game; the release notes must say it.
- **One handler, three callers.** A handler that is right for the hero and wrong for a monster passes the hero's traces. The call records test all three branches; a card is done when its handlers pass them.
- **The ray touches the floor.** `zap_over_floor` melts ice, burns webs and boils pools, which are M6's terrain. What has no terrain yet is `// not modelled: <what> (M6)`, and the card says which.
- **Wave 1 is the largest so far** (9,960 lines, five lanes). If it slips, R2 moves to wave 2 first: the loops reach `mon_explodes`, and R1 reaches `explode`, through their stubs (the plan's X1).
- **The Amulet and the Wizard need an endgame** that is M6's. Their tests stage the state; nothing in M5b depends on reaching it in play.

## Left to the builder

- The names of Rust types and modules, within the file sizes the code rules allow.
- How the stubs of `mhitm_adtyping` reach today's code, as long as no golden moves at X1.
- The order of commits inside a batch.
