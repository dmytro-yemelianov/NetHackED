# M7: the rest of the hero

Status: draft of the design, 2026-12-24, from v0.13.0 (`9fa47842`). Its plan is not written yet.
Roadmap: [M7 — Content breadth](../../roadmap.md#m7--content-breadth--xl), releases v0.14.0, v0.15.0 and v0.16.0.

## Intent

The dungeon is C's from the first level to the Astral Plane. The hero in it is
not yet: her prayer looks at one counter, her spells never fail, nine of the
thirteen roles exist, and she cannot take another form as C has it.

## What was measured (2026-12-24)

From the [call clusters](../../parity/call-clusters.md): 185 functions with
14,606 lines, 5.4 times M6c's 2,690.

| Part | Release | Functions | Lines |
|---|---|---:|---:|
| A: spells, prayer, wands, potions, engraving | v0.14.0 | 58 | 5,580 |
| B: roles, food, artifacts, the kick | v0.15.0 | 79 | 5,005 |
| C: polymorph, lycanthropy, `#monster`, riding | v0.16.0 | 48 | 4,021 |

- **13 calls cross between the parts**: A to B 1, A to C 4, B to A 2, B to C 3,
  C to A 1, C to B 2. Behind stubs the parts are independent.
- 10 clusters that no milestone holds are first called from M7: 75 functions,
  3,809 lines. The plan gives each to a card. The hero's kick landed on `main`
  apart from M7 (PR #71), so part B keeps only what it left.
- The markers in `crates/` that name M7 number about 800.
- Of the hero's fields in C, the ported functions read most: `u.uswallow` (23),
  `u.ualign.type` (19), `u.ulevel` (16), `u.umonnum` (15), `u.usteed` (14), `u.mh` (13).

## Decisions already made (by the owner, 2026-12-24)

- Three releases, in the order above. Each is the owner's word.
- The parts run in parallel where they can.
- Port C, function by function, checked by traces. No backward compatibility.

## Calls made in this design

The owner may change any of them.

1. **One milestone branch, `feat/m7`.** The parts are not three branches: the
   replay goldens move with nearly every card, and three branches would each
   have to prove the same moves again.
2. **Wave 0 is common to all three parts**, in several cards, the form first
   (53 engine files rest on its stand-in): the fields of state, the timers, the
   hero's form, and the stubs of the 13 calls. After it no card adds a field.
3. **Up to five porters at once, part A first.** Free lanes take cards of B and C.
   A release carries what is merged and checked by then, of any part.
4. **The hero's form is C's** (`u.umonnum`, `u.mh`, `u.mtimedone`), in place of
   `PolymorphForm` and the code of `nethacked-core` that reads it.
5. **What stands in for C goes with the card that replaces it**: the prayer of
   `actions/religion.rs`, the spells that always succeed.

## Cards, first cut

By functions, before the kick landed; a plan names the functions of its cards.

| Part | Card | Lines |
|---|---|---:|
| A | spells: the study, the failure, the effects | 1,163 |
| A | prayer: troubles, crowning, water | 841 |
| A | sacrifice, the gods' anger, turning undead | 859 |
| A | wands broken, mirrors, polypiling, secret doors | 574 |
| A | potions thrown, breathed and dipped | 1,284 |
| A | engraving with items, the magic marker | 859 |
| B | roles, race, gender and alignment | 757 |
| B | corpses, choking, rot | 780 |
| B | tins, eggs, vomiting, lamps | 1,262 |
| B | artifacts in a fight | 907 |
| B | `#invoke` | 603 |
| B | the kick, the nemesis's talk | 696 |
| C | polymorph and lycanthropy | 1,151 |
| C | the fight in another form | 824 |
| C | `#monster` | 749 |
| C | riding, the leash, the stethoscope | 1,297 |

## Risks

- **Goldens.** Each moved one needs its one cause proven. Merges are therefore one at a time, however many porters run.
- **Shared C files.** `zap.c`, `detect.c`, `engrave.c`, `apply.c`, `weapon.c`, `attrib.c` and `steed.c` are cut between parts. The plan names the owner of each Rust file.
- **Disk.** A lane's build folder is freed right after its merge.

## Exit rows

- **v0.14.0** ([plan](../plans/2026-12-24-m7a-magic.md)), in [hero.md](../../parity/hero.md): all of "Prayer and sacrifice" and "Spells", "Polymorph and lycanthropy" but the abilities of a form and its attacks, "Polymorph breaking armor". In [objects-dungeon.md](../../parity/objects-dungeon.md): potion vapors, dipping, the wand of secret door detection, breaking wands, the mirror, the marker, engraving, engrave-testing, polypiling.
- **v0.15.0 and v0.16.0**: named in their plans, which are written while wave 1 of v0.14.0 runs.

Each row is ✅, or 🟡 with the one thing it waits for and that thing's owner.
