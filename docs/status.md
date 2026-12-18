# Status

**M5a — Living monsters, part 1** (v0.8.0) is in work. Updated: 2026-12-18.
Latest release: v0.7.0. Branch `feat/m5`.
Design: [m5a design](superpowers/specs/2026-12-13-m5a-monsters-design.md).
Plan: [m5a plan](superpowers/plans/2026-12-13-m5a-monsters.md).
Reports: `~/.cache/nethacked-m5a/reports/`. The board of M4 is in the git history (`4ac60813`).

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator |  | done |  | spec 8c48fd44, plan df60a085; review of the plan: 56 findings in four areas, 54 confirmed and worked in |
| T23–T25 | tools | Sonnet | done | 23994964 | `check-lane.sh`, the tools follow the milestone, `web-smoke.sh` |
| X0 → X1 → X2 | sim | Sonnet | done | 8545b214 | batch Seams |
| O5 | oracle | Sonnet | done | 0d3d2a9f | batch Oracle |
| X3 · O6 | oracle | Sonnet | done | a4cf9cf1 | the loader and replay of monster traces (817bd4b7); GR4-16 to GR4-25 closed |
| Gate 0 |  |  | done | 0d3d2a9f | tag `m5-gate-0`, `check-all.sh` 41 of 41; review: 34 findings (GR4) |
| S1 → N1 · W1 → W2 · C1 → C2 → C3 · G1 → G2 → G3 | sight, walk, create, gear | Opus | done | 9b97d2f3 | wave 1: Sight 1,876 C lines, Walk 2,091, Create 2,172, Gear 1,715; merged at gate 1 |
| Repair packs · loader | packs, loader | Sonnet | done | 03816321 | GR4-1 to GR4-6, pack format 2 (97459a17); GR4-26 to GR4-32, the audit of every applied field, the sex of a neuter species |
| F1 | main | Sonnet | done | db42de55 | the merges of gate 1, `find_mac`, `mintrapflags`, 23 stubs of wave 2, goldens, 20 parity rows |
| Gate 1 |  |  | done | 70d9f59b | tag `m5-gate-1`; `check-all.sh` green on db42de55; goldens: runs, logs and combat (sight, create, `find_mac`) |
| T1 → T2 · D1 → D2 · P1 → P2 · V1 → V2 | turn, death, pets, travel | Opus | done | 5512f17a | wave 2: Turn 1,877 C lines, Death 2,007, Pets 1,972, Travel 1,753; merged at gate 2 |
| Repair walk | walkfix | Opus | done | 43e2abba | F94: the kit's view was stale, not the port; merge at gate 2 |
| Review of gate 1 | orchestrator | Opus | done |  | 21 findings confirmed (sight 3, walk 4, create 3, gear 3, kit 8), 6 refuted: `~/.cache/nethacked-m5a/reports/GR1-gate1-review.json`; rows GR5-1 to GR5-21 of `findings.md`; GR5-5 is fixed, the rest are cards Q1 and Q2 |
| F2 | main | Sonnet, Opus | done | 838407ea | the merges and joins of gate 2 (Sonnet, stopped by the usage limit); an agent outside the plan took the tree overnight (F98), `8e10a501` took its changes back; the repair (Opus): 21 failing tests, the seams (`relobj` droppables, `grow_up`, `wary_dog`, `newcham` `mon_moving`), goldens deterministic and rebuilt |
| F97 speed | speed | Sonnet, free model | done | 6cfcaa60 | measured; `from_c_name` by a hash map and the neighbours without a `Vec` (opencode/hy4-flash-free): the round test 520 -> 202 ms; the view cache stays open |
| Gate 2 |  |  | done | df37d9cb | tag `m5-gate-2`; its review (Fable, 2026-12-18, read at 444b14e3, 10 agents, 75 dollars): 18 confirmed, two of them one defect, 1 refuted, none high: rows GR6-1 to GR6-17 of findings.md, for Q4 and Q5 |
| P3 | turn | Opus | done | 29d3bfa2 | 465 C lines; merged outside a gate (7f005c0e), rows 27, 59, 83 of `monsters-combat.md` applied |
| V3 | turn | Opus | done | 542fbb5e | 311 C lines, 1,221 Rust lines; merged outside a gate (ca187bfa); 14.78 dollars: [the row](pipeline-metrics.md#v3-the-first-card-run-this-way-2026-12-18) |
| A1 | turn | Opus | done | 450dda6b | 364 C lines, 669 Rust lines; merged with V3 (ca187bfa); 4.75 dollars, 126 requests per 1,000 Rust lines (V3: 231): [the row](pipeline-metrics.md#a1-the-first-card-on-the-map-of-k6-2026-12-18). Its `map:` lines do not fit the map file (F121) |
| A2 | agent | Sonnet | done | b611e132 | `C` names a monster from the API, `pettype`, staged monster states, the `I`, F90; merged (6a6e0b9b); 0.99 dollars, 53 requests. The naming goes past the action log (F119) |
| T3 · B1 | terminal, browser | Sonnet | done | 2e0cc688 | a pet in inverse, a mimic as its disguise, the pet picker of both frontends; merged (84e3f549); 0.51 and 1.13 dollars. The page flow tests are outside `check-all.sh` (F123); a disguise of an unidentified kind (F122) |
| Z1 | sim | Sonnet | done | c172b671 | merged outside a gate (ab1b0352); `pick_nasty` stays a stub until Q2; T19 stays open (`is_dark_at` is read by `nethacked-agent/src/arena.rs`) |
| U1 | tools | Sonnet | done | 98c0dcee | a new version of NetHack: one place for the version, `upstream_diff.py`, the kit's patch |
| K1 · K2 · K3 | guard, metrics, integrate | Sonnet | done | fafc6ef0 | guards: weakened tests, pushes of red heads and of tags, F98 (ec40b13a); tokens, cache rewrites, idle by cause, `gate_metrics.py` (c57cedc7); `trial_merge.sh`, the tests of stubs, rows from two reports |
| K5 | metrics | Sonnet | done | e7ab1135 | what a card costs: dollars per agent and per 1,000 C lines, each message once across sessions; agent types `porter`, `worker`, `chore` and the 250,000-token window (06e31ab0) |
| K6 | tools | Sonnet | done | bac7f102 | the map prints every callee of the C body, the C callers and candidates by name; the report has a `map:` line; merged (7df9a59e). Of the 179 Rust names V3 searched for, the map of its seven functions now holds 57 (26 before) |
| K4 | sim | Sonnet | done | 2f9a5c58 | the engine's tests are one binary `tests/all` (141 files, 3,084 tests, as before): a rebuild 12.4 s -> 3.1 s, `target/debug` 3.0 -> 0.86 GB, the workspace's tests 537 -> 241 s; a new file needs its `mod` line (F131, Q4) |
| Q1 | oracle | Sonnet | done | 4ff312b8 | the kit after the gate 1 review: F107 and eight GR5 rows closed, three scenes and `death-vampire` recorded again; merged (5208533a); 3.88 dollars. The three scenes replay 0, 0 and 1 calls until M5b and M6 |
| Q2 | turn | Opus | done | 834b5045 | the engine after the gate 1 review: twelve GR5 rows and `pick_nasty` (F103); merged (29dacd2f); 7.70 dollars. GR5-9 has no test |
| Q3 | oracle | Sonnet | done | 485354b2 | what the repairs left: the loader replaces a monster's whole line (F128), the plural verb by the flag (F129), the page flow tests are the last step of `check-all.sh` (F123); merged (136c3619); 0.76 dollars. A skip for a missing tool still stamps (F130) |
| Q4 | turn | Sonnet | done | 30ca5f29 | the checks after the gate 2 and 3 reviews: a stop fails the turn replay (757 commands, 4,235 draws), `STOPS` name kind, word and owner, `u_collide_m`, F131, row 31 partial; new F133 (potions, no milestone), F134 (Q5) |
| Q5 | turn | Opus | done | f70bc762 | the engine after the gate 2 and 3 reviews: GR6-2 to GR6-13, the engine's parts of GR6-15 and GR7-8, F134 closed; turn replay 757 → 874 commands, pet-wraith whole; 6 stops left for M5b (F137); the kit's timers and floor order F135, `G_NOCORPSE` readers F136 |
| Q6 | tools | Sonnet | done | 003891a8 | the guards after the gate 3 review: GR7-7, GR7-9, GR7-10 closed; the new guard passes K4's move |
| Q7 | agent | Sonnet | done | a473bafb | the screen after the gate 3 review: GR7-1 to GR7-5 closed; the mimic's corpse species and the fake object are F132 (M5b) |
| Gate 3 |  |  | done | 9d7a2c9b | tag `m5-gate-3`; check-all 45 steps, 3,087 tests; CI 50322991491; goldens moved by P3 and V3 only; 6 stubs (M5b 5, M6 1); its review (Opus 5.5 at 444b14e3, 6 agents, 26.25 dollars; the first run on Fable stopped on the limit, 7.78): 10 confirmed, two high, 3 refuted: rows GR7-1 to GR7-10, for Q4 to Q7; P3, V3, Z1 and Q2 gave none |
| R | orchestrator | Opus | done |  | review of the whole branch at 04d72cd1 (Opus 5.5, 8 agents, 30.17 dollars; a first run lost to a network outage, 4.00): 18 confirmed, one high, 5 refuted: rows GR8-1 to GR8-18, for Q8 to Q11; GR8-13, 15, 16 fixed in the docs |
| Q8 | turn | Opus | done | 66842d1b | the engine after R: a worn mask no slot gives (GR8-1), the growl's last line (GR8-2) |
| Q9 | agent | Opus | done | 8ca13f18 | mimics after R: shown only when seen, remembered as the disguise, the altar's alignment, the observed fake object, `meverseen` (GR8-4, 7, 8, 9, 14) |
| Q10 | tools | Sonnet | done | a5b42860 | the guards after R: a lost `#[test]`, a false `cfg` on a `mod` line, an assert parked in dead code (GR8-3, 5, 6) |
| Q11 | browser | Sonnet | done | bd60a366 | the exit rows checked one by one (GR8-10 to 12), a hidden mimic in the observation (GR8-17), the pet under hallucination (GR8-18), both frontends headless with a pet, a door and a sleeper |
| Release | orchestrator |  | next |  | Q8 to Q11 merged (515eb579), GR8 closed but GR8-10; then the pull request to `main` and v0.8.0 |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

- The six calls of the [design](superpowers/specs/2026-12-13-m5a-monsters-design.md#calls-made-in-this-design) stand until the owner overrules one.
- GR8-10: 30 of the 36 exit rows are 🟡; most list only work of later milestones. After Q11, record them as moved on (as M4 did) or keep working toward ✅.
