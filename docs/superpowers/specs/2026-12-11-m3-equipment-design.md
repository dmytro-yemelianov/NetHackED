# M3: equipment, with C's property model

Status: design, 2026-12-11. Plan: [m3 plan](../plans/2026-12-11-m3-equipment.md).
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
  - The only worn property that reaches the hero is fire resistance from red dragon scales.
  - A Wizard's starting cloak of magic resistance grants nothing.
  - Free action, regeneration, searching, warning, teleportitis, teleport control, conflict, aggravate, hunger, slow digestion, protection, invisibility, sustain ability and more have no representation at all.
- **AC and magic cancellation:** worn armor feeds `find_ac`. Missing: rings of protection, the amulet of guarding, intrinsic protection and the MC bonuses.
- **Skills:**
  - There are 7 hand-made skill classes; C has 38.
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
   - `w -`, `x`, `Q` with `Q -`;
   - two-weapon combat;
   - a cockatrice corpse wielded bare-handed.
6. **Weapon skills as `weapon.c`:**
   - C's 38 skills;
   - role maximums from `u_init.c`;
   - practice through `use_skill`;
   - `can_advance` and `#enhance` through the engine's command API;
   - C's hit and damage bonuses;
   - the weapon's skill from `oc_skill`.
7. **Throwing and firing as `dothrow.c`:**
   - `t` and `f`;
   - multishot;
   - launchers and ammunition;
   - range;
   - to-hit (`thitmonst`), damage and breakage;
   - the boomerang;
   - throwing up and down;
   - splitting a stack.
8. **The property effects the engine can hold:**
   - Regeneration;
   - Energy regeneration;
   - the ring and amulet hunger terms (accessory time, Hunger, Slow digestion, Conflict);
   - searching;
   - warning;
   - teleportitis and teleport control;
   - free action against paralysis;
   - sleep resistance;
   - sustain ability;
   - restful sleep;
   - strangulation;
   - levitation's limits (stairs, pickup);
   - see invisible and invisibility;
   - telepathy;
   - stealth and aggravate on what the engine already wakes.
9. **Encumbrance as C:** the stairs refusal and the pickup confirmation, with C's texts.
10. **The see-worn commands:** `*`, `"`, `[`, `=`, `(`, `)`.
11. **Frontends:** the terminal's own `#enhance` modal goes. Both frontends draw the engine's menus and prompts for all of the above and hold no game rules.

**Non-goals** (each names the milestone that owns it):
- Identification of rings and amulets by use, and appearance names. M4.
- Monster use of worn items, monsters wearing armor, stealth and conflict in monster AI. M5. M3 sets the properties; the monster side reads them in M5.
- Levitation over water and traps, magical breathing underwater. M6.
- Artifacts' carried and wielded properties, Mjollnir's return, polymorph forms breaking armor, lycanthropy. M7.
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
- **2. Two engine lanes.** `sim` takes properties and worn things; `weapons` takes skills, wielding and throwing. Both depend on one first slice that does all of M3's C extraction and adds every new `ActionAst` variant. They then work in disjoint files.
- **3. One lane per C file.** This has more parallelism but too many cross-lane edges (throwing needs skills and wielding; wielding needs worn slots).

**Pick 2.** It halves the engine's critical path.
- The only shared file is the golden test. A merge conflict there is mechanical: rerun and take the printed values. The plan gives that its own step.
- Strings from the `weapons` lane go in a new i18n file.

**Throwing:**
- **Reuse the existing fire code.** It has a fixed range and damage, and no to-hit roll.
- **Port `throwit` and its callees.** Port them through the logic map.

**Pick the port.** The existing code becomes the port's first caller.

## Design

### Part 1. Extraction and actions (first slice, `sim` lane)

- **Properties.** Generate C's property list from `include/prop.h`, with `propertynames[]` from `timeout.c`, into `nethacked-data`. Generate `oc_oprop` for every object as a property id on `ItemDef`, replacing the one-variant `WornProperty`.
- **Masks.** Generate the `W_*` masks from `prop.h`.
- **Skills.** Generate C's skill list from `include/skills.h` and every role's `Skill_*` table from `u_init.c`. Each object's skill is already generated (`item_skill`).
- **Actions.** Add, as additive `ActionAst` variants, everything M3's commands need:
  - put on (with a ring hand);
  - take off;
  - take off all (a list);
  - wield bare hands;
  - empty the quiver;
  - swap weapons;
  - two-weapon;
  - throw (item, count, direction);
  - enhance (skill).
- **Dispatch.** The sim dispatch gets an arm for each, which refuses with C's text until its slice lands. MCP, JSON-RPC, GraphQL and the wasm `step` take the new names.

### Part 2. The property model (`sim`)

- **Storage.** A `HeroProps` table with C's three words per property, on the hero, saved with `#[serde(default)]`.
- **Old saves.** A save from v0.5.x maps each `Intrinsics` boolean to `FROMOUTSIDE`. Race intrinsics map to `FROMRACE` and level gains to `FROMEXPER`, from `progress.level_intrinsics`.
- **Predicates.** The `youprop.h` predicates become functions on `SimulationWorld` with C's names in comments: `Reflecting`, `Antimagic`, `Free_action`, `Fire_resistance` and the rest. Every hero-side reader of `Intrinsics` or of the effective view moves to them, and the effective view goes.
- **Timeouts.** These run in the turn loop as C's `nh_timeout` does for the properties M3 touches: levitation, fast, see invisible, sleepy, strangled.
- **Monsters.** They keep `Intrinsics`.

### Part 3. Worn state (`sim`)

- **Slots.** One `Worn` struct with C's slots. `setworn` and `setnotworn` set the slot, the item's worn mask and the extrinsic bits of its `oc_oprop`, as `worn.c` does.
- **Old saves.** `EquipmentState`, `wielded_item` and `quivered_item` migrate into it.
- **AC and MC.** `find_ac` and `magic_negation` follow C.
- **Effects.** The `Lifesaved` and half-physical-damage readers move to the model.

### Part 4. Wear and take off (`sim`)

Port `dowear`, `doputon`, `dotakeoff`, `doremring`, `doddoremarm`,
`select_off`, `canwearobj`, `accessory_or_armor_on`, `armor_or_accessory_off`,
the delay path (`afternmv`, `stop_donning`) and every effect function:
- `Armor_on`/`_off`, `Boots_on`/`_off`, `Cloak_on`/`_off`, `Helmet_on`/`_off`, `Gloves_on`/`_off`, `Shield_on`/`_off`, `Shirt_on`/`_off`;
- `Ring_on`, `Ring_off_or_gone`, `Amulet_on`, `Amulet_off`;
- `Blindf_on`, `Blindf_off`;
- `float_up`, `float_down` (the levitation part; traps and water move on, M6);
- `adj_abon`.

Strangulation follows C: the hero dies on the sixth turn, with C's killer text. The amulet of change follows C too: the hero changes sex and the amulet is used up. A worn item that a later system would affect is noted on the slice's gaps line with its milestone.

### Part 5. Wielding (`weapons`)

- **Wielding.** Port `dowield`, `ready_weapon`, `welded`, `weldmsg`, `doswapweapon`, `dowieldquiver` (`doquiver_core`), `dotwoweapon`, `can_twoweapon`, `untwoweapon`, `set_twoweap` and `uwepgone`.
- **The cockatrice corpse.** Wielding it bare-handed goes through `touch_petrifies` and stones the hero as C does.
- **Bare hands.** `w -` and `Q -` work.

### Part 6. Weapon skills (`weapons`)

- **Skills and their limits.** The generated skill list replaces `SkillClass`. Each role's maximums and starting skills come from its generated table.
- **Practice.** Port `use_skill`, `can_advance`, `peaked_skill`, `skill_advance`, `enhance_weapon_skill` (the engine's menu, through the command API), `weapon_type`, `weapon_hit_bonus`, `weapon_dam_bonus` and `skill_init`.
- **Melee.** It reads the skill from `oc_skill`, not from the name. Melee and throwing practise skills where C calls `use_skill`.

### Part 7. Throwing and firing (`weapons`)

- **Port.** Port `dothrow`, `dofire`, `throw_obj` (multishot), `throwit`, `thitmonst`, the missile parts of `hmon`, `breaktest`, `breakmsg`, `breakobj` (the parts the engine has objects for), `tmiss`, `boomhit`, the up and down cases, `splitobj` for a thrown count, and `throw_gold`.
- **Missile path.** It uses the engine's existing `bhit`, or a port of it where the engine has none.
- **Old fire code.** `handle_fire`'s fixed values go.

### Part 8. Property effects and encumbrance (`sim`, after Parts 2–4)

**Effects.** They are wired at C's call sites:
- `regen_hp` and `u_regen_pw` read Regeneration and Energy_regeneration;
- `gethungry`'s accessory terms;
- `moveloop` searching (`dosearch0`) and teleportitis (`tele` with teleport control's question; level teleport moves on, M6);
- warning (the `0`–`5` display through the screen the engine already draws);
- free action against paralysis and slowing;
- sleep resistance;
- sustain ability in `adjattrib`;
- restful sleep (`sleep_dialogue`);
- see invisible and invisibility in what the engine draws;
- telepathy while blind.

**Encumbrance.** The stairs refusal (`near_capacity() > SLT_ENCUMBER`) and the pickup confirmation (`lift_object`), with C's texts.

### Part 9. Commands and frontends (`agent`, `terminal`, `browser`)

**Agent.**
- **Command parts.** Each command gets C's `getobj` callback (`wear_ok`, `puton_ok`, `takeoff_ok`, `remove_ok`, `wield_ok`, `throw_ok`), C's prompts and the menus:
  - take off all;
  - `#enhance`;
  - the see-worn pages (`*`, `"`, `[`, `=`, `(`, `)`).
- **Keymap.** `A`, `x`, `X`, `t`, `#enhance` and `M-e` are mapped.
- **Dumplog.** It gains C's skills section.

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
| 0 | X0 extraction and actions → S1 property model | | A0 commands and keymap (after X0) | O2 traces |
| 1 | S2 worn state, AC/MC → S3 wear and take off → S4 rings, amulets, eyewear | K1 skills (after X0) → K2 wielding (after S2) | A1 getobj callbacks, ring hand, take off all, see-worn (after S4) | T1, W1 (after A1) |
| 2 | S5 property effects → S6 encumbrance | K3 throwing and firing | A2 `#enhance`, throw and fire prompts, dumplog skills (after K3) | T2, W2 (after A2) |
| Review | find-then-refute Workflow, repairs, PR, v0.6.0 | | | |

## Exit

M3 is done when each row below is ✅ with its test. A part that needs a system
from a later milestone may stay out only if it is named in a "Moved on" note on
the row, together with its milestone **(call: the M2 closeout rule, applied from the start)**.

**hero.md:**
- Wielding: all four rows.
- Armor and accessories: all rows except "Polymorph breaking armor" (M7).
- Weapon skills: skill to-hit/damage, skill practice, skill slots and `#enhance`, skill set breadth and role maximum, two-weapon combat. Skill drain stays with M7, and "Weapon hitval/dmgval extras" stays 🟡 for the artifact and monster-side parts.
- "Carry capacity from St+Con" and "Encumbrance effects": the polymorph and steed parts move to M7.
- The parts M2 moved here:
  - "HP regeneration" (Regeneration, the sleep bonus);
  - "Energy regeneration" (Energy_regeneration);
  - "Hunger rate" (ring and amulet terms);
  - "Sleep / fall_asleep" (restful sleep, `sleep_dialogue`).
  Each loses its M3 note.

**flow-ui.md:** `W`/`T`/`A`, `P`/`R`, `w`, `x`, `Q`, `f`, `t`, the see-worn commands, `#enhance`.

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
- **The two engine lanes may collide outside the golden file.** Example: both add a field to `SimulationWorld`. The gate stops and reports, as the protocol says. If it happens twice, the plan falls back to one lane.
- **`bhit` and the missile path may not exist in a form throwing can use.** K3 then ports `bhit` too and the wave may run long. Two-weapon combat is the cut line: if M3 runs long, it moves to its own slice after the review.
- **Some trace may not be stageable in wizard mode.** For example, the touch of death needs a specific monster. The slice tests that part against the `--sheet` and says so.

## Left to the builder

- **The `HeroProps` layout.** An array indexed by property id or a map. It saves the same either way.
- **Names of new functions,** as long as each cites its C function.
- **Splitting files** that the 500-line cap forces.
