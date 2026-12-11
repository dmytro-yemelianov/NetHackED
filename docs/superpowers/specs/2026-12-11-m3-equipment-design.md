# M3: equipment, with C's property model

Status: design, 2026-12-11, corrected after the find-then-refute review. Plan: [m3 plan](../plans/2026-12-11-m3-equipment.md).
Roadmap: [M3 — Equipment](../../roadmap.md#m3--equipment--l).

## Intent

M2 made the hero grow and made the game end as NetHack's does. In M3, the hero
can wear what they carry, and what they wear changes them. They can put on a
ring and float. A cloak of magic resistance turns a touch of death. A cursed
two-handed sword welds to their hands. Daggers thrown in threes from a stack
hit by C's rules.

The owner's standing goal is a game indistinguishable from NetHack 5.0, with each
mechanic checked against C. M3 keeps M2's way of working:
- read C through the logic map;
- take texts from `logic-messages.tsv`;
- check against C oracle traces;
- review with a find-then-refute Workflow.

## What was measured (2026-12-11, `main` at `c95fea1`)

**Engine** (survey of `crates/nethacked-{sim,core,types,data,agent}`, excluding the
disabled `owner_persistence` runtime):
- **Worn state:**
  - `EquipmentState` holds seven armor slots, a dressing delay and an amulet.
  - The wielded weapon and the quiver live in two other places.
  - There are no ring slots, no blindfold slot, no secondary weapon and no two-weapon state.
- **Commands:**
  - Only the suit can be worn or taken off.
  - Only the amulet of life saving can be put on.
  - `Wield` takes any carried item.
  - There is no action for `A`, `x`, `X` or `t`.
  - `#enhance` exists only as a terminal modal that changes the world directly.
  - `ActionAst` has `Wield`, `Wear`, `Remove`, `Quiver` and `Fire` only.
- **Properties:**
  - The hero has one flat `Intrinsics` struct of 16 booleans. It is shared with monsters and has no intrinsic/extrinsic split and no timeouts.
  - Two worn properties reach the hero: fire resistance from a worn red dragon suit (scales or scale mail) and life saving from the amulet of life saving.
  - A Wizard's starting cloak of magic resistance grants nothing.
  - Free action, regeneration, searching, warning, teleportitis, teleport control, conflict, aggravate, hunger, slow digestion, protection, invisibility, sustain ability, fumbling and more have no representation at all.
- **AC and magic cancellation:** worn armor feeds `find_ac`. Intrinsic protection (`u.ublessed`) already lowers AC. Missing: rings of protection, the amulet of guarding, spell protection and the MC bonuses (extrinsic Protection, and the minimum of 1 from intrinsic protection).
- **Skills:**
  - There are 7 hand-made skill classes; C has 37 (ids 1–37, plus `P_NONE` = 0; `P_NUM_SKILLS` is 38).
  - There is no practice, no role maximum and no `use_skill`.
  - Melee picks a weapon's skill by matching its name.
- **Firing and throwing:**
  - Firing uses the quiver only, with a fixed range of 10, no to-hit roll, damage 2, 25% breakage and no multishot.
  - Throwing does not exist.
- **Encumbrance:** capacity and the speed, regeneration and overexertion effects exist. Missing: the stairs refusal and the pickup confirmation.

**Data:** `data/nethack-5.0/objects.toml` already holds C's `oc_oprop` as
`property` (80 objects, 46 values), all 28 rings and 13 amulets, `oc_delay` and
`skill`. `ItemRecord` has `quantity` and one `enchantment` byte (spe).

**Parity and coverage** (generated):

| Measure | Now |
|---|---|
| hero.md Wielding | 0 ✅ / 2 🟡 / 2 ❌ of 4 |
| hero.md Armor and accessories | 1 ✅ / 4 🟡 / 3 ❌ of 8 |
| hero.md Weapon skills | 0 ✅ / 4 🟡 / 3 ❌ of 7 |
| Rings / amulets referenced | 1 of 28 / 6 of 13 |
| Mechanics functions referenced / tested | `do_wear.c` 9/4 of 42, `wield.c` 4/1 of 14, `dothrow.c` 2/0 of 21, `weapon.c` 2/1 of 13, `worn.c` 0/0 of 3 |

The rings and amulets row is from `behaviour-coverage.md`. The mechanics row is from `logic-coverage.md`.

**Logic-map cards** (`c_logic.py --card`):
- `dowear` reaches 10 mechanics functions;
- `dofire` reaches 30;
- `throwit` reaches 63, with 9 draws.
`Ring_on` and `Ring_off_or_gone` reach `float_up` and `float_down`.

## Decisions already made (by the owner)

- Each milestone ships as a minor release. M3 is v0.6.0.
- Reviews run on Fable, as a find-then-refute Workflow.
- Every plan, card and agent prompt uses the logic map (`--card`, `--sheet`),
  the message table, oracle traces and the dice oracle by default.
- Goldens may change in mechanics slices. Each change names its old and new
  value and its checked cause.
- The orchestrator merges its own PRs once CI is green.

## Open questions for the owner

The review raised these. The plan applies the option marked *now*; the owner
may change it before the slice named runs.

1. **Starting kits.** C's `skill_init` gives Basic in the weapons of the
   starting kit (`u_init.c`). The engine's kits differ (its Valkyrie carries a
   long sword and a potion; C's has a spear and a dagger).
   *Now:* kits stay with their parity row; K1's test stages C's kit, and the
   engine Valkyrie's Basic skill is long sword until the kits change.
   *Other option:* M3 makes every kit match `u_init.c` (K1, goldens move).
2. **Old saves across the version bump.** A save stores the crate version in
   `ruleset_ref`, and load wants it equal, so a v0.5.1 save would not load in
   v0.6.0.
   *Now:* S1 lets a vanilla save of any version load and migrates it.
   *Other option:* v0.6.0 refuses older saves; S1 drops its migration tests.
3. **Teleport control's question.** Teleportitis fires inside the turn loop,
   where the engine cannot ask anything.
   *Now:* a hero with teleport control sees C's question line and stays put,
   as when C's position question is escaped; the question moves on to M6, with
   the teleport traps that ask it too.
   *Other option:* M3 builds a pending-question step (a new `ActionAst` in X0
   and a `Position` prompt in A2).

## Goals, non-goals, anti-goals

**Goals:**
1. **One property model, C's.** The hero's properties are C's `u.uprops`: per property an intrinsic word (timeout plus the `FROMOUTSIDE`, `FROMEXPER`, `FROMRACE` and `FROMFORM` bits), an extrinsic word (the `W_*` bits of what grants it) and a blocked word. The `youprop.h` predicates are ported one by one. Every engine reader asks the model.
2. **Worn state as C keeps it.** Every `W_*` slot exists: armor ×7, amulet, two rings, eyewear, wielded, secondary and quiver. `setworn` and `setnotworn` keep the extrinsics in step from `oc_oprop`.
3. **Wear, take off, put on, remove, take off all**, as `do_wear.c` does them:
   - slot rules (`canwearobj`);
   - delays;
   - the `*_on` and `*_off` effects of every armor type, ring, amulet and eyewear;
   - cursed refusals;
   - the ring-hand question;
   - C's texts.
4. **AC and MC as C:** `find_ac` with rings of protection, the amulet of guarding, intrinsic protection and spell protection; `magic_negation`.
5. **Wielding as `wield.c`:**
   - `ready_weapon` checks;
   - welding;
   - `w -`, `x`, `Q` with `Q -`, and the stack questions of `w` and `Q`;
   - two-weapon combat, and the two-handed and two-weapon Str scaling;
   - a cockatrice corpse wielded bare-handed.
6. **Weapon skills as `weapon.c`:**
   - C's 37 skills;
   - role maximums from `u_init.c`;
   - practice through `use_skill`;
   - `can_advance` and `#enhance` through the engine's command API;
   - C's hit and damage bonuses;
   - the weapon's skill from `oc_skill`;
   - the object terms of `hitval` and `dmgval`.
7. **Throwing and firing as `dothrow.c`:**
   - `t` and `f`;
   - multishot, capped by the count prefix (C's `shotlimit`);
   - launchers and ammunition, and ammunition thrown by hand;
   - range;
   - to-hit (`thitmonst`), damage and breakage;
   - the boomerang;
   - throwing up and down;
   - one missile split off the stack at a time.
8. **The property effects the engine can hold:**
   - Regeneration;
   - Energy regeneration;
   - the ring and amulet hunger terms (accessory time, Hunger, Slow digestion, Conflict);
   - searching;
   - warning;
   - teleportitis (teleport control's question: see *Open questions*);
   - fumbling;
   - free action against paralysis;
   - sleep resistance;
   - sustain ability;
   - restful sleep;
   - strangulation;
   - levitation's limits (stairs, pickup);
   - see invisible and invisibility;
   - telepathy.
9. **Encumbrance as C:** the stairs refusal and the pickup confirmation, with C's texts.
10. **The see-worn commands:** `*`, `"`, `[`, `=`, `(`, `)`.
11. **Frontends:** the terminal's own `#enhance` modal goes. Both frontends draw the engine's menus and prompts for all of the above and hold no game rules.

**Non-goals** (each names the milestone that owns it):
- Identification of rings and amulets by use, and appearance names. M4.
- Monster use of worn items, monsters wearing armor, stealth and conflict in monster AI. M5. M3 sets the properties; the monster side reads them in M5. Stealth and Aggravate_monster are set in M3 and read in M5.
- Wounded legs. M5.
- Levitation over water and traps, magical breathing underwater, teleport control's position question. M6.
- Artifacts' carried and wielded properties (among them half physical damage and energy regeneration), Mjollnir's return, polymorph forms breaking armor, lycanthropy. M7.
- Skill drain. M7. Two-weapon artifacts. M7.

**Anti-goals:**
- A property the engine reads from anything other than the model.
- An item effect written from memory, not from the `--sheet` of its C function.
- A frontend that decides what can be worn.

## Approaches considered

**Properties:**
- **A. Port `u.uprops`.** Port C's model as it is: one table per property, with the intrinsic, extrinsic and blocked words, and the predicates from `youprop.h`. Timeouts (levitation, fast, see invisible from potions) have the place C gives them. Readers move one by one.
- **B. Grow the boolean struct.** Add fields to `Intrinsics` and recompute an "effective" view from worn items on each read. It is cheaper today, but it cannot tell an intrinsic from an extrinsic (C's `HProtection & INTRINSIC`, "You feel ..." lines that depend on what was there), has no timeouts, and every later milestone pays for it again.
- **C. Derive on demand.** Derive properties from worn items at each read and keep only intrinsics stored. This is B with a different cache. Same gaps.

**Pick A.** M4 (potions), M5 (monster reads), M6 (traps) and M7 (polymorph, artifacts) all need C's model; A builds it once. Monsters keep their own flags (C keeps `mintrinsics` apart too).

**Lanes:**
- **1. One sim lane, as M2.** Ten engine slices would run one after another.
- **2. Two engine lanes.** `sim` takes properties and worn things; `weapons` takes skills, wielding and throwing. Both depend on one first slice that does all of M3's C extraction, adds every new `ActionAst` variant and moves the shared code apart. They then work in disjoint files.
- **3. One lane per C file.** This has more parallelism but too many cross-lane edges (throwing needs skills and wielding; wielding needs worn slots).

**Pick 2.** It halves the engine's critical path.
- After X0 the only shared file is the golden test. Before X0, `combat.rs`, `actions/mod.rs`, `actions/inventory.rs`, `actions/ranged.rs`, `world.rs`, `experience.rs` and `nethacked-types/src/lib.rs` are touched by both lanes; X0 moves those parts behind accessors and per-module functions.
- A merge conflict in the golden test is mechanical: rerun and take the printed values. The plan gives that its own step.
- Strings from the `weapons` lane go in a new i18n file.

**Throwing:**
- **Reuse the existing fire code.** It has a fixed range and damage, and no to-hit roll.
- **Port `throwit` and its callees.** Port them through the logic map.

**Pick the port.** The existing code becomes the port's first caller.

## Design

### Part 1. Extraction, actions and seams (first slice, `sim` lane)

- **Properties.** Generate C's property list from `include/prop.h`, with `propertynames[]` from `timeout.c`, into `nethacked-data`. Generate `oc_oprop` for every object as a property id on `ItemDef`, replacing the one-variant `WornProperty`. The pack key `worn_property` is still read.
- **Masks.** Generate the `W_*` masks from `prop.h`.
- **Skills.** Generate C's skill list and skill levels from `include/skills.h` into `nethacked-types`, because `ActionAst` (in `nethacked-core`) names them and `nethacked-types` is the only crate the core depends on. Generate every role's `Skill_*` table from `u_init.c` into `nethacked-data`, and each object's skill as a typed `Skill` (`item_skill_id`). The old `SkillClass` becomes an alias of `Skill`, whose names keep its seven spellings, so old saves and its readers keep working until the terminal's modal goes.
- **Actions.** Add, as additive `ActionAst` variants, everything M3's commands need:
  - put on (with a ring hand);
  - take off;
  - take off all (a list);
  - wield bare hands;
  - wield or ready part of a stack (a count);
  - empty the quiver;
  - swap weapons;
  - two-weapon;
  - throw (item, shot limit, direction), where the shot limit is C's count prefix;
  - enhance (skill).
- **Dispatch.** The sim dispatch gets an arm for each, which answers with an engine "not yet" line and takes no time until its slice lands. The existing `Wield`, `Quiver`, `Fire`, `Wear` and `Remove` arms are routed to the new modules, with their bodies moved there unchanged. MCP, JSON-RPC, GraphQL and the wasm `step` take the new names.
- **Seams.** Every part of a `sim` file that the `weapons` lane must change moves, unchanged, into a `weapons` file: the hero's melee (`resolve_combat`, C `uhitm.c`), the starting skills and the level-up skill slots. The wielded item and the quiver are read and set through `uwep()` and `uquiver()`. After this the lanes share only the golden test.

### Part 2. The property model (`sim`)

- **Storage.** A `HeroProps` table with C's three words per property, kept in `SimulationWorld` with the hero's other state (the types crate cannot name a property id), saved with `#[serde(default)]`.
- **Old saves.** A save from v0.5.x loads (see *Open questions*). An entry of `progress.level_intrinsics` that the race's `*_abil` table grants maps to `FROMRACE`, and one the role's table grants to `FROMEXPER` (C `adjabil`'s masks). A level-1 ability of either table also gets `FROMOUTSIDE` (attrib.c `adjabil`). Every other true `Intrinsics` boolean maps to `FROMOUTSIDE`.
- **Predicates.** The `youprop.h` predicates become functions on `SimulationWorld` with C's names in comments: `Reflecting`, `Antimagic`, `Free_action`, `Fire_resistance` and the rest. Every hero-side reader of `Intrinsics` or of the effective view moves to them, in the engine and in the agent, and the effective view goes.
- **Timeouts.** These run in the turn loop as C's `nh_timeout` does for the properties M3 touches: levitation, fast, see invisible, sleepy, strangled and fumbling.
- **Monsters.** They keep `Intrinsics`.

### Part 3. Worn state (`sim`)

- **Slots.** One `Worn` struct with C's slots. `setworn` and `setnotworn` set the slot, the item's worn mask and the extrinsic bits of its `oc_oprop`, as `worn.c` does.
- **Welding.** `welded` (with the `will_weld` macro) and `set_twoweap` live here, because wear, take off and `setworn` need them before wielding is ported.
- **Old saves.** `EquipmentState`, `wielded_item` and `quivered_item` migrate into it. Every reader moves to accessors.
- **AC and MC.** `find_ac` and `magic_negation` follow C.
- **Effects.** The `Lifesaved` reader moves to the model. Half physical damage stays derived from carried artifacts until M7.

### Part 4. Wear and take off (`sim`)

Port `dowear`, `doputon`, `dotakeoff`, `doremring`, `doddoremarm`,
`select_off`, `canwearobj`, `accessory_or_armor_on`, `armor_or_accessory_off`,
the delay path (`afternmv`, `stop_donning`) and every effect function:
- `Armor_on`/`_off`, `Boots_on`/`_off`, `Cloak_on`/`_off`, `Helmet_on`/`_off`, `Gloves_on`/`_off`, `Shield_on`/`_off`, `Shirt_on`/`_off`;
- `Ring_on`, `Ring_off_or_gone`, `Amulet_on`, `Amulet_off`;
- `Blindf_on`, `Blindf_off`;
- `float_up`, `float_down` (the levitation part; traps and water move on, M6), and the levitation refusal of `dodown`;
- `adj_abon`.

Fumble boots and gauntlets of fumbling arm the Fumbling timeout; its effect runs in `nh_timeout` (Part 2).
Strangulation follows C: the hero dies on the sixth turn, with C's killer text. The amulet of change follows C too: the hero changes sex and the amulet is used up. A worn item that a later system would affect is noted on the slice's gaps line with its milestone.

### Part 5. Wielding (`weapons`)

- **Wielding.** Port `dowield`, `ready_weapon`, `weldmsg`, `doswapweapon`, `dowieldquiver` (`doquiver_core`), `dotwoweapon`, `can_twoweapon`, `untwoweapon` and `uwepgone`, with the stack questions of `dowield` and `doquiver_core`. `welded` and `set_twoweap` come from Part 3.
- **The cockatrice corpse.** Wielding it bare-handed goes through `cant_wield_corpse` (wield.c:138, called from `ready_weapon`) and `instapetrify`, and stones the hero as C does.
- **Bare hands.** `w -` and `Q -` work.
- **Two weapons.** The second attack (`hitum`) and the Str scaling of `hmon_hitmon_dmg_recalc`: 3/4 of the Str bonus for each two-weapon hit, 3/2 for a two-handed melee hit.

### Part 6. Weapon skills (`weapons`)

- **Skills and their limits.** The generated skill list replaces `SkillClass`. Each role's maximums come from its generated table, and the starting skills from `skill_init` over the starting kit (see *Open questions*).
- **Practice.** Port `use_skill`, `can_advance`, `peaked_skill`, `skill_advance`, `enhance_weapon_skill` (the engine's menu, through the command API), `weapon_type`, `weapon_hit_bonus`, `weapon_dam_bonus` and `skill_init`.
- **Melee.** It reads the skill from `oc_skill` (`item_skill_id`), not from the name. Melee and missile hits practise skills at C's one call site, `hmon_hitmon_dmg_recalc`, and only on a hit whose damage roll is above 1. The kick's call (`dokick.c`) is added by the `sim` lane, which owns the kick code.
- **Object terms.** Port the object terms of `hitval` and `dmgval`: `oc_hitbon`, blessed against undead and demons, silver, the large-monster and bonus dice.
- **Old types.** `SkillClass`, the old `SkillTree` API and `enhance_skill` keep compiling until the terminal's modal goes; the review's repair pass deletes them.

### Part 7. Throwing and firing (`weapons`)

- **Port.** Port `dothrow`, `dofire`, `throw_obj` (multishot), `throwit`, `thitmonst`, the missile parts of `hmon_hitmon` and its helpers (`hmon_hitmon_weapon`, `hmon_hitmon_weapon_ranged`, `hmon_hitmon_misc_obj`, `hmon_hitmon_dmg_recalc`; `hmon` itself is only a wrapper in 5.0), `breaktest`, `breakmsg`, `breakobj` (the parts the engine has objects for), `tmiss`, `boomhit`, the up and down cases, the count prefix as `shotlimit` (a cap on the volley; `splitobj(obj, 1)` for each missile), getobj's refusal of an item count above 1 for anything but gold ("You can only throw one at a time."), and `throw_gold`.
- **Without the launcher.** Ammunition is thrown by hand at half range, one at a time and at -4 to hit, with C's line. `f` wields a carried launcher first, as C's `fireassist` (on by default) does.
- **Missile path.** It uses the engine's existing `bhit`, or a port of it where the engine has none.
- **Old fire code.** `handle_fire`'s fixed values go.

### Part 8. Property effects and encumbrance (`sim`, after Parts 2–4)

**Effects.** They are wired at C's call sites:
- `regen_hp` and `regen_pw` read Regeneration and Energy_regeneration;
- `gethungry`'s accessory terms;
- `moveloop_core` searching (`dosearch0`) and teleportitis (`tele`, which calls `scrolltele`; that asks teleport control's question, which moves on with level teleport to M6);
- warning (the `0`–`5` display through the screen the engine already draws);
- free action against paralysis and slowing;
- sleep resistance;
- sustain ability in `adjattrib`;
- restful sleep (`sleep_dialogue`);
- see invisible and invisibility in what the engine draws;
- telepathy while blind;
- the kick's practice call (`use_skill`, dokick.c), in the kick code.

**Encumbrance.**
- The stairs refusal is in `doup` only: `near_capacity() > SLT_ENCUMBER` gives "Your load is too heavy to climb the stairs." and the turn passes. `dodown` has no load check.
- The pickup question comes from `lift_object`. C asks only when the lift goes past the larger of the current level and the `pickup_burden` option, whose default is Stressed. The sim answers the question as a query; the agent asks it before `,`.

### Part 9. Commands and frontends (`agent`, `terminal`, `browser`)

**Agent.**
- **Command parts.** Each command gets C's `getobj` callback (`wear_ok`, `puton_ok`, `takeoff_ok`, `remove_ok`, `wield_ok`, `ready_ok`, `throw_ok`), C's prompts and the menus:
  - take off all;
  - `#enhance`;
  - the see-worn pages (`*`, `"`, `[`, `=`, `(`, `)`).
- **Questions asked before the action.** The ring hand, the stack questions of `w` and `Q`, and the pickup question.
- **Keymap.** `A`, `x`, `X`, `t`, `#enhance` and `M-e` are mapped.
- **Status line.** It reads the model and shows `Strngl` while strangled.
- **Dumplog.** It gains C's skills section (`show_skills`).

**Terminal and browser.** They draw these through what M1 and M2 built. The terminal's `show_enhance_modal` is removed.

### Part 10. Oracle traces (`oracle`)

The kit records new scenarios from C with wizard-mode Lua items:

| Scenario | What it records |
|---|---|
| `wear-plate` | wear and take off plate mail, with the delay |
| `wear-cursed` | a cursed helmet that will not come off |
| `ring-regeneration-rest` | put on a ring of regeneration, rest 60 turns: HP and hunger draws |
| `ring-levitation` | float up, try the stairs, remove, float down |
| `amulet-strangulation` | the countdown and the death |
| `ring-protection-ac` | AC with +2 protection |
| `wield-cursed` | welding |
| `swap-and-twoweapon` | `x`, then `X` and one two-weapon attack |
| `throw-daggers` | multishot daggers at a monster |
| `fire-arrows` | a bow with arrows |
| `throw-up` | throwing upward |
| `enhance` | practice to advance, then `#enhance` |
| `cloak-mr-touch` | magic resistance against a touch of death, if C can stage it in wizard mode |

Each trace is replayed by the slice that ports its code.

### Part 11. Order of work

| Wave | `sim` | `weapons` | `agent` | `oracle` and frontends |
|---|---|---|---|---|
| 0 | X0 extraction, actions and seams → S1 property model | | A0 commands and keymap (after X0) | O2 traces |
| 1 | S2 worn state, AC/MC → S3 wear and take off → S4 rings, amulets, eyewear | K1 skills (after X0) → K2 wielding (after S2) | A1 getobj callbacks, ring hand, take off all, see-worn (after S4) | T1, W1 (after A1) |
| 2 | S5 property effects → S6 encumbrance | K3 throwing and firing | A2 `#enhance`, throw, fire, stack and pickup questions, dumplog skills (after K3 and S6) | T2, W2 (after A2) |
| Review | find-then-refute Workflow, repairs (the `weapons` repair deletes the old skill types), PR, v0.6.0 | | | |

## Exit

M3 is done when each row below is ✅ with its test. A part that needs a system
from a later milestone may stay out only if it is named in a "Moved on" note on
the row, together with its milestone **(call: the M2 closeout rule, applied from the start)**.

**hero.md:**
- Wielding: all four rows.
- Armor and accessories: all rows except "Polymorph breaking armor" (M7).
- Weapon skills: skill to-hit/damage, skill practice, skill slots and `#enhance`, skill set breadth and role maximum, two-weapon combat. Skill drain stays with M7, and "Weapon hitval/dmgval extras" stays 🟡 for the artifact and monster-side parts.
- "Str/Dex to-hit and damage": the two-handed and two-weapon Str scaling; polymorph forms stay M7.
- "Carry capacity from St+Con" and "Encumbrance effects": the polymorph and steed parts move to M7, and the wounded-legs term to M5.
- The parts M2 moved here:
  - "HP regeneration" (Regeneration, the sleep bonus);
  - "Energy regeneration": the predicate is read; its only source, artifacts, stays M7;
  - "Hunger rate" (ring and amulet terms);
  - "Sleep / fall_asleep" (restful sleep, `sleep_dialogue`).
  Each loses its M3 note.

**flow-ui.md:** `W`/`T`/`A`, `P`/`R`, `w`, `x`, `X`, `Q`, `f`, `t`, the see-worn commands, `#enhance`.

**behaviour-coverage.md:** rings 28 of 28, amulets 13 of 13.

## Done when

- Each exit row is ✅, or 🟡 with only named later-milestone parts missing.
- Every new trace replays.
- The find-then-refute review's confirmed findings are fixed.
- CI is green.
- The PR is merged.
- v0.6.0 is tagged and deployed.

## Risks and what would change the plan

- **Switching every reader to the property model changes behaviour across the engine.** A Wizard now resists a touch of death, for example. Goldens move in X0's successor S1 and in S2. Their reports must count the causes.
- **The two engine lanes may collide outside the golden file**, if a slice edits a file outside its lane. The gate stops and reports, as the protocol says. If it happens twice, the plan falls back to one lane.
- **`bhit` and the missile path may not exist in a form throwing can use.** K3 then ports `bhit` too and the wave may run long. Two-weapon combat is the cut line: if M3 runs long, it moves to its own slice after the review.
- **Some trace may not be stageable in wizard mode.** For example, the touch of death needs a specific monster. The slice tests that part against the `--sheet` and says so.

## Left to the builder

- **The `HeroProps` layout.** An array indexed by property id or a map. It saves the same either way.
- **Names of new functions,** as long as each cites its C function.
- **Splitting files** that the 500-line cap forces.
