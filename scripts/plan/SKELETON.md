# Rust skeletons from port sheets

`scripts/plan/sheet_skeleton.py` turns one C function into a Rust skeleton that
keeps C's structure. This page says how to use it, what it fixes before a port
starts, and what two measurements found: C expressions as engine Rust, and 8 ported functions.

## Use

```sh
python3 scripts/plan/sheet_skeleton.py gainstr            # skeleton (clang + NetHack-5.0.0)
python3 scripts/plan/sheet_skeleton.py attrib.c:exerchk   # file.c:name when a name repeats
python3 scripts/plan/sheet_skeleton.py newuhs --dump-sheet   # the sheet it reads
python3 scripts/plan/sheet_skeleton.py newuhs --count        # if/else/case/loop/draw/msg counts
python3 scripts/plan/sheet_skeleton.py f --sheet-file s.txt  # from a saved sheet, no clang
python3 scripts/plan/sheet_skeleton.py --functions gainstr,exerchk,newuhs   # many skeletons, one file
python3 scripts/plan/sheet_skeleton.py --cluster M3-05       # a cluster of docs/parity/call-clusters.md
python3 scripts/plan/sheet_skeleton.py f --no-map            # every C global stays todo!
python3 scripts/plan/skeleton_stats.py                       # the measurement below (about 90 s)
python3 scripts/plan/skeleton_stats.py --diff exper.c:pluslvl   # each expression the map translates
C_LOGIC_NO_CLANG=1 python3 -m unittest scripts/tests/test_sheet_skeleton.py scripts/tests/test_c_expr.py scripts/tests/test_c_rust_map.py
```

`--functions` and `--cluster` print one `// ---- file.c:name` line, then the skeleton, for each
function. A cluster's functions are read from its row of the clusters page
(`call_clusters.split_cells`), so a stale page needs `call_clusters.py` first.

Each skeleton takes about 0.1 s. The tests are not in CI yet; adding them
would need a line in `.github/workflows/lean_action_ci.yml` next to
`test_c_logic.py`.

## What the skeleton contains

The input is `c_logic.py`'s port sheet. `XSheet` subclasses `c_logic.Sheet`
and reuses its clang run, so nothing is parsed twice. It adds what a skeleton
needs:

- the full C text of each SET, CALL, MSG and ASK;
- the arguments of macro draws (`rn1(200, 800)`, where the sheet printed `rn1`);
- locals (LET), including `static` ones;
- calls of functions without mechanics (DO);
- BREAK, CONTINUE, GOTO and LABEL;
- `debugpline*` folded into one DEBUG comment.

It also fixes two problems in the sheet's text:

- A span that ends on a function-like macro is cut short (`ax = AEXE`, `ABASE(A_STR) < STR18`). The full text is restored: `AEXE(i)`, `STR18(85)`.
- A draw spelled inside a nested macro argument points into a header. `Maybe_Half_Phys(rn1(5, 10))` printed an empty `ROLL` at header line 935. That draw is now taken from the statement that spells it.

Rendering:

| C | Skeleton |
|---|---|
| `if (c) … else if (d) … else …` | `if … { } else if … { } else { }`, with `// C file:line if (c)` |
| `switch` / `case A: case B:` / `default` | `match` with `A \| B =>` and `_ =>`. A missing default gets `_ => {}`. A case that falls through gets a comment. |
| `for (i = 0; i < n; ++i)` | init; `while …`; step at the end and before every `continue` |
| `do … while (c)` | `loop { …; if !(c) { break; } }` |
| forward `goto L` | `'L: { … break 'L; … }`. 57 of the 95 gotos in ported functions become this. Backward gotos stay `todo!("goto L")`. |
| `rn2(x)`, `!rn2(x)`, `rnd`, `rn1`, `d`, `rnl`, `rne`, `rnz` | `self.rn2(x) != 0`, `self.rn2(x) == 0`, … These are the `SimulationWorld` methods in `crates/nethacked-sim/src/rng.rs`. |
| `a && !rn2(3)`, `c ? rn2(4) : rnd(6)` | `todo!("a") && self.rn2(3) == 0`, `if … { … } else { … }`. A conditional draw stays conditional, in C order. |
| other expressions with a draw | `c!(<C with the draws as engine calls>)` |
| expressions without one | `todo!("<C>")`, except locals, literals and arithmetic on them |
| `You("%s.", !incr ? "a" : "b")` | `msg!(You, "%s.", if !incr { "a" } else { "b" }); // C eat.c:3474 logic-messages.tsv` |
| mechanics call / other call | `adjattrib(…)` / `newsym(…)`, with the C name and its arguments |
| macro whose body draws (`AC_VALUE`) | `AC_VALUE!(ac)` |

Example: `gainstr`, where the `rnd(6)` draw happens only when `rn2(4)` returns 0.

```rust
pub(crate) fn gainstr(&mut self, otmp: _ /* struct obj * */, incr: _ /* int */, givemsg: _ /* boolean */) {
    let mut num = incr; // C attrib.c:205 int num
    if !num { // C attrib.c:207 if (!num)
        if todo!("ABASE(A_STR) < 18") { // C attrib.c:208 if (ABASE(A_STR) < 18)
            num = (if self.rn2(4) != 0 { 1 } else { self.rnd(6) }); // C attrib.c:209 num = (rn2(4) ? 1 : rnd(6))
        } else if todo!("ABASE(A_STR) < STR18(85)") { // C attrib.c:210 else if (ABASE(A_STR) < STR18(85))
            num = self.rnd(10); // C attrib.c:211 num = rnd(10)
        } else { // C attrib.c:212 else
            num = 1; // C attrib.c:213 num = 1
        }
    }
    adjattrib(todo!("A_STR"), if (otmp && todo!("otmp->cursed")) { -num } else { num }, if givemsg { -1 } else { 1 }); // C attrib.c:215 mechanics call
}
```

## C expressions as engine Rust

`c_expr.py` translates a C expression through `c_rust_map.toml` (C atom -> engine Rust
template). It translates only when **every** atom is certain:

- a local or parameter (snake_case), a literal, `TRUE`/`FALSE`;
- a map entry: `[global]` (`u.uhp`, `Upolyd`), `[call]` (`ACURR(x)`, `ABASE(x)`, `sgn`),
  `[field."struct monst *"]` (`mtmp->mhp`, typed by the local's C type), `[enum.*]` constants
  (`HUNGRY`, `AD_DRST`, `W_ARM`), or a `[[rule]]` that reads names from the engine's generated
  tables (`PM_*`, object kinds);
- a draw, or a mechanics call kept by its C name;
- a C operator with a Rust equivalent. Types decide the spelling: `!n` of an int is `n == 0`,
  a nullable handle in a condition is `.is_some()`, and an enum the engine orders the other way
  (`HungerState` runs Starved..Satiated, C runs 0..) accepts only `==` and `!=`.

One unmapped atom keeps the whole expression as `todo!("<C>")`; every line keeps its C comment.
An atom without an entry is never guessed. The map has 176 hand-written entries, 184 enum
values and 823 names from the rules (1183 expanded). Each entry's `seen` names the file and
symbol where the engine has it. `scripts/tests/test_c_rust_map.py` runs `git grep -w` on every
identifier of every template and fails on one that is nowhere in `crates/`, and checks each
`seen` against its file.

### Measurement: the 120-function sample

`skeleton_stats.py`: 120 functions of `logic-index.json`, `random.seed(1)`, skeletons with
`--no-map` (before) and with the map (after). `todo!` counts expressions on code lines; the
first measurement also counted the legend's own `todo!("C")` once per skeleton ("legend+").
"Fully Rust" is a code line (no comment, lone `}` or signature) with no `todo!` and no `c!(`.

| | `todo!` | legend+ | `c!(` | code lines | fully Rust lines |
|---|---:|---:|---:|---:|---:|
| before (`--no-map`) | 4121 | 4241 | 110 | 5804 | 2362 (40.7%) |
| after | 3288 | 3408 | 71 | 5804 | 2867 (49.4%) |

That is 833 fewer `todo!` (-19.6%). The 8 hand-ported functions alone: 202 -> 123 `todo!`,
fully Rust lines 92 -> 144 of 252 (36.5% -> 57.1%).

Why not more: of the atoms still in a `todo!` after the map, the most frequent real globals
are ones the engine has no name for (see the list below), not ones the map skips. The rest
are `levl[x][y]`-style data and calls whose C function has no engine counterpart.

Engine names wanted and not found in `crates/` (no map entry; findings):

- terrain: `levl[x][y].typ`, `lev->typ` and the `IRONBARS`, `ROOM`, ... constants (the engine has `Level::get_tile` and `Tile`, not C's `typ`);
- lookups: `m_at`, `t_at`, `sobj_at`, `u_at`, `isok`, `on_level`, `which_armor`, `carried`;
- vision: `cansee`, `canseemon`, `canspotmon`;
- hero state: `u.mh`/`u.mhmax` as their own pair, `u.uswallow`, `u.ustuck`, `u.usteed`, `u.utraptype`, `u.uz`, `u.dx`/`u.dy`, `u.umoved`, `u.usleep`, `u.uenpeak`, `u.ulevelpeak`;
- monster data: `mtmp->data` (a `MonsterDef` from a handle), `gy.youmonst.data`, `mtmp->mtrapped`, `mtmp->nmon`, `mons[PM_X]`, `DEADMONSTER`, `is_*`/`nohands`/`verysmall` predicates;
- text: `Monnam`/`mon_nam`, `body_part`, `hliquid`, `Role_if`, `disp.botl`, `ECMD_*`.

`self.uhp()` (the map's `u.uhp`/`u.uhpmax`) is `fn uhp` without `pub` in `experience.rs`.

### Measurement: the 8 hand ports, expression by expression

For each of the 8 functions of the first measurement, every distinct C expression the
translator turned into Rust (`skeleton_stats.py --diff F`, 78 in all, a place and a value of
the same atom counted apart) was read against the hand port and put in one class:

- **match**: the port has the same expression, or an equivalent one (an inverted early return, `.min`, another storage path);
- **no counterpart**: the port does not model the C line (`not modelled` in its comments), takes the value as a parameter, or calls a different function;
- **mismatch**: the translation and the port disagree.

| Function | translated | match | no counterpart | mismatch |
|---|---:|---:|---:|---:|
| pluslvl | 14 | 12 | 2 | 0 |
| exerchk | 11 | 11 | 0 | 0 |
| gainstr | 7 | 6 | 1 | 0 |
| regen_hp | 12 | 8 | 4 | 0 |
| newuhs | 16 | 14 | 1 | 1 |
| wipe_engr_at | 2 | 2 | 0 | 0 |
| mhitm_ad_drst | 9 | 2 | 7 | 0 |
| peace_minded | 7 | 7 | 0 | 0 |
| **total** | **78** | **62** | **15** | **1** |

Of the 63 expressions both sides have, 62 match (98%); 1 differs. Wrong map entries: none found.
The mismatch:

- **newuhs, `Hallucination` -> `self.hallucination()`: a port bug.** C's `Hallucination` is
  `HHallucination && !Halluc_resistance` (youprop.h:120); `hunger.rs:140` tests
  `transient.hallucinating > 0` and ignores Halluc_resistance. The map entry is right
  (`props.rs` `hallucination()` includes `halluc_resistance()`).

No counterpart in the port: pluslvl `Upolyd` and `monhp_per_lvl` (documented as not modelled);
gainstr `otmp->cursed` (the port takes `cursed: bool`); regen_hp `Regeneration`, `Half_physical_damage`, `!(moves % 2)` and
`Sleepy` (the polymorph branch is not modelled); newuhs `!Levitation` (`selftouch` not
modelled); mhitm_ad_drst `mhitm_mgc_atk_negated` (the port calls `hero_negates`), `magr == &youmonst`,
`mdef == &youmonst`, `!rn2(10)`, `mdef->mhp`, `mhm->damage` (the port covers only the hero-as-defender path).
Matches that took a check of C: `ulevelmax < ulevel` in pluslvl (the port's `level_max > level` reads the level
before the increment, so it is the same test), `mal < A_NEUTRAL` (`A_NEUTRAL` is 0), `u.uhs <= WEAK`
(left `todo!` on purpose: `HungerState` is ordered the other way, the port writes `was >= Weak`).

### Check on all 209 ported functions

All 209 functions with a non-empty `rust_src` produced a skeleton:

- No run failed, and no output line was malformed.
- Every one of the 783 messages was found in `logic-messages.tsv` at its file:line.
- 514 of the 519 sheet draws come out as engine calls. The other 5 are:
  - 3 macros whose bodies draw: `AC_VALUE` twice and `LEVEL_SPECIFIC_NOCORPSE`;
  - 2 copies that `Maybe_Half_Phys` makes by repeating its argument. Each of these is drawn once in the skeleton.

## Measurement: 8 hand ports against their skeletons

| Function | Area | Milestone | Hand port |
|---|---|---|---|
| exper.c `pluslvl` | hero | M2 | `nethacked-sim/src/experience.rs:173-205` |
| attrib.c `exerchk` | hero | M2 | `nethacked-sim/src/exercise.rs:113-156` |
| attrib.c `gainstr` | hero | M2 | `nethacked-sim/src/attributes.rs:221-241` |
| allmain.c `regen_hp` | interface | M2 | `nethacked-sim/src/moveloop.rs:104-127` |
| eat.c `newuhs` | items | M2 | `nethacked-sim/src/hunger.rs:18-168` |
| engrave.c `wipe_engr_at` | world | older | `nethacked-sim/src/actions/engrave.rs:58-87` |
| uhitm.c `mhitm_ad_drst` | combat | older | `nethacked-sim/src/ad_effects.rs:265-281` |
| makemon.c `peace_minded` | monsters | older | `nethacked-core/src/peace.rs:51-130`, `nethacked-sim/src/peace.rs:32-52` |

How I counted:

- **Branch points.** Every `if`, `case` arm and loop on the sheet counts, plus every `?:` in a statement or message argument. `debugpline` is left out.
  - **same**: the port has the branch with the same condition.
  - **merged**: the port folds it into another branch or a value (`.min`, `.max`, an inverted early return, one `if` for two). The effect is the same.
  - **changed**: the port has the branch, but part of the condition is missing.
  - **missing**: the port has no branch for it.
- **Draws** come from the sheet's ROLLs, checked for the same order, bound and conditionality.
- **Messages** come from the sheet's MSG texts.
- **Port lines.** I counted the port's logical lines, one per statement or branch head, without braces or comments. Each line is one of three kinds:
  - **D**: a branch head, a draw, or a message. The skeleton fixes these lines in advance.
  - **calls**: a call of a C function. The skeleton fixes these too, but they are not decision points.
  - **M**: data mapping only, such as field access, conversion or plumbing. This stays the porter's job.
  - Line counts are a judgement call. The branch, draw and message counts are not.

| Function | C branch pts | same | merged | changed | missing | draws same/C | msgs same/C | port lines D / calls / M | D share (D+calls) |
|---|---:|---:|---:|---:|---:|---:|---:|---|---:|
| pluslvl | 12 | 4 | 2 | 0 | 6 | 0/0 (callee order ok, `monhp_per_lvl` missing) | 2/2 | 9 / 4 / 6 | 47% (68%) |
| exerchk | 10 | 7 | 3 | 0 | 0 | 2/2 | 1/1 | 13 / 1 / 10 | 54% (58%) |
| gainstr | 6 | 6 | 0 | 0 | 0 | 3/3 | 0/0 | 10 / 0 / 4 | 71% (71%) |
| regen_hp | 13 | 2 | 4 | 2 | 5 | 1/3 | 0/0 | 9 / 0 / 4 | 69% (69%) |
| newuhs | 31 | 21 | 7 | 2 | 1 | 1/1 | 8/8 | 33 / 6 / 17 | 59% (70%) |
| wipe_engr_at | 6 | 2 | 2 | 2 | 0 | 2/2 (callee `wipeout_text` draws missing) | 0/0 | 4 / 0 / 10 | 29% (29%) |
| mhitm_ad_drst | 10 | 5 | 0 | 0 | 5 | 1/5 | 0/3 | 5 / 2 / 3 | 50% (70%) |
| peace_minded | 12 | 10 | 1 | 0 | 1 | 2/2 | 0/0 | 12 / 0 / 31 | 28% (28%) |
| **total** | **100** | **57** | **19** | **6** | **18** | **12/18** | **11/14** | **95 / 13 / 85** | **49% (56%)** |

What the numbers say:

- **Missing pieces.** Across the 8 ports, 18 of C's 100 branch points are missing and 6 more are changed. 6 of 18 draws are missing, and 3 of 14 messages. In the skeleton, each of these is a line the porter would have had to delete on purpose.
- **What gets fixed.** About half of a hand port's logical lines (95 of 193) are branches, draws and texts. The skeleton fixes all of them before work starts, or 108 of 193 with calls. The other 85 lines (44%) are data mapping that stays manual.
- **Variation.** The share runs from 28%, for the input-struct design of `peace_minded`, to 71% for `gainstr`.
- **The skeleton's own lines.** The 8 skeletons have 252 code lines. 93 of them (37%) need no change. The other 159 carry a `todo!` for data mapping, with the control flow and draw position around it already fixed.
- **Missing code is partly undocumented.** Ports that document "not modelled" (pluslvl, regen_hp, newuhs, wipe_engr_at) account for most of the missing branches. Still, 7 of the 20 divergences below are live with no correct note in the port: rows 2, 3, 5, 16, 17, 19 and 20. Row 19's note rests on a false premise.

## Candidate bugs (not fixed)

"Live" means the divergence shows up in play now. "Latent" means it waits for a feature the engine does not have yet. "Documented" means the port already says "not modelled". The last column says whether the skeleton puts the C line in front of the porter.

| # | C | Rust | Divergence | Kind | In skeleton |
|---|---|---|---|---|---|
| 1 | exper.c:319-323 | sim/src/experience.rs:174-181 | When polymorphed, `monhp_per_lvl` (draws `rnd(8)` and others, makemon.c:989-1004) and `u.mh`/`u.mhmax` growth are missing. The draw stream differs on a level-up while polymorphed. | live, documented | yes |
| 2 | exper.c:332-333 | sim/src/experience.rs:183-184 | `u.uenpeak` is never raised, so spell.c:1317 cannot choose its "…yet" wording. | live | yes |
| 3 | exper.c:357-367 | sim/src/experience.rs:197-201 | The rank achievement (`record_achievement(achieve_rank)`) and livelog are not recorded. | live | yes |
| 4 | exper.c:368-369 | sim/src/experience.rs:195 | `u.ulevelpeak` is not tracked. The priest's suggested donation (priest.c:637) uses the current level instead (sim/src/actions/religion.rs:297 says so). | live, documented | yes |
| 5 | allmain.c:632-633 | sim/src/moveloop.rs:110 | `u.mh < 1` should call `rehumanize()`; the port only returns. | live (C: "shouldn't happen") | yes |
| 6 | allmain.c:634-641 | sim/src/moveloop.rs:113-118 | An eel out of water does not lose HP, and the draws `rn2(u.mh)` and `rn2(8)` are missing. | live, documented | yes |
| 7 | allmain.c:643, 658, 661-664 | sim/src/moveloop.rs:106-118 | `U_CAN_REGEN()` (Regeneration, or Sleepy while asleep) is missing. Its +1/+2 heal is lost, and C draws `rn2(100)` when Stressed+moved with Regeneration but the port does not. | latent, documented | yes |
| 8 | eat.c:3423 | sim/src/hunger.rs:85-91 | Fainting does not make the hero deaf (`incr_itimeout(&HDeaf, duration)`). | live, documented | yes |
| 9 | eat.c:3430-3431 | sim/src/hunger.rs:85-91 | `selftouch("Falling, you")` is missing when the hero faints while not levitating. In C a wielded cockatrice corpse can stone the hero here. | live, documented | yes |
| 10 | eat.c:3477-3479, 3496-3498 | sim/src/hunger.rs:151-153 | The hunger line stops any occupation. C keeps `eatfood` and `opentin` going. | latent (no tin occupation) | yes |
| 11 | engrave.c:276 | sim/src/actions/engrave.rs:60-62 | `HEADSTONE` and `nowipeout` engravings are not excluded from wiping. | latent (no such media) | yes |
| 12 | engrave.c:279 | sim/src/actions/engrave.rs:69 | `ENGR_BLOOD` is not excluded from the `rn2(1 + 50 / (cnt + 1))` draw. | latent | yes |
| 13 | engrave.c:283 (wipeout_text engrave.c:134-135, 164) | sim/src/actions/engrave.rs:72-79 | `wipeout_text`'s per-character draws `rn2(lth)`, `rn2(4)` and `rn2(ln)` are never made. The stream diverges on every wipe with `cnt > 0`. | live, documented | as a call only |
| 14 | uhitm.c:3129-3142 | none | The arm where the hero attacks is missing: draws `rn2(8)`, `rn2(10)` and `rn1(10, 6)`, and the messages "%s was poisoned!", "poison doesn't seem to affect %s." and "poison was deadly...". | latent (no polymorphed melee) | yes |
| 15 | uhitm.c:3126, 3159-3163 | sim/src/combat.rs:599-640; core/src/combat.rs:321-335 | In monster-vs-monster fights, the negation `rn2(10)`, the `rn2(8)` and `mhitm_really_poison` are missing ("side effects deferred"). The stream diverges in pet fights with poisonous attackers. | live, documented | yes |
| 16 | uhitm.c:3155-3157 | sim/src/ad_effects.rs:274-278 | `s_suffix(Monnam(magr))` produces "The soldier ant's sting was poisoned!". The port produces "Soldier ant's sting was poisoned!", and sim/tests/monster_attack_tests.rs:748 pins that text. | live | `todo!("s_suffix(Monnam(magr))")` only |
| 17 | mhitu.c:149-153 (`mpoisons_subj`) | sim/src/ad_effects.rs:566-575 | For AT_WEAP, C says "weapon" when the wielded weapon is poisoned. The port always says "attack". This matters for the erinys's AT_WEAP AD_DRST. | live | no (callee) |
| 18 | uhitm.c:83-84 (`mhitm_mgc_atk_negated`) | sim/src/ad_effects.rs:41-43 | A cancelled attacker should be negated with no draw. `hero_negates` always draws `rn2(10)` and ignores `is_cancelled` (arena/src/lib.rs:159-161), which the sibling handlers at ad_effects.rs:102, 113 and 164 check. | latent (nothing sets `is_cancelled` in play) | no (callee) |
| 19 | makemon.c:2280-2281 | core/src/peace.rs:60-62 | The Erinys case (`!u.ualign.abuse`, no draw) is skipped because "no BESTIARY entry is an Erinys", which is false: `MonsterSpeciesId::ERINYS` is in BESTIARY, lawful (10) and not always hostile. In Gehennom, a lawful hero gets two draws instead of none, and a neutral or chaotic hero always gets a hostile erinys. | live | yes |
| 20 | makemon.c:2298-2299 | sim/src/peace.rs:50 | `is_minion: false` is passed for every species, but couatl, Aleax, Angel, ki-rin, Archon and high priest carry `minion`. A co-aligned minion draws twice instead of not at all, and can be hostile with record ≥ 0. | live | no (call-site data) |

The skeleton of the ported function itself would have put 15 of these 20 in front of the porter. Two more appear only as a call or as a `todo!`. The last three sit in a callee or at the call site, and skeletons of those functions would be needed.

## Recommendation

**Yes: give each M3 worker the generated skeleton of every C function on their card, as the file they start from.** The numbers from these 8 ports:

- **Gaps it would have prevented.** In 8 already-reviewed ports, 18% of C's branches, 33% of draws (6/18) and 21% of messages (3/14) are missing. The skeleton states all of them in place, in C order, with file:line. 15 of the 20 divergences found here are lines of the function's own skeleton.
- **Work it removes.** About half of a port's logical lines (49%, or 56% with calls) are branches, draws and texts that the skeleton fixes in advance. That is the error-prone half, where order and short-circuits decide the draw stream. The other ~44% is data mapping, which no skeleton removes.
- **Cost.** About 0.1 s per function, standard library only. It ran on all 209 ported functions with no failure, and every message matched the TSV.

Rules for its use:

1. Every draw, branch and `msg!` in the skeleton either stays or becomes a comment that says why it is left out ("not modelled: …"). A reviewer can then diff the port's draws against the skeleton's draw list.
2. Hand over the callees' skeletons too, when a card says it covers them. Rows 13, 17 and 18 above are callee bugs.
3. Keep the C oracle tests and the Workflow review. The skeleton does not see call-site data (rows 16 and 20) or meaning inside `todo!`.

Limits to tell workers:

- The skeleton does not compile.
- Conditions with a draw are `c!(…)` C text with the draws already in Rust.
- Macros whose bodies draw show as `NAME!(…)`.
- Backward gotos are `todo!`.
- The sheet shows only calls of mechanics functions as CALL; other statement-level calls are DO. Calls inside expressions stay in `todo!` text.

## Engine map

Every skeleton starts with a `//` block, the function's engine map (`scripts/plan/engine_map.py`):
the Rust fns that already cite it (`// C: file.c fn`, `file.c:LINE`, the join of `c_logic.py`) with
their callers, the engine counterpart of each C callee, the C globals and macros that
`c_rust_map.toml` maps (and those it does not), and where the i18n crate has each message text.
`--no-engine-map` hides it. `python3 scripts/plan/engine_map.py --functions a,b | --card S3 | --cluster M3-05`
prints the same for many functions; it needs no clang (the index and the C text). A function the
index lacks (no draws, messages or prompts, e.g. `find_ac`) is located in the C source.
