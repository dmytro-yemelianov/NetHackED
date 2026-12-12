# Status

**M3 — Equipment** is done (v0.6.0). Updated: 2026-12-12.
Latest release: v0.6.0. Branch `feat/m3`; next `feat/m4`.
Design: [m3 design](superpowers/specs/2026-12-11-m3-equipment-design.md).
Plan: [m3 plan](superpowers/plans/2026-12-11-m3-equipment.md).
Reports: `~/.cache/nethacked-m3/reports/`.

| Slice | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | | spec and plan reviewed (103 confirmed, fixed in e2eeb62); owner decisions 6940394; worktrees |
| X0 | sim | Opus | done | f365f55 | extraction, actions, seams; 1680/0; goldens unchanged; engine has 9 of 13 roles |
| X1 | sim | Opus | done | cef4f66 | C kits, gold and worn/wielded items for 9 roles; all goldens moved (revert restores 16 values); 14 sim fixtures recompute AC (review) |
| S1 | sim | Opus | done | f60b80e | C's `u.uprops` and the youprop.h predicates; property timeouts; goldens moved (Monk Fast, Valkyrie cold res from XL1; revert restores 16) |
| A0 | agent | Opus | done | 8574716 | C keys for x, X, t, A, #enhance, see-worn; ring-hand question; `w -`/`Q -`; 1685/0; goldens unchanged; no count in item answers yet (A2) |
| O2 | oracle | Opus | done | 0ddee25 | 21 traces; `#enhance` trace stops at the menu (driver cannot pick a row) → O2b |
| O2b | oracle | Opus | done | 31f7548 | driver picks menu rows; `enhance` trace reaches "You are now more skilled in spear."; other 48 traces unchanged |
| T-C | clusters | Opus (should have been Sonnet) | done | c7cc3a8 | 1,437 unported fns in 317 clusters (481 unassigned); M3 cards miss 100 tied fns (e.g. `Armor_off`, `take_off`, `setuwep`): input to the Gate 0 card re-check |
| T-S | skeleton | Opus (should have been Sonnet) | done | 75998b3 | skeleton fixes ~half of a port's lines; 20 C divergences in 8 old ports (7 live), logged in findings.md; now a worker rule |
| T-M | skeleton | Opus → Sonnet | done | | C→Rust expression map: skeletons emit engine Rust instead of `todo!` where every atom maps; measured; f425884 (Sonnet restart): 1183 map entries, `todo!` 4241→3408 on the 120-fn sample, 62/63 matches on 8 hand ports, 1 port bug (F46) |
| B1 | fixes | Opus | done | f97281d | `peace_minded` Erinys and minion steps as C; bestiary-combat goldens moved (3 roles, cause proven by revert); `u.ualign.abuse` untracked (F24) |
| Gate 0 | | | done | | merged · Cw · pushed · CI · next-wave cards re-checked |
| S2 | sim | Opus | done | d90ee76 | C's `worn[]` with `setworn`, `find_ac`, `magic_negation`; Death's touch and free action; two traces replay; combat goldens moved (poison text, Death's touch; proven) |
| S3 | sim | Opus | done | | wear and take off armor; batch Wear (S3→S4); 2adc7b4 |
| S4 | sim | Opus | done | | rings, amulets, eyewear; batch Wear; a416e45 |
| K1 | weapons | Opus | done | 3231c5e | C skills over the real pack, practice, `#enhance` in the engine, `hitval`/`dmgval`; `enhance` trace replays; goldens moved (bare hands, blessed vs undead, two-hander dice; revert restores 16) |
| K2 | weapons | Opus | done | | wielding; batch Weapons (K2→K3), after S2; cf7dedf |
| A1 | agent | Opus | done | | wear, put on, take off all, see-worn; batch Commands (A1→A2), after gate 1; 5388c21 |
| T1 | terminal | Sonnet | done | | wear and put on; after A1; ea155ad |
| W1 | browser | Sonnet | done | | wear and put on; after A1; f0429f1 |
| Gate 1 | | | done | | merged · Cw · pushed · CI · next-wave cards re-checked; 4a6e376, 269ec9e, 8722cbb |
| S5 | effects | Opus | done | | property effects; batch Effects (S5→S6), parallel to Wear; 55ac7fe |
| S6 | effects | Opus | done | | encumbrance; batch Effects; adeb62a |
| K3 | weapons | Opus | done | | throwing and firing; batch Weapons; 726cd9f, 2f5590e |
| A2 | agent | Opus | done | | #enhance, throw, fire, questions; batch Commands; 91dd12c, 0723d37 |
| T2 | terminal | Sonnet | done | | weapons; after A2; 347fb07 |
| W2 | browser | Sonnet | done | | weapons; after A2; 8b01091 (amended) |
| Gate 2 | | | done | | merged · Cw · pushed · CI; 08df445, 94dad66; check-all 23/23 in 217 s |
| R | | Fable, Opus | done | | Workflow review wf_e2b3dabf-27d: 36 confirmed (34 unique), 0 refuted; repairs merged (browser 1fe2aae, 9d0a51b; terminal d8a5a46..dce2504; weapons 39e5a33..62707c2; agent 9f540b2..65ef3c9; sim 8a34e8e..76f506f; throw count, fire refill, doffing names 165ea4d..2fd75fc; A continues disrobing 2b6585f); full check-all 24/24 at fe4c358; exit rows re-verified fe86a6b, abf4570 |
| V | orchestrator | | todo | | release v0.6.0 |

## M2 exit after the closeout

"Status: hunger" is ✅. The other 10 exit rows stay 🟡; each part they still
miss belongs to a later milestone, listed in the spec's
[Exit after the closeout](superpowers/specs/2026-12-10-m2-progression-endings-design.md#exit-after-the-closeout-2026-12-11).

## Open, for later milestones

- `#enhance` in the terminal calls `enhance_skill` on `world_mut()`: needs an
  enhance command in the agent API, then the TUI modal goes. [M3]
- `w -` and `Q -` do nothing: need `ActionAst` variants to unwield and to empty
  the quiver. [M3]

## Waiting on the owner

Nothing. Owner decisions for M3 are in the spec (2026-12-11).
