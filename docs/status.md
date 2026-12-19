# Status

**M5b — Living monsters, part 2** (v0.9.0): gate 0 passed (`m5b-gate-0`); wave 1 running; the gate 0 review done (27 findings), repairs S1–S3. Updated: 2026-12-19.
Latest release: [v0.8.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.8.0) (M5a, [PR #34](https://github.com/dmytro-yemelianov/NetHackED/pull/34), merge `c507629d`). Branch `feat/m5b` from `main`.
The board of M5a is in the git history (`37c12c5a`); its reports are in `~/.cache/nethacked-m5a/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| Release v0.8.0 | orchestrator | Opus | done | c507629d | 6 exit rows ✅, 30 moved on (owner, 2026-12-18); `check-all.sh` 45 steps, 3,116 tests; CI green on #34 after F142; tag `v0.8.0`; the site serves build `c507629d` |
| P | orchestrator | Opus | done |  | [design](superpowers/specs/2026-12-19-m5b-attacks-design.md) and [plan](superpowers/plans/2026-12-19-m5b-attacks.md) on Opus (owner, 2026-12-18); 18,521 C lines over the **Ports** lines (wave 0: 284; wave 1: 9,960 in five lanes; wave 2: 8,277), up from 14,914 by the ray, erosion, explosions, afflictions and long worms; the nine design calls agreed by the owner (2026-12-19) |
| P review | orchestrator | Opus | done |  | find-then-refute Workflow `wf_9abbe6ed-56c` (four finders, four refuters): 68 findings, 57 confirmed, 10 partly, 1 refuted; all fixed in the plan and the design. New: card H0 (shared helpers, Opus, after X1), the calls of wave 2 written by X1, design calls 10–14 for the owner |
| Prep | orchestrator | Opus | done |  | worktrees `sim`, `oracle`, `tools`, `agent` from `d1f186e9`, each with its `NetHack-5.0.0` link; briefs in `~/.cache/nethacked-m5b/briefs/`. This session's profile has no guard hooks; the miwaniza profile's are left to K0's handoff |
| K0 | tools | Sonnet | done | 8ce3bb4a | guards in the repo; `check-lane.sh` 45 PASS, 1 FAIL (`test_call_clusters.py`, a trunk defect of the plan commit, fixed on `feat/m5b`); the report names the miwaniza profile's two `PreToolUse` entries and scripts as removable |
| Z0 | agent | Sonnet | done | fc6119fe | F139: the screen takes door and object disguises from `disguise_glyph`; `check-lane.sh` PASS (24 steps). Gap: a mimic posing as a monster is still drawn by the screen (`disguise_glyph` gives `None`, memory.rs:106) |
| X0 → X1 | sim | Sonnet | done | 07233426, 9d18787f | tables from C; `SimulationWorld.attack`, worms, 143 stubs and the wave-2 calls; `check-lane.sh` 42 PASS, 3 FAIL: the trunk test (fixed), `hero.md:24` cites the split `mhitu_effects.rs`, `logic-index.json` stale; both mended at the gate. Gaps: `cuss` without `!rn2(5)` (Y1); demon whisper at thin air (monmove.c:803-818); `cutworm` on `damage > 0`, not `mhp != oldhp` (uhitm.c:636-642) |
| H0 | sim | Opus | done | 0436af10, 55dc2318, 273c0626 | twelve shared helpers; row 56 stays 🟡. It found C globals X1 left out (`hitmsg_mid`, `hitmsg_prev`, `vis`, ...): new card X3, then H0's " again" and `vis` |
| X3 | sim | Sonnet | done | 53ae6a36 | 21 fields on `AttackGlobals` (the 18 of the card, plus `bhitpos`, `thrownobj`, `kickedobj`); H0 now wires " again" and `vis` |
| O7 | oracle | Sonnet | done | c04096c0 | the kit records attacks: 27 `@calls`, `table mhitm` (468 cases), 41 wave-1 traces; `check-lane.sh` 44 PASS, 1 FAIL (the trunk defect fixed in `dda10df1`). Gaps: `hit-tlpt` not recorded (wizard-mode prompt); no cancelled attacker in `mhitm`; the loader ignores `wtail`, `timers`, `level floor` until X2 |
| X2 | oracle | Sonnet | done | 6ae6eb63, 99d96a6b | the loader reads O7's fields and the 468 `mhitm` rows (`load_mhitm_table`, `replay_mhitm`); two test excuses widened (a minion's `emin` for C1, a worm's `wormno` after `newcham` for L1); `check-lane.sh` 41 PASS; besides the known three, `find-name-tests` took a trace field for a name in `compare_hero` (renamed, `99d96a6b`) |
| Gate 0 | orchestrator | Opus | done | 037fdaaa | lanes merged (`2367208d`, `d16ca310`, `96c1d9ac`, `f3834ea8`); goldens unmoved; `check-all.sh` 46 steps green; CI green; tag `m5b-gate-0` (local); rows applied (row 56 of monsters-combat); findings F143–F149 and oracle limits O5–O7; F139 closed (Z0); `apply_rows.py` now ends a section at `rows: none` (`df115a91`); the H1 and H2 cards carry X3's and H0's handoff |
| GR0 | review | Opus | done |  | `wf_28a994dd-f8b` on `main..037fdaaa`: 28 findings, 27 confirmed (GR9-1 to GR9-27), 1 refuted; two high (an undirected `castmu` stub casts every turn, GR9-1; `parse_rows` drops state deltas, GR9-14). Routed: H1 (GR9-8, -11, -12), R1 (-10), M1 (-3, thrown half) sent to the running lanes; L1, Y1, U1 by findings.md; repairs S1, S2, S3 (plan `87262811`); 8 agents, 21.24 $, 455 requests: 0.79 $ a confirmed finding |
| S1 | sim | Opus | done | d85c4d85 | GR9-1, -2, -5, -7, -13 fixed: an undirected `castmu` casts nothing (the demilich and Archon test fails on the old code), `m_move` bypassed after a cast, `mon_moving` set around the monsters' loop, `corpsenm_digested` is `Option`, the `monstseesu` test can fail; no golden moved; merged `cfb34bc9` |
| S2 | oracle | Sonnet | done | 531dd6bb, 0e108f7c | GR9-14 to -22 fixed: mhitm rows start from the earlier rows' changes, the adapter gets the whole `ret` line, timers compared in O7's 39 traces, the hero is actor 0; `worm-cut` cuts (long sword), `hit-drli` drains (a wraith against a level-8 hero), `mm-*` reach `mdamagem` (ring of conflict), `erode_obj` and `destroy_items` recorded in hit-*, ray-*, boom-*, text arguments quoted; `check-lane.sh` 46 PASS. Gaps: F150 (a cloak row), F151 (the timers rule per thread) |
| S3 | tools | Sonnet | done | 2c287936 | GR9-23 to -27 fixed: `--main` briefs carry their own rule (Cw edits the parity tables and findings), the kill-by-name guard denies the listed idioms and lets a quoted grep or a here-document name the words, two tests that can fail; `check-lane.sh` 41 PASS; merged early (`cecace45`) so the repo's guard is the new one |
| H1 → H2 | hit | Opus | done | 15acbbb2 | `mattacku`, `mattackm` and their callers (2,030 C lines); merged; rows and findings of wave 1 in `4d62ea99` |
| D1 → D2 | damage | Opus | done | 0bf53cc7 | elements, erosion, bodies and afflictions (2,081 C lines); merged; `burnarmor` left as X1's stub (signature), ported by I1 |
| G1 → G2 | grab | Opus | done | bfbd5bd0 | theft, seduction and the other touches (2,080 C lines); merged |
| R1 → R2 | ray | Opus | done | 955aa519 | the ray, the breath and explosions (1,985 C lines); merged |
| M1 | throw | Opus | done | fea39a64, b7be1f68 | 24 functions of mthrowu.c, `hurtle`, `mhitm_knockback`: every replay agrees (`m_throw` 22, `thitu` 22, knockback 121); rows 75, 76 🟡 until H1's `mattacku` calls `thrwmu` and `spitmu`; 7 goldens moved by the hero's knockback (proven); check-lane failed on 3 quick checks, fixed; merged `4394a0f8`; 16.56 $ for the port |
| Rows of wave 1 | orchestrator | Opus | done | 4d62ea99 | findings F152–F169, test gaps T21–T24; parity 134 ✅ / 242 🟡 / 165 ❌ / 2 ❔ |
| I1 | integ | Opus | done | 869f3bd8 | the 14 failing replays of the merged wave 1 fixed to C; `burnarmor` as C (trap.c:88); `poisoned` with C's arguments; one `on_fire`, `gender`, `mon_to_stone`; goldens moved (logs 8, combat 3, each proven); `test_monster_lich_summon_and_curse` ignored, owner C1; check-lane: static table, 5 parity references and the logic index, a worker fixes them |
| O8 | oracle | Sonnet | done | 4463c267 | the kit records wave 2: 33 of 34 scenes (`demon-minion` cannot be staged in C), `demon-summon` holds 19 `msummon`; `oraclestate.h` printed `emin` twice; coverage.tsv 833 functions |
| X4 | tools | Sonnet | done | 83c8af20 | `angel_cuss` (14) and `demon_cuss` (27) of `dat/quest.lua` as data; CI checks out `dat/` (`8c5ae4bc`) |
| Cards of wave 2 | orchestrator | Opus | done | e5b7ccc5, 16a680f6, 70012428, e55e5668 | nine cards in full; review `wf_83bf7c17-2ac` (72 findings, 71 confirmed or partly, 1 refuted) applied; new card X5 (the seams of wave 2); Y1 and L1 two batches of lane `wizard`; `brief.py` inlines the wave's preamble (`34283bc5`) |
| F1 | main | Sonnet | done | 3deec5a5, cf0dbcb4, 21436ded | the old attack model out (`hero_ad_effect`, `monster_ranged_breath`); `m5b_gate1.rs` replays every attack and theft call of the wave 1 traces; F44, T21, T22 fixed. Its gaps got owners (26355c30): the flight in `known_hitum` L1, `u.ux0`/`URETREATING` Q1, nine ignored tests Z1, F150/F151 F2 |
| X5 | main | Sonnet | done | 56be553b | `off_map`, `mon_currwep`, `known_hitum`'s `mhit`, stubs `make_blinded`/`make_confused`, `WIZAPP` from C, `no_of_wizards` loaded and compared |
| Gate 1 | orchestrator | Opus | done | 48acf09d | `check-all.sh` green, CI 50490644522 green, tag `m5b-gate-1`; metrics in `docs/pipeline-metrics.md`; review `wf_3d450df4-8ca`: 6 findings, all confirmed (GR10-1 to GR10-6), routed to S4, S5 and E1; a second round of seven narrow finders (`wf_47a0a96c-0f3`) died on the weekly limit and runs again after 2026-12-25 |
| E1 | engulf | Opus | paused |  | from `m5b-gate-1`; paused at the weekly limit of Opus (2026-12-19), resumed by SendMessage after 2026-12-25; the uncommitted work is kept in `refs/wip/m5b-engulf`; told the C facts of GR10-6 |
| U1 → U2 | muse | Opus | paused |  | from `m5b-gate-1`; paused at the weekly limit of Opus (2026-12-19), resumed by SendMessage after 2026-12-25; the uncommitted work is kept in `refs/wip/m5b-muse` |
| U3 → W1 | misc | Opus | paused |  | from `m5b-gate-1`; paused at the weekly limit of Opus (2026-12-19), resumed by SendMessage after 2026-12-25; the uncommitted work is kept in `refs/wip/m5b-misc` |
| C1 → C2 | cast | Opus | paused |  | from `m5b-gate-1`; paused at the weekly limit of Opus (2026-12-19), resumed by SendMessage after 2026-12-25; the uncommitted work is kept in `refs/wip/m5b-cast` |
| Y1 | wizard | Opus | paused |  | from `m5b-gate-1`; paused at the weekly limit of Opus (2026-12-19), resumed by SendMessage after 2026-12-25; the uncommitted work is kept in `refs/wip/m5b-wizard`; L1 after Y1's commit, a new agent |
| S4 | sim | Opus | waits |  | GR10-1 to GR10-3, from `m5b-gate-1` after 2026-12-25 |
| S5 | oracle | Sonnet | running |  | GR10-4, GR10-5, F150, F151, from `m5b-gate-1` |

## Carried into M5b

- Open findings that name M5b, each routed to its card in the last cell of its row of [findings.md](findings.md): F17, F43, F44, F49, F78, F83, F95, F99, F100, F102, F105, F106, F110, F132, F135, F136, F137 (six stops of the turn replay), F138, F139 (closed by Z0), F140; and from wave 0, F143–F149.
- The guard hooks, the CI step for `test_gate_metrics.py` and the guard of `m5b-gate-*` tags are in the repo since K0; the miwaniza profile's two `PreToolUse` entries are now redundant (K0's report), left for the owner to remove.
- The leftovers of M5a are cleared (2026-12-19): its worktrees and `lane/*` branches are gone; the local tags `m5-gate-0` to `m5-gate-3` are kept, not pushed.

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

Nothing. The owner left the open calls to the orchestrator (2026-12-19): design calls 10–14 stand; the miwaniza profile's guard hooks stay as they are until K0's handoff names what to remove.
