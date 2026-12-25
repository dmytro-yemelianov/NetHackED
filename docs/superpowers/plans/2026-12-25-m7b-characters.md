# M7b Roles, Food and Artifacts Implementation Plan

> **For agentic workers:** this plan is run by the *Run protocol* below. One
> orchestrator dispatches batch agents, and a review runs after every gate. Do not
> wrap tasks in a per-task review loop. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Deliver release v0.15.0 of roadmap milestone M7: all thirteen roles and the choice of a character, C's food, lamps that burn down, artifacts in a fight and `#invoke`, genocide and detection.

**Architecture:** wave 0 brings the state and records the scenes of C (Sonnet). Wave 1 ports C in five lanes at once (Opus). Wave 2 wires the choice of a character and the new commands into the APIs and both frontends, repairs what the review finds, and cleans up.

**Spec:** [`docs/superpowers/specs/2026-12-24-m7-content-design.md`](../specs/2026-12-24-m7-content-design.md).
**Worker rules:** [`docs/workflow.md`](../../workflow.md).

The tools in the hand (the whip, the polearm, the grapple, traps set by hand, grease, figurines and the like) moved to M7c, which was the smallest part. The digging ray stays here: without it a wand of digging does nothing outside an engulfer.

## Global Constraints

The constraints of the [M7a plan](2026-12-24-m7a-magic.md#global-constraints) hold here. Read `M7b` for its `M7a`, and this plan's path for its path. What differs:

- **Opus ports C:** R1, E1, E2, L1, K1, A1, A2, D2, D1. **Sonnet:** X1, X2, O1, O2, F1, Z1. **Haiku:** the gates' routine.
- After X2 no engine task adds a field of state, a question or a C extraction. Stop and report.
- **Every recorded scene has a `@want` line** that its trace matches.

## Batching

| Wave | Batch | Tasks | Model | Lane | Waits for |
|---|---|---|---|---|---|
| 0 | Metrics | K0 | Sonnet | `tools` | the release of v0.14.0 |
| 0 | State | X1, X2 | Sonnet | `sim` | M7a's gate 2 |
| 0 | Oracle | O1, O2 | Sonnet | `oracle` | O2: X2 |
| 1 | Roles | R1 | Opus | `roles` | gate 0 |
| 1 | Food | E1, E2 | Opus | `food` | gate 0 |
| 1 | Light | L1, K1 | Opus | `light` | gate 0 |
| 1 | Artifacts | A1, A2 | Opus | `arti` | gate 0 |
| 1 | Scrolls | D2, D1 | Opus | `scrolls` | gate 0 |
| 2 | Repair meals | Y1 | Opus | `food` | gate 1's review |
| 2 | Repair blows | Y2 | Opus | `arti` | gate 1's review |
| 2 | Frontends | F1 | Sonnet | `surface` | gate 1 |
| 2 | Cleanup | Z1 | Sonnet | `sim` | F1 and the repairs |
| 2 | Repair arti | Y3 | Opus | `arti` | the final review |
| 2 | Repair surface | Y4 | Sonnet | `surface` | the final review |

Gate 0 follows wave 0, gate 1 wave 1 with its review, gate 2 wave 2 with the final review and the release's checks.

## Stubs

| Stub | Card | Callers |
|---|---|---|
| `randrole` | R1 | X1 |
| `skills_for_role` | R1 | X1 |
| `u_init_carry_attr_boost` | R1 | X1 |
| `vary_init_attr` | R1 | X1 |
| `Hear_again` | E1 | X1 |
| `book_disappears` | E1 | X1 |
| `cprefx` | E1 | X1 |
| `eating_conducts` | E1 | X1 |
| `eating_dangerous_corpse` | E1 | X1 |
| `eating_glob` | E1 | X1 |
| `eatmupdate` | E1 | X1 |
| `floorfood` | E1 | X1 |
| `food_disappears` | E1 | X1 |
| `maybe_cannibal` | E1 | X1 |
| `outrumor` | E1 | X1 |
| `Popeye` | E2 | X1 |
| `hatch_egg` | E2 | X1 |
| `obj_here` | E2 | X1, E1 |
| `opentin` | E2 | X1, E1 |
| `start_tin` | E2 | E1 |
| `tin_ok` | E2 | E1 |
| `tinnable` | E2 | E1 |
| `use_tin_opener` | E2 | X1 |
| `use_tinning_kit` | E2 | X1 |
| `use_up_tin` | E2 | E1 |
| `vomit` | E2 | X1, E1 |
| `vomiting_dialogue` | E2 | X1 |
| `begin_burn` | L1 | X1 |
| `burn_object` | L1 | X1 |
| `catch_lit` | L1 | X1 |
| `do_blinding_ray` | L1 | A2 |
| `flash_hits_mon` | L1 | X1 |
| `light_cocktail` | L1 | X1 |
| `obj_is_burning` | L1 | X1 |
| `obj_merge_light_sources` | L1 | X1 |
| `obj_sheds_light` | L1 | X1 |
| `obj_split_light_source` | L1 | X1 |
| `peffect_oil` | L1 | X1 |
| `release_camera_demon` | L1 | X1 |
| `show_transient_light` | L1 | X1 |
| `snuff_candle` | L1 | X1 |
| `snuff_light_source` | L1 | X1 |
| `snuff_lit` | L1 | X1 |
| `splash_lit` | L1 | X1 |
| `transient_light_cleanup` | L1 | X1 |
| `use_camera` | L1 | X1 |
| `zap_dig` | K1 | X1 |
| `Sting_effects` | A1 | X1 |
| `arti_reflects` | A1 | X1 |
| `arti_speak` | A1 | X1 |
| `artifact_hit` | A1 | X1 |
| `attacks` | A1 | X1 |
| `defends` | A1 | X1 |
| `defends_when_carried` | A1 | X1 |
| `set_artifact_intrinsic` | A1 | X1 |
| `find_artifact` | A1 | X1 |
| `hmon_hitmon_msg_lightobj` | A1 | X1 |
| `init_artifacts` | A1 | X1 |
| `mkot_trap_warn` | A1 | X1 |
| `nohandglow` | A1 | X1 |
| `resists_blnd_by_arti` | A1 | X1, L1 |
| `retouch_equipment` | A1 | X1, E1 |
| `retouch_object` | A1 | X1, E1 |
| `shade_glare` | A1 | X1 |
| `spec_abon` | A1 | X1 |
| `spec_dbon` | A1 | X1 |
| `special_dmgval` | A1 | X1 |
| `the_unique_obj` | A1 | X1 |
| `touch_artifact` | A1 | X1, E1 |
| `u_carried_gloves` | A1 | X1 |
| `undiscovered_artifact` | A1 | X1 |
| `arti_invoke` | A2 | A1 |
| `artifact_has_invprop` | A2 | X1 |
| `disp_artifact_discoveries` | A2 | X1 |
| `finesse_ahriman` | A2 | X1 |
| `mplayer_talk` | A2 | X1 |
| `cap_spe` | D2 | X1 |
| `count_worn_stuff` | D2 | X1 |
| `do_class_genocide` | D2 | X1 |
| `do_genocide` | D2 | X1 |
| `ghost_from_bottle` | D2 | X1 |
| `kill_genocided_monsters` | D2 | X1 |
| `list_genocided` | D2 | X1 |
| `mongrantswish` | D2 | X1 |
| `peffect_blindness` | D2 | X1 |
| `peffect_booze` | D2 | X1 |
| `peffect_confusion` | D2 | X1 |
| `peffect_enlightenment` | D2 | X1 |
| `peffect_extra_healing` | D2 | X1 |
| `peffect_full_healing` | D2 | X1 |
| `peffect_gain_energy` | D2 | X1 |
| `peffect_hallucination` | D2 | X1 |
| `peffect_healing` | D2 | X1 |
| `peffect_paralysis` | D2 | X1 |
| `peffect_see_invisible` | D2 | X1 |
| `peffect_sickness` | D2 | X1 |
| `peffect_sleeping` | D2 | X1 |
| `read_ok` | D2 | X1 |
| `seffect_amnesia` | D2 | X1 |
| `seffect_confuse_monster` | D2 | X1 |
| `seffect_create_monster` | D2 | X1 |
| `seffect_destroy_armor` | D2 | X1 |
| `seffect_fire` | D2 | X1 |
| `seffect_scare_monster` | D2 | X1 |
| `seffect_taming` | D2 | X1 |
| `get_mon_location` | D1 | X1 |
| `map_monst` | D1 | X1 |
| `monster_detect` | D1 | X1 |
| `object_detect` | D1 | X1 |
| `seffect_food_detection` | D1 | X1 |
| `seffect_gold_detection` | D1 | X1 |
| `trapped_chest_at` | D1 | X1 |
| `trapped_door_at` | D1 | X1 |
| `use_crystal_ball` | D1 | X1, A2 |
| `glibr` | Y1 | X1 |

## Calls of done ports into the cards

The callee's card makes each, at C's line. The section reads none when every call is written.

| Callee (card) | Callers (C line of the call) |
|---|---|
| `randrole` (R1) | `halu_gname` (pray.c:2591) |
| `skills_for_role` (R1) | `restricted_spell_discipline` (u_init.c:1096); `u_init_skills_discoveries` (u_init.c:1404) |
| `u_init_carry_attr_boost` (R1) | `u_init_inventory_attrs` (u_init.c:1392) |
| `vary_init_attr` (R1) | `u_init_inventory_attrs` (u_init.c:1391) |
| `Hear_again` (E1) | `unfaint` (eat.c:3338); `gain_guardian_angel` (minion.c:504) |
| `book_disappears` (E1) | `obfree` (shk.c:1198) |
| `cprefx` (E1) | `start_eating` (eat.c:2041) |
| `eating_conducts` (E1) | `eat_brains` (eat.c:663) |
| `eating_dangerous_corpse` (E1) | `nh_timeout` (timeout.c:815,828) |
| `eating_glob` (E1) | `shrink_glob` (mkobj.c:1566) |
| `eatmupdate` (E1) | `make_hallucinated` (potion.c:418) |
| `floorfood` (E1) | `dosacrifice` (pray.c:1870) |
| `food_disappears` (E1) | `obfree` (shk.c:1196) |
| `maybe_cannibal` (E1) | `eat_brains` (eat.c:691) |
| `outrumor` (E1) | `doread` (read.c:368) |
| `Popeye` (E2) | `slime_dialogue` (timeout.c:427); `stoned_dialogue` (timeout.c:158) |
| `hatch_egg` (E2) | the timer queue at expiry, `run_timers` (timeout.c), not by the table of `nhl_get_timertype` (nhlua.c) |
| `obj_here` (E2) | `eatfood` (eat.c:523); `in_container` (pickup.c:2687) |
| `opentin` (E2) | `newuhs` (eat.c:3478,3497) |
| `use_tin_opener` (E2) | `doapply` (apply.c:4365) |
| `use_tinning_kit` (E2) | `doapply` (apply.c:4295) |
| `vomit` (E2) | `drinkfountain` (fountain.c:297); `drinksink` (fountain.c:678) |
| `vomiting_dialogue` (E2) | `nh_timeout` (timeout.c:628) |
| `begin_burn` (L1) | `dorub` (apply.c:1828); `use_candelabrum` (apply.c:1383); `use_lamp` (apply.c:1698); `Armor_on` (do_wear.c:899); `m_initinv` (makemon.c:815); `mktrap_victim` (mklev.c:1919); `muse_unslime` (muse.c:3189); `readobjnam` (objnam.c:5090); `ready_weapon` (wield.c:246); `create_object` (sp_lev.c:2426); `mon_wield_item` (weapon.c:919); `m_dowear_type` (worn.c:975) |
| `burn_object` (L1) | the timer queue at expiry, `run_timers` (timeout.c), not by the table of `nhl_get_timertype` (nhlua.c) |
| `catch_lit` (L1) | `fire_damage` (trap.c:4466); `ignite_items` (trap.c:7176) |
| `flash_hits_mon` (L1) | `bhit` (zap.c:4005); `bhitm` (zap.c:475) |
| `light_cocktail` (L1) | `doapply` (apply.c:4350) |
| `obj_is_burning` (L1) | `in_container` (pickup.c:2626) |
| `obj_merge_light_sources` (L1) | `use_candle` (apply.c:1460); `merged` (invent.c:852) |
| `obj_sheds_light` (L1) | `throwit` (dothrow.c:1843); `dealloc_obj` (mkobj.c:2777); `splitobj` (mkobj.c:500); `return_from_mtoss` (mthrowu.c:959); `mpickobj` (steal.c:647) |
| `obj_split_light_source` (L1) | `splitobj` (mkobj.c:501) |
| `peffect_oil` (L1) | `peffects` (potion.c:1412) |
| `release_camera_demon` (L1) | `breakobj` (dothrow.c:2523); `hmon_hitmon_misc_obj` (uhitm.c:1145) |
| `show_transient_light` (L1) | `bhit` (zap.c:3903,3916) |
| `snuff_candle` (L1) | `really_kick_object` (dokick.c:734); `throwit` (dothrow.c:1818); `throwit_mon_hit` (dothrow.c:1490); `return_from_mtoss` (mthrowu.c:942) |
| `snuff_light_source` (L1) | `set_lit` (read.c:2486); `mpickobj` (steal.c:683) |
| `snuff_lit` (L1) | `gulpmm` (mhitm.c:870); `gulpmu` (mhitu.c:1400); `in_container` (pickup.c:2627); `litroom` (read.c:2517) |
| `splash_lit` (L1) | `trapeffect_rust_trap` (trap.c:1636,1701); `water_damage` (trap.c:4722) |
| `transient_light_cleanup` (L1) | `bhit` (zap.c:4136) |
| `use_camera` (L1) | `doapply` (apply.c:4353) |
| `zap_dig` (K1) | `weffects` (zap.c:3460) |
| `Sting_effects` (A1) | `toggle_blindness` (potion.c:360); `see_monsters` (display.c:1522) |
| `arti_reflects` (A1) | `mon_reflects` (muse.c:2807) |
| `arti_speak` (A1) | `doapply` (apply.c:4422); `ready_weapon` (wield.c:242) |
| `artifact_hit` (A1) | `throwit` (dothrow.c:1745); `toss_up` (dothrow.c:1353); `return_from_mtoss` (mthrowu.c:936); `hmon_hitmon_weapon_melee` (uhitm.c:1016); `mhitm_ad_phys` (uhitm.c:4068,4164) |
| `attacks` (A1) | `domove_fight_web` (hack.c:2035); `disarm_holdingtrap` (trap.c:5580); `untrap_prob` (trap.c:5307) |
| `defends` (A1) | `Resists_Elem` (mondata.c:175); `resists_magm` (mondata.c:228); `mhitm_ad_drin` (uhitm.c:3225); `mhitm_ad_were` (uhitm.c:4280); `drain_item` (zap.c:1392); `defended` (mondata.c:99) |
| `defends_when_carried` (A1) | `Resists_Elem` (mondata.c:194); `drain_item` (zap.c:1392); `resists_magm` (mondata.c:241); `trapeffect_anti_magic` (trap.c:2370,2428) |
| `summon_furies` (A2) | `uchangealign` (attrib.c:1348) |
| `set_artifact_intrinsic` (A1) | `oname` (do_name.c:407); `setworn` (worn.c:106,130); `setnotworn` (worn.c:173); `addinv_core1` (invent.c:992); `freeinv_core` (invent.c:1384) |
| `protects` (A1) | `magic_negation` (mhitu.c:1117) |
| `find_artifact` (A1) | `xname_flags` (objnam.c:661) |
| `hmon_hitmon_msg_lightobj` (A1) | `hmon_hitmon` (uhitm.c:1881) |
| `init_artifacts` (A1) | `newgame` (allmain.c:792) |
| `mkot_trap_warn` (A1) | `moveloop_core` (allmain.c:351) |
| `nohandglow` (A1) | `hmon_hitmon` (uhitm.c:1912) |
| `resists_blnd_by_arti` (A1) | `resists_blnd` (mondata.c:264); `flashburn` (zap.c:3075) |
| `retouch_equipment` (A1) | `uchangealign` (attrib.c:1360); `newman` (polyself.c:463); `polymon` (polyself.c:1021); `mhitm_ad_were` (uhitm.c:4285); `rehumanize` (polyself.c:1415) |
| `retouch_object` (A1) | `doapply` (apply.c:4230); `accessory_or_armor_on` (do_wear.c:2355); `ready_weapon` (wield.c:191) |
| `shade_glare` (A1) | `hmon_hitmon_weapon_ranged` (uhitm.c:892); `dmgval` (weapon.c:307) |
| `spec_abon` (A1) | `thitmonst` (dothrow.c:2166); `ohitmon` (mthrowu.c:348); `hitval` (weapon.c:184) |
| `spec_dbon` (A1) | `dmgval` (weapon.c:338) |
| `special_dmgval` (A1) | `kick_monster` (dokick.c:203); `kickdmg` (dokick.c:56); `hmon_hitmon_barehands` (uhitm.c:861) |
| `the_unique_obj` (A1) | `artifact_score` (end.c:929); `doname_base` (objnam.c:1292); `killer_xname` (objnam.c:1996) |
| `touch_artifact` (A1) | `hold_another_object` (invent.c:1227); `pick_lock` (lock.c:516,629); `can_touch_safely` (mon.c:1971); `meatmetal` (mon.c:1483); `meatobj` (mon.c:1587); `out_container` (pickup.c:2741); `pickup_object` (pickup.c:1826); `maybe_absorb_item` (steal.c:779); `select_hwep` (weapon.c:715) |
| `u_carried_gloves` (A1) | `doseduce` (mhitu.c:2146) |
| `undiscovered_artifact` (A1) | `flooreffects` (do.c:336,348); `do_oname` (do_name.c:302); `kick_nondoor` (dokick.c:1152); `use_misc` (muse.c:2582); `not_fully_identified` (objnam.c:1804); `otense` (objnam.c:2540); `dip_into` (potion.c:2397); `dodip` (potion.c:2286); `lava_damage` (trap.c:4602); `that_is_a_mimic` (uhitm.c:6236); `mon_wield_item` (weapon.c:913); `can_twoweapon` (wield.c:783); `doquiver_core` (wield.c:594,632); `dowield` (wield.c:428) |
| `artifact_has_invprop` (A2) | `dodown` (do.c:1162) |
| `disp_artifact_discoveries` (A2) | `doclassdisco` (o_init.c:957,1075); `dodiscovered` (o_init.c:814) |
| `finesse_ahriman` (A2) | `drop` (do.c:762) |
| `mplayer_talk` (A2) | `domonnoise` (sounds.c:1028) |
| `cap_spe` (D2) | `recharge` (read.c:1007) |
| `count_worn_stuff` (D2) | `doremring` (do_wear.c:1878); `dotakeoff` (do_wear.c:1837) |
| `do_class_genocide` (D2) | `seffect_genocide` (read.c:1735) |
| `do_genocide` (D2) | `seffect_genocide` (read.c:1737); `throne_sit_effect` (sit.c:131) |
| `ghost_from_bottle` (D2) | `dodrink` (potion.c:604) |
| `kill_genocided_monsters` (D2) | `goto_level` (do.c:1817) |
| `list_genocided` (D2) | `disclose` (end.c:665) |
| `mongrantswish` (D2) | `dowaterdemon` (fountain.c:82); `djinni_from_bottle` (potion.c:2845) |
| `peffect_blindness` (D2) | `peffects` (potion.c:1390) |
| `peffect_booze` (D2) | `peffects` (potion.c:1347) |
| `peffect_confusion` (D2) | `peffects` (potion.c:1380) |
| `peffect_enlightenment` (D2) | `peffects` (potion.c:1350) |
| `peffect_extra_healing` (D2) | `peffects` (potion.c:1399) |
| `peffect_full_healing` (D2) | `peffects` (potion.c:1402) |
| `peffect_gain_energy` (D2) | `peffects` (potion.c:1409) |
| `peffect_hallucination` (D2) | `peffects` (potion.c:1341) |
| `peffect_healing` (D2) | `peffects` (potion.c:1396) |
| `peffect_paralysis` (D2) | `peffects` (potion.c:1361) |
| `peffect_see_invisible` (D2) | `peffects` (potion.c:1358) |
| `peffect_sickness` (D2) | `peffects` (potion.c:1377) |
| `peffect_sleeping` (D2) | `peffects` (potion.c:1364) |
| `read_ok` (D2) | `doread` (read.c:358) |
| `seffect_amnesia` (D2) | `seffects` (read.c:2268) |
| `seffect_confuse_monster` (D2) | `seffects` (read.c:2216) |
| `seffect_create_monster` (D2) | `seffects` (read.c:2231) |
| `seffect_destroy_armor` (D2) | `seffects` (read.c:2212) |
| `seffect_fire` (D2) | `seffects` (read.c:2271) |
| `seffect_scare_monster` (D2) | `seffects` (read.c:2220) |
| `seffect_taming` (D2) | `seffects` (read.c:2238) |
| `get_mon_location` (D1) | `do_light_sources` (light.c:192) |
| `map_monst` (D1) | `do_vicinity_map` (detect.c:1531) |
| `monster_detect` (D1) | `drinkfountain` (fountain.c:353); `peffect_monster_detection` (potion.c:948) |
| `object_detect` (D1) | `peffect_object_detection` (potion.c:957) |
| `seffect_food_detection` (D1) | `seffects` (read.c:2254) |
| `seffect_gold_detection` (D1) | `seffects` (read.c:2250) |
| `trapped_chest_at` (D1) | `trap_description` (pager.c:174) |
| `trapped_door_at` (D1) | `trap_description` (pager.c:176) |
| `use_crystal_ball` (D1) | `doapply` (apply.c:4359) |
| `glibr` (Y1) | `moveloop_core` (allmain.c:273) |

Shared callers, whose one card makes the calls owed there (against the stubs of the others):

| Function | Owner | Calls it makes |
|---|---|---|
| `throwit` | A1 | `artifact_hit`, `snuff_candle`, `obj_sheds_light` |
| `return_from_mtoss` | A1 | `artifact_hit`, `snuff_candle`, `obj_sheds_light` |
| `ready_weapon` | A1 | `retouch_object`, `arti_speak`, `begin_burn` |
| `doeat` | E1 | its own, `start_tin`, `retouch_object`, `touch_artifact` |
| `cpostfx` | E1 | its own, `retouch_equipment` |
| `doapply` | L1 | `use_camera`, `light_cocktail`, `use_tin_opener`, `use_tinning_kit`, `use_crystal_ball`, `retouch_object`, `arti_speak` |

## Run protocol (orchestrator)

As in the [M7a plan](2026-12-24-m7a-magic.md#run-protocol-orchestrator).

## Wave 0

### Task K0: The metric tools (Sonnet, lane `tools`)

**Ports** none. Runs before the rest of wave 0. Files: `scripts/plan/pipeline_metrics.py`, `scripts/plan/gate_metrics.py`, their tests in `scripts/tests/`, `docs/pipeline-metrics.md` ("How to read").

- [ ] `gate_metrics.py` matches an agent to a card only within the plan's milestone (the `M7A batch` prefix, or a start after the previous gate for descriptions without one). Test: a card W1 of M5b and one of M7a in one directory; only the second is priced. A port card with id S or I is not priced as a repair.
- [ ] `pipeline_metrics.py` has an idle cause `sleep`: the part of a gap in which the Mac slept, from `pmset -g log` (Entering Sleep to a full Wake; DarkWake does not end it), read once, injectable in tests, and absent without an error on a machine without `pmset`. Check on real data: 2026-12-24 21:32 to 23:50 local time.
- [ ] Per review: findings by severity, dollars per finding, and which review caught each (gate or final), from the GR rows of `docs/findings.md` and the review workflows' transcripts; dollars per closed finding of the repair cards.
- [ ] The share of recorded scenes that replay whole, per table of `tests/oracle/magic/*.tsv`, at both refs of `gate_metrics.py`.
- [ ] The column "graph calls" is removed, from the page's "How to read" too.
- [ ] The section of M7a in `docs/pipeline-metrics.md`, made with the corrected tools.

### Task X1: The character's state (Sonnet, lane `sim`)

**Ports** none.

- [ ] `RoleId` has C's thirteen roles, from `data/nethack-5.0/roles.toml` and never typed; race, gender and alignment are each a choice of its own with C's allowed sets, and C's `flags.initrole`, `initrace`, `initgend`, `initalign` and the role filter.
- [ ] Every table keyed by a role covers all thirteen: kits, pantheons, quests, skills, pictures of the hero.
- [ ] Every reader of a replaced role, race, gender or alignment field is switched or named in the report with its reason (worker rule 9).
- [ ] A game started with today's nine roles is the same game: no golden moves.
- [ ] New fields, without their draws: `u.uhandedness`, `quest_status.ldrgend` and `nemgend`.
- [ ] The match of `role_ui_keys` (`crates/nethacked-tui/src/chargen.rs`) covers the thirteen roles too.

### Task X2: The rest of the state (Sonnet, lane `sim`, after X1)

**Ports** none.

- [ ] Food: `context.victual`'s `canchoke`, the tin's choice and its occupation; `u.uedibility` (written by D1's `food_detect`, read and cleared by E1's `doeat`); C's `ge.eatmbuf`, a `NoMoveMsg` for the end of mimicking with the form's or race's name and whether it was gold or an orange.
- [ ] An egg's timer is `ObjectTimerKind::HatchEgg` in the queue, in place of `obj.hatch_at`, with every reader switched. `hatch_egg` and `burn_object` are called by the timer queue at expiry (`run_timers`).
- [ ] Light: an object's fuel in `age`, `BURN_OBJECT` started by nobody yet, `context.warntype.obj`, `gw.warn_obj_cnt`, `gm.mkot_trap_warn_count`; the square of a camera's flash and a monster's `mtemplit`. The engine keeps deriving its lights and has no list of them.
- [ ] Artifacts: `gen_rust.py` `render_artifacts` emits the rest of C's `artilist[]` row from `artifacts.toml` (attack, defense, carried, cspfx, targets, invoke, cost, color) and `ArtifactDef` carries it. C's `artiexist` record (exists, found, gifted, wished, named and the rest) and `artidisco` in place of `arena.artifact_history`, every reader switched, `u.uconduct` for them, an object's invoke wait.
- [ ] Genocide: `mvitals[].mvflags` by species (G_GENOD, G_EXTINCT, MV_KNOWS_EGG; G_NOCORPSE with G_GENOD) in place of `GenocideRegistry`, its names and its classes, and of `extinct` and `known_eggs`; every reader is switched. Until D2 the blessed scroll's stand-in flags the species of its class that have G_GENO. `conducts.genocides` goes: genocideless is C's `num_genocides() == 0` over the flags, for the terminal, Python and the demo too.
- [ ] Confuse monster: `u.umconf`, saved, and recorded, set and compared by the oracle.
- [ ] Actions and questions, each with its API name: the choice of a character, `#invoke` and what its powers ask (the menu of dungeons of `invoke_create_portal`, and the direction, charge and untrap questions with the invoked artifact to go back to, so that a refusal sets `obj.age` as C does), the genocide's text, "Continue eating?", the warnings before a meal, the tin's "Eat it?", `#terrain`, `#genocided`, the crystal ball's symbol, `floorfood`'s question of the thing that lies here, to eat or to tin (y/n/q), with the bear trap, the iron bars and the gold, an eat and a tin action without a pack index, which worn armor a blessed destroy armor takes, where a blessed scroll of fire explodes (with the damage already drawn).
- [ ] The choice of a character waits in an object of its own before the world: the four picks with NONE and RANDOM, the filter, its question, and the random stream that `newgame` goes on with. A full `CharacterConfig` skips it and draws nothing.
- [ ] What a Browse question shows (the detected monsters, and the layers of `ter_typ`), given to the frontends with the question.
- [ ] The stubs of the table, each with `entered_stub(`. X2 calls none of them.
- [ ] No golden moves, but for a cause that a start value of C makes, named and proven.

### Task O1: The kit records the rest of the hero (Sonnet, lane `oracle`)

**Ports** none.

- [ ] The recorder starts a game as any role, race, gender and alignment, and `set` learns an object's fuel, a corpse's age, an artifact in the pack and a genocided kind.
- [ ] The scenes of each card of wave 1, from the simplest to the fullest, with every branch that draws, each with its `@want`. A branch that no scene reaches is named in the report.
- [ ] Scenes of the scroll and the spell of create monster are recorded with `@nowizard` too: in debug mode C asks which monster to make.
- [ ] A scene for each drawing branch of `fprefx`, `fpostfx` and `cpostfx`; one of a helm of opposite alignment that brings the furies; one of Sunsword wielded in a dark room.

### Task O2: The replay plays them (Sonnet, lane `oracle`, after X2)

**Ports** none.

- [x] An arm for each new command and question; each new trace replays up to the first stub, and the test names that stub.
- [x] O1's 654 rows that differ before a stub are sorted by cause: the loader, the replay's arms or a start value (repaired here), or C that a card of wave 1 ports (the card is named). No porter looks for a fault of the tests.

## Wave 1

### Task R1: Roles, race, gender and alignment (Opus, lane `roles`)

**Ports** role.c: `validrole`, `randrole`, `randrole_filtered`, `str2role`, `validrace`, `randrace`, `str2race`, `validgend`, `randgend`, `str2gend`, `validalign`, `randalign`, `str2align`, `ok_role`, `pick_role`, `ok_race`, `pick_race`, `ok_gend`, `pick_gend`, `ok_align`, `pick_align`, `rigid_role_checks`, `setrolefilter`, `gotrolefilter`, `rolefilterstring`, `clearrolefilter`, `promptsep`, `role_gendercount`, `race_alignmentcount`, `root_plselection_prompt`, `build_plselection_prompt`, `plnamesuffix`, `role_selection_prolog`, `role_menu_extra`, `genl_player_selection`, `genl_player_setup`, `reset_role_filtering`, `maybe_skip_seps`, `plsel_startmenu`, `setup_rolemenu`, `setup_racemenu`, `setup_gendmenu`, `setup_algnmenu`; u_init.c: `u_init_carry_attr_boost`, `skills_for_role`; attrib.c: `vary_init_attr`; and the rest of role.c `role_init` and u_init.c `u_init_misc`.

**Calls into other lanes:** none.

- [x] F209: `u_init` keeps the starting energy in `u.ueninc[u.ulevel]` (u_init.c:1411).
- [x] The thirteen roles: Caveman, Priest, Ranger and Samurai beside the nine, each with C's kit, attributes, skills, pantheon, quest and ranks.
- [x] Race, gender and alignment are chosen as C allows them for the role; what is left open is drawn in C's order with C's numbers.
- [x] The choice's menus and prompts as C words them; the engine gives them as questions, so every frontend asks the same.
- [x] What a role or race changes elsewhere and still stands on a fixed value: the Samurai's names of things and martial arts, the Priest who sees curses, the Ranger's multishot, the Caveman's meals.
- [x] Replay the card's scenes, each random number included.
- [x] `vary_init_attr` runs between `init_attr` and `u_init_carry_attr_boost`. The exceptions for its draws in `m4_gate1.rs` and `kit_tests.rs` go. The goldens of new games move by this cause, proven alone.
- [x] `role_init` draws both rn2(100) and `u_init_misc` its rn2(10), at C's place. The readers of handedness (steal/take.rs, wear/on.rs, wear/off.rs, and the names of worn and wielded things in the i18n crate's objnam/worn.rs, which say "right hand" always) and of the leader's and nemesis's gender (makemon.c, questpgr.c) are switched. The engine's `role_init` runs at a load too, as C's does: the card says what the draw does there.
- [x] `genl_player_setup` works over X2's object of the choice.
- [x] `pauper` stays with the other role-play options (M8): a marker in `u_init_skills_discoveries`, and the one of `pets/make.rs` says M8.

### Task E1: Corpses, choking, rot, rings eaten (Opus, lane `food`)

**Ports** eat.c: `is_edible`, `eatmdone`, `eatmupdate`, `choke`, `food_disappears`, `food_substitution`, `temp_resist`, `eating_dangerous_corpse`, `eating_conducts`, `maybe_cannibal`, `cprefx`, `temp_givit`, `eye_of_newt_buzz`, `violated_vegetarian`, `Hear_again`, `rottenfood`, `eatcorpse`, `eating_glob`, `garlic_breath`, `bounded_increase`, `accessory_has_effect`, `eataccessory`, `eatspecial`, `foodword`, `edibility_prompts`, `doeat_nonfood`, `eat_ok`, `offer_ok`, `Finish_digestion`; spell.c: `book_disappears`, `book_substitution`; and the rest of `doeat`, `cpostfx`, `givit`, `fprefx`, `fpostfx`, `bite` and `lesshungry` (partial in `eat.rs` and `identify/water.rs`), `floorfood` for eating and tinning; rumors.c: `outrumor` (over the ported `getrumor`).

**Calls into other lanes:** `obj_here`, `opentin`, `start_tin`, `tin_ok`, `tinnable`, `use_up_tin`, `vomit` (E2); `retouch_equipment`, `retouch_object`, `touch_artifact` (A1).

- [x] What raises `u.uenpeak` (eat.c:1113) calls `raise_uenpeak` (experience.rs); the same in A2 for artifact.c:1344.
- [x] `eatcorpse` whole: age, rot, `cprefx` and `cpostfx`, cannibals, intrinsics by `givit` and `temp_givit`.
- [x] Choking and "Continue eating?"; the warnings before a dangerous meal; conducts and vegetarian roles.
- [x] Rings, amulets, coins and other odd food for a form that eats them. `doeat`'s rn2(10) of a rustproofed meal and rn2(7) of old food; the rn2(20) of `choke` and of `eatcorpse`.
- [x] Replay the card's scenes, each random number included.
- [x] `floorfood` generalises `ask_offering` and `answer_offer` of `offer.rs`: no second copy. `still_chewing` of the iron bars stays a marker with its owner.
- [x] `is_edible` is a public function of the engine; `eat_ok` of `crates/nethacked-agent/src/filters.rs` reads it, so `arms.rs` lets a form eat what C lets it. `offer_ok` is there already: no second copy.

### Task E2: Tins, eggs, being sick (Opus, lane `food`, after E1)

**Ports** apply.c: `tinnable`, `use_tinning_kit`; eat.c: `costly_tin`, `use_up_tin`, `consume_tin`, `opentin`, `start_tin`, `tinopen_ok`, `use_tin_opener`, `tin_ok`, `vomit`, `Popeye`; mondata.c: `cantvomit`; timeout.c: `vomiting_dialogue`, `hatch_egg`; invent.c: `obj_here`; zap.c: `ubreatheu`.

**Calls into other lanes:** none.

- [x] The tin as an occupation with C's turns by tool, its kinds of preparation, traps and rot; the tinning kit.
- [x] Eggs laid, touched, hatched by their timer; vomiting and its warnings.
- [x] Replay the card's scenes, each random number included.

### Task L1: Lamps, candles, oil (Opus, lane `light`)

**Ports** apply.c: `do_blinding_ray`, `use_camera`, `snuff_candle`, `snuff_lit`, `splash_lit`, `catch_lit`, `light_cocktail`; dothrow.c: `release_camera_demon`; light.c: `show_transient_light`, `transient_light_cleanup`, `snuff_light_source`, `obj_sheds_light`, `obj_is_burning`, `obj_split_light_source`, `obj_merge_light_sources`; potion.c: `peffect_oil`; timeout.c: `see_lamp_flicker`, `lantern_message`, `burn_object`, `kind_name`; uhitm.c: `flash_hits_mon`; timeout.c: `begin_burn`.

**Calls into other lanes:** `resists_blnd_by_arti` (A1).

- [x] Fuel: `begin_burn`, `burn_object` with every warning, lamps, candles, the candelabrum and burning oil; a light moves, splits and merges with its object.
- [x] Light goes out under water and in an engulfer; the camera and a flash that hits a monster.
- [x] Replay the card's scenes, each random number included.
- [x] `begin_burn` and the ported `end_burn` replace `begin_artifact_light`, `end_artifact_light` and every direct write of `obj.lamplit` that stands for them (use_lamp, use_candelabrum, attach_candles, the cursed charging).
- [x] An artifact light (Sunsword, gold dragon scales worn) shines as far as `arti_light_radius` says, in `lamp_light` (sight/recalc.rs) too.
- [x] The engine has no list of light sources: `obj_split_light_source` and `obj_merge_light_sources` only set `lamplit` and make the view stale. L1 also ports the FLASHED_LIGHT branch of `bhit` and its transient light of a thrown lit object.
- [x] The camera also hits: its branch of `hmon_hitmon_misc_obj`. L1 owns that branch; A1 edits `hmon_hitmon_weapon_melee` in uhitm/weapon_hit.rs.
- [x] `identify/by_quaff.rs` belongs to lane `scrolls`: `peffect_oil` lives in a file of lane `light`, and L1 changes only the POT_OIL arm.

### Task K1: The digging ray (Opus, lane `light`, after L1)

**Ports** dig.c: `zap_dig`.

**Calls into other lanes:** none.

- [x] A wand of digging and the spell of dig: walls, doors, trees and rock, and those that cannot be dug; a hole in the floor; the rock that falls from the ceiling, also when she zaps down on stairs; the pit beside her pit and its flow; the watch, and the shopkeeper's doors and walls. It joins `zap_dig_engulfed` (engulf/zapped.rs), called by `zap_ray` (actions/wand/weffects.rs).
- [x] Replay the card's scenes, each random number included.

### Task A1: Artifacts in a fight (Opus, lane `arti`)

**Ports** artifact.c: `hack_artifacts`, `init_artifacts`, `artiname`, `found_artifact`, `find_artifact`, `arti_reflects`, `shade_glare`, `attacks`, `touch_artifact`, `arti_immune`, `bane_applies`, `spec_applies`, `spec_m2`, `spec_abon`, `spec_dbon`, `Mb_hit`, `artifact_hit`, `arti_speak`, `abil_to_adtyp`, `abil_to_spfx`, `what_gives`, `glow_color`, `glow_strength`, `glow_verb`, `Sting_effects`, `retouch_object`, `untouchable`, `retouch_equipment`, `count_surround_traps`, `mkot_trap_warn`; invent.c: `u_carried_gloves`; objnam.c: `the_unique_obj`; uhitm.c: `hmon_hitmon_msg_lightobj`, `nohandglow`; weapon.c: `special_dmgval`, `silver_sears`; artifact.c: `defends`, `defends_when_carried`, `protects`, `set_artifact_intrinsic`, `undiscovered_artifact`, and the rest of `discover_artifact`; mondata.c: `resists_blnd_by_arti`.

**Calls into other lanes:** `getrumor` (engine) (E1); `arti_invoke` (A2).

- [x] `artifact_hit` whole with each brand, bane, drain, beheading and Magicbane's staggering; `spec_abon`, `spec_dbon`, silver.
- [x] Touching: the blast, the refusal, `retouch_equipment` at each of C's calls. The warning glow of the elven blades and `context.warntype.obj`.
- [x] What an artifact gives while carried, worn or wielded, whole in `worn/artifact.rs` (`W_ART` too), in place of `HALF_PHYSICAL_ARTIFACT_IDS` and `invent_confers_half_physical_damage` (actions/equipment.rs, read in props.rs), `CARRIED_MAGM` (trap/field.rs) and `dragon_armor_defends` (monmove/resist.rs), whose scales go into `defends`. `luck.rs` is C's own code and stays.
- [x] Replay the card's scenes, each random number included.
- [x] `artifact_hit` is called inside `hmon_hitmon_weapon_melee` and replaces `artifact_of`, `ArtifactKind`, `resolve_artifact_damage`, `apply_vorpal_strike`, the `% 20` draw of `hero_lands_melee` and the `decap` argument of `land_hit`. Their Lean definitions, the theorem `vorpal_decapitation_fatal` and their proptests go with them; the wand part of `ArtifactsWands.lean` stays.
- [x] The count of `see_monsters` with its call of `Sting_effects`, made where C calls `see_monsters`, first of all in `moveloop_preamble` and `moveloop_core`.
- [x] The call of `nohandglow` brings the whole branch of `hmon_hitmon` with its `resist`.

### Task A2: #invoke (Opus, lane `arti`, after A1)

**Ports** artifact.c: `disp_artifact_discoveries`, `invoke_ok`, `doinvoke`, `nothing_special`, `invoke_taming`, `invoke_healing`, `invoke_energy_boost`, `invoke_untrap`, `invoke_charge_obj`, `invoke_create_portal`, `invoke_create_ammo`, `invoke_banish`, `invoke_fling_poison`, `invoke_storm_spell`, `invoke_blinding_ray`, `arti_invoke_cost_pw`, `arti_invoke_cost`, `arti_invoke`, `finesse_ahriman`, `artifact_has_invprop`; makemon.c: `summon_furies`; mplayer.c: `mplayer_talk`.

**Calls into other lanes:** none.

- [x] `#invoke` with each power, its cost and its wait; the crystal ball's artifact and the rest through the same way.
- [x] The furies, also from a helm of opposite alignment, and the talk of hostile player monsters in the endgame.
- [x] Replay the card's scenes, each random number included.

### Task D2: Scrolls, potions and genocide (Opus, lane `scrolls`)

**Ports** do_wear.c: `count_worn_stuff`, `any_worn_armor_ok`, `count_worn_armor`; mon.c: `kill_genocided_monsters`; potion.c: `ghost_from_bottle`, `peffect_hallucination`, `peffect_booze`, `peffect_enlightenment`, `peffect_see_invisible`, `peffect_paralysis`, `peffect_sleeping`, `peffect_sickness`, `peffect_confusion`, `peffect_blindness`, `peffect_healing`, `peffect_extra_healing`, `peffect_full_healing`, `peffect_gain_energy`, `mongrantswish`; read.c: `cap_spe`, `erode_obj_text`, `hawaiian_motif`, `hawaiian_design`, `read_ok`, `forget`, `maybe_tame`, `disintegrate_cursed_armor`, `seffect_destroy_armor`, `seffect_confuse_monster`, `seffect_scare_monster`, `seffect_create_monster`, `seffect_taming`, `seffect_amnesia`, `seffect_fire`, `do_class_genocide`, `do_genocide`; mon.c: `kill_eggs`; read.c: `seffect_enchant_armor` (a rewrite: `some_armor`, the confused reading, dragon scales that become mail, the vibration with its rn2(7)), `seffect_enchant_weapon` (the confused reading); wield.c: `chwepon`; insight.c: `num_genocides`, `num_extinct`, `num_gone`, `list_genocided`, `dogenocided`; polyself.c: `udeadinside`; potion.c: `peffect_speed` (the branch of wounded legs).

**Calls into other lanes:** none.

- [x] The scrolls and potions that are still short of C, blessed, cursed and confused.
- [x] Genocide by species and by class, reverse genocide, shapechangers and eggs of the dead kind; the hero who kills her own kind.
- [x] Replay the card's scenes, each random number included.
- [x] `endpages.rs` of the frontends calls the engine's `list_genocided`: no second count.
- [x] `create_particular` and its two helpers are debug mode's and stay with M8.

### Task D1: Detection and the crystal ball (Opus, lane `scrolls`, after D2)

**Ports** detect.c: `trapped_chest_at`, `trapped_door_at`, `o_in`, `o_material`, `check_map_spot`, `clear_stale_map`, `gold_detect`, `food_detect`, `object_detect`, `monster_detect`, `display_trap_map`, `trap_detect`, `furniture_detect`, `level_distance`, `use_crystal_ball`, `reveal_terrain_getglyph`, `reveal_terrain`; read.c: `seffect_gold_detection`, `seffect_food_detection`; zap.c: `get_mon_location`; detect.c: `map_monst`; cmd.c: `doterrain`.

**Calls into other lanes:** none.

- [x] Gold, food, objects, monsters, traps and furniture as C maps them, and what stays on the map after.
- [x] The crystal ball; `#terrain`.
- [x] Replay the card's scenes, each random number included.
- [x] C's `trap_description` calls `trapped_chest_at` and `trapped_door_at`, and they draw: both `trap_lookat` (the engine's `pager/terrain.rs`, the agent's `look.rs`) become one that takes `&mut`. `doidtrap` stays with M8.

**Gate 1:** the whole check, the review of wave 1, `feat/m7` pushed.

## Wave 2

### Task Y1: Repairs of meals, stored levels and slippery fingers (Opus, lane `food`)

**Ports** `glibr`.

The claims with their evidence and fixes are in `Y1-findings.md` beside the brief.

- [x] GR30-1: A meal left on the floor of another level starts anew when she comes back.
- [x] GR30-2: A negative ring of protection, eaten, does not take divine protection below 0.
- [x] GR30-3: A tin left half open on another level still gives its 200 nutrition.
- [x] GR30-4: The warning of food says nothing of green slime to a hero who turns into slime.
- [x] GR30-5: A first bite that chokes her reports hunger in the middle of the bite.
- [x] GR30-6: A corpse that made her ill loses the lines of the cockatrice and the floating eye.
- [x] GR30-7: The burn timer of a lit object is lost when the monster that carries it goes to another level. Look at every other timer of such a pack too (eggs, corpses, figurines).
- [x] `glibr`: slippery fingers drop her rings and her weapons, before `nh_timeout` in the turn, with the hand she uses.
- [x] A test each that fails on the old code.

### Task Y2: Repairs of artifacts, blows, digging and detection (Opus, lane `arti`)

**Ports** `hmon_hitmon_misc_obj`.

The claims with their evidence and fixes are in `Y2-findings.md` beside the brief.

- [x] GR30-8: The flood of a digging ray from a pit begins at the hero's pit, not at the one beside the liquid.
- [x] GR30-9: A polymorphed hero's missile takes her own level and race for the roll to hit.
- [x] GR30-10: A demon banished to level 0 of Gehennom never comes back.
- [x] GR30-11: Escape at the direction of an invoked Grimtooth or Sunsword costs a turn.
- [x] GR30-12: The Master Key of Thievery forgets that it always disarms as soon as a question is asked.
- [x] GR30-13: The Master Key stays charged when she changes her mind at a later question.
- [x] GR30-14: A kicked weapon trains the skill of the wielded one.
- [x] GR30-15: Blessed object detection sees the packs beyond the first monster with gold.
- [x] GR30-16: A blind hero who finds a secret door by magic does not get it on her map.
- [x] GR30-17: The question that names a scroll of gold detection is lost after the look at the traps.
- [x] `hmon_hitmon_misc_obj`: the damage of an object that is no weapon goes by its weight, and eggs break, hatch or petrify, thrown and in the hand.
- [x] The kick of a tree: the buzzing, the fruit and the bees (dokick.c `dokick`); the marker of M7b goes.
- [x] A test each that fails on the old code; a question goes on the same after save and load.

### Task F1: The choice of a character, the APIs, the terminal and the page (Sonnet, lane `surface`)

**Ports** none.

- [x] A new game asks for role, race, gender and alignment in both frontends and in both languages, offers only what C allows, and can leave any of them to chance.
- [x] `#invoke`, `#terrain`, genocide and the questions of a meal work in the terminal, on the page, in the Python environment and over MCP.
- [x] The rows of the handbook for food, artifacts and lamps say what the engine now does. (No row speaks of the engine: its tables are C's data, and remade they are the same.)
- [x] The fixed table of `select_character` (`crates/nethacked-tui/src/chargen.rs`) goes. `parse_character` (nethacked-agent) refuses what R1's `ok_role`, `ok_race`, `ok_gend` and `ok_align` refuse, and takes "random" for each field.
- [x] Both frontends draw what a detection or `#terrain` shows.

### Task Y3: Repairs of brands, banishing and the time of a question (Opus, lane `arti`)

**Ports** none.

The claims with their evidence and fixes are in `Y3-findings.md` beside the brief.

- [ ] GR31-1: A demon that the hero banished stays a pet by half.
- [ ] GR31-2: Fire Brand never lights what the struck monster carries.
- [ ] GR31-3: A tin opener wielded for a tin takes two moves.
- [ ] GR31-4: The storm of an invoked Fire Brand or Frost Brand takes two moves.
- [ ] GR31-5: Escape at the question of a crystal ball takes no move.
- [ ] Every other question that a tool, an artifact, a scroll or a meal opens takes C's time, once: a table in the report of each opener, the time in C and here.
- [ ] A test each that fails on the old code.

### Task Y4: Repairs of the choice of a character (Sonnet, lane `surface`)

**Ports** none.

The claims with their evidence and fixes are in `Y4-findings.md` beside the brief.

- [ ] GR31-6: A random character of the APIs starts the seed's stream again for its world.
- [ ] GR31-7: In the hall of heroes a key answers a question that is not shown.
- [ ] GR31-8: The capital letter of a race, a gender or an alignment does not pick it.
- [ ] The developer page offers the thirteen roles; the text that nothing calls, C's `role_selection_prolog` included, goes.
- [ ] A test each that fails on the old code.

### Task Z1: Cleanup (Sonnet, lane `sim`, after F1 and the repairs)

**Ports** none.

- [x] No code left without a caller; the README and `docs/` say what v0.15.0 has; the version is 0.15.0.
- [x] The wasm's size, the size of a save after 30 levels and the time of a bot's game, before and after, in the report.

**Gate 2:** exit rows, final review, PR into `main`; the owner releases v0.15.0.
