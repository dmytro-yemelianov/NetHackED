# Status

**M4 — Identification** is done (v0.7.0). Updated: 2026-12-13.
Latest release: v0.7.0. Branch `feat/m4`; next `feat/m5`.
Design: [m4 design](superpowers/specs/2026-12-11-m4-identification-design.md).
Plan: [m4 plan](superpowers/plans/2026-12-11-m4-identification.md).
Reports: `~/.cache/nethacked-m4/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done |  | feat/m4 cut (e7c84d6); plan reviewed (50 confirmed, revised 32f866b); owner answers A–D bb82876; worktrees |
| T-P | tools | Sonnet | done | 434f8b2 | Ports line read by engine_map --card/--size; M4 lanes in call_clusters; check-all 24/24; merged; re-measure: I2 is 587 C lines (plan 317: u_init_role/u_init_race), Ident 930, under 1,800 |
| X0 | sim | Sonnet | done | afc7d1c | objclass rows, object tables, grammar word lists (`grammar.toml`, `object_tables.toml`); goldens unchanged |
| X1 | sim | Sonnet | done | 12ce338 | `ObjState`, per-game `ObjClasses` and accessors, 7 new actions (answer `not_yet`), wave 1 stubs; 3 `split:` commits; `oinit` once at the top of `unpack_or_generate_level`; goldens unchanged; T15, T16 |
| O4 | oracle | Sonnet | done | 9e04b95 | 19 traces (startup ×5, mksobj/mkobj/mkbox, names, discover, stacks, wish-forms 56 wishes, identify-scroll) + grammar 4,944 cases; per-scenario @cap; goldens unchanged; kit gap T14, oddities O3/O4 |
| T14 | oracle | Sonnet | done | 232c48f | kit logs `end_menu` prompts as `ask <prompt>`; 10 menu traces re-recorded, others byte-identical; the commit also carried a re-recorded `die-jackal-dywypi` (the agent restored the old one only in its worktree), which broke `ending_api` and CI on 255cc76 and 5d05947: the old trace is restored on feat/m4 |
| X0b | sim | Sonnet | done | 1210d37 | `object_tables::GROWNUPS`, 67 rows in C order; only red test is the T14 trace; the Mkobj agent fills G1's seam with it after its report, before gate 1 |
| X1b | sim | Sonnet | done | fe4f101 | GR0 repair: `pmnames` and shirt/apron text tables, `Adjust` count, `CallFloor` position, wand of nothing readers, ObjIdx docs, expression map (R1–R3, R7–R10); check-all green, no golden moved |
| X1c | sim | Sonnet | done | daa3ef3 | `obj.lamplit`: lamps and candles were born lit (Mkobj report, gap 1) |
| O4b | oracle | Sonnet | done | 78eacd0 | GR0 repair: complete pack lines, more `makesingular` rows, wish probe, last step mark, `NETHACK_SRC` (R11–R15); check-all green |
| T-Pb | tools | Sonnet | done | eb801d8 | `call_clusters` reads Ports lines (slice cap 8 / 489), per-plan exclusions, page text derived, spec cluster table rewritten (9 M4 clusters, 3,627 lines), T15; merged |
| Gate 0 | | | done | aec16e9 | merged bdca4a7, e5b6fe0 · regen · goldens unchanged · check-all 24/24 (372 s) · no rows · CI 48949063758 green · tag m4-gate-0 · review GR0: 21 confirmed, 4 refuted, repairs running |
| A0 | agent | Sonnet | done | 38d6c4f | 6 commands on C's keys (answer `not_yet` until A1/A2), 7 step actions in MCP/JSON-RPC/GraphQL/wasm, `stage` knowledge keys, `L` language, `O` turn counter; goldens unchanged; its only red test is the T14 trace, fixed on feat/m4; A27 |
| I1 | ident | Opus | done | cada732 | batch Ident (I1→I2→I3); shuffled appearances |
| I2 | ident | Opus | done | 09bb956 | batch Ident; discoveries, starting knowledge, identify |
| I3 | ident | Opus | done | 2de8ae2 | batch Ident; identification by use |
| N1 | names | Opus | done | 8bfa163 | batch Names (N1→N2); xname |
| N2 | names | Opus | done | b5b9f55 | batch Names; doname, garment names, old copies; check-all 23/24 (the base failure); closing its seams on merged Forms and X1b |
| E1 | grammar | Opus | done | 187dffa | batch Grammar (E1→E2); articles and verbs |
| E2 | grammar | Opus | done | 93a94e2 | batch Grammar; plurals and singulars |
| N3 | grammar | Opus | done | c7b89ca | batch Forms (N3→E3); after Grammar and N1's commit; check-all green |
| E3 | grammar | Opus | done | 77ac05c | batch Forms; object forms |
| G1 | mkobj | Opus | done | a3321f8 | batch Mkobj (G1→G2→G3); mksobj |
| G2 | mkobj | Opus | done | bf73b29 | batch Mkobj; mkobj, containers |
| G3 | mkobj | Opus | done | b7ee662 | batch Mkobj; kit and room loot (closes F25, F26); fills the `grownups` seam next |
| Gate 1 |  |  | done | e895c61 | tag `m4-gate-1` · check-all 28/28 (2,067 tests) · CI green · goldens: all 16 moved, causes proven (I1, G3, N2) · Cw ada2628 · review GR1: 26 confirmed, 0 refuted |
| GR1-a | ident | Opus | done | 5088a84 | batch Repair; reading, potions, recharge, blindness; no line shows an unknown type's true name (GR1-5 to 12) |
| GR1-b | grammar | Opus | done | ab9a495 | batch Repair; fixed-place objects with `init`, `level_difficulty`, artifact age, glob and artifact names (GR1-2, 3, 15 to 19) |
| GR1-c | agent | Sonnet | done | 09bc7fe | look and farlook by the look, one line per throw, API texts, test gaps (GR1-1, 4, 13, 14, 21 to 26) |
| F1 | main | Sonnet | done | 3e2939c | gate 1 joins, 13 test files, `m4_gate1.rs`; found two engine defects (next two rows) |
| F1-a | sim | Sonnet | done | b5c8ac8 | the arena keeps its free slots across a save |
| F1-b | ident | Opus | done | 7dad1cb | batch Repair; `exerper` status checks, the fumble boots, the drop line by `doname` |
| P2 |  | orchestrator | done |  | wave 2 tasks: X2, A4 and ten Opus cards (72 C functions, 5,507 lines); review next, corrected at gate 1 |
| X2 | sim | Sonnet | done | 389a718 | seams for wave 2; started before gate 1 closed (needs only merged code) |
| F2 | names | Sonnet | done | 6082246 | callers that observe; started before gate 1 closed |
| T-Pc | tools | Sonnet | done | 9f14399 | `lane_collisions.py`, `apply_rows.py`, idle time and Bash edits in the metrics |
| A4 | agent | Sonnet | done | f523fd1 | pending-question wiring in every frontend, after X2's commit |
| O5 | oracle | Sonnet | done | e7b4bb4 | F66, F67 and F69 reproduced in C 5.0 and unchanged upstream; three reports drafted, none sent |
| X3 | sim | Sonnet | done | 22483a2 | batch Creation sites; after X2 |
| X4 | sim | Sonnet | done | 28398f1 | F72: a pile, a container and the `#` letters are listed newest first; two logged runs moved, cause shown |
| K1 | stacks | Opus | done | 906a77a | batch Stacks (K1→K2→K3); after X2 |
| K2 | stacks | Opus | done | 0698a86 | batch Stacks |
| K3 | stacks | Opus | done | 1f4eeee | batch Stacks |
| Q1 | wish | Opus | done | 96f4110 | batch Wish; after X2 |
| Q2 | wish | Opus | done | 5f9af70 | batch Wish 2; after Wish and K1's commit |
| D1 | ident | Opus | done | 0f4163c | the four discoveries lists |
| D2 | ident | Opus | done | a03b102 | calling types, naming objects, `trycall` as a question; merged with K3: a pick up goes on after the question |
| O6 | oracle | Sonnet | done | ba7ca2f | F71 and F73 reproduced in C 5.0; drafts for the owner |
| D3 | ident | Opus | done | d0a6cb6 | batch Lists; the scroll of identify asks, altars flash, unicorns judge gems; 3 new traces replayed; goldens unchanged |
| V1 | invent | Opus | done | c226e6d | batch Invent (V1→V2); after K1's commit |
| V2 | invent | Opus | done | a3ce24f | batch Invent |
| GR2-a | wish | Opus | done | 0165acb | batch Repair; GR2-1, 2, 3, 4, 12 and four neighbours; `enexto_core` ready for M5; 4 new traces |
| GR2-b | stacks | Opus | done | 55a1972 | batch Repair; GR2-5 to 11, 13; all gold is in the purse; a gold golem leaves its gold |
| GR2-c | grammar | Opus | done | 264c2e2 | batch Repair; GR2-14 to 17; `see_nearby_objects`, `object_from_map` |
| GR2-d | mkobj | Opus | done | 0a9e93e | batch Repair; GR2-18 to 24; `canseemon` and `canspotmon`, "It" for an unseen monster |
| GR2-e | names | Sonnet | done | 277329b | clients; GR2-25 to 31; a discoveries row carries its place in `disco[]` |
| Gate 2 |  |  | done | 8220af5 | tag `m4-gate-2` · check-all 31/31 (2,341 tests) · goldens: logged runs 1, 2 (X4) and 3 (K3) moved, causes proven · rows applied · review GR2: 31 confirmed (1 high), 1 refuted; five repairs run |
| P3 |  | orchestrator | done |  | wave 3 tasks in the plan; GR2 corrects them |
| A1 | agent | Opus | done | a74356b | `C`, `#name`, `\`, the backtick, `I`; the trace `naming` replayed through the commands |
| A2 | agent | Opus | done | ff85fa9 | the menus of `,`, counts for `d`, `#adjust`; `query_category` and `query_objlist` for every menu |
| A3 | names | Sonnet | done | 0741281 | every client shows the engine's names; the discoveries rows carry `ObjIdx`; new MCP, JSON-RPC, GraphQL and wasm reads |
| T1 | terminal | Sonnet | done | 2c3710e, 1264e31 | `menus/window.rs` (C `process_menu_window`), the lists in the terminal |
| W1 | browser | Sonnet | done | 6254198 | the lists in the browser, touch controls on a phone |
| T21 | terminal | Sonnet | done | cc3abce3 | a closed terminal saves the game (F76); `input.rs` reads the keys itself |
| A5 | agent | Opus | done | bf8aa05, 494fedf, d5de611 | the purse in the commands, farlook by `look_at_object`; GR3-1, 2, 3, 8 |
| Y1 | stacks | Sonnet | done | 4533a0d | 237 looks and 14 Japanese names in Ukrainian; a test keeps every look and name with a word; 17 doubtful words in the report for the owner |
| Z1 | sim | Sonnet | done | afc1c79..53353f4 | the old generator, the leftovers, one home for each C constant (`c_defines.rs`) |
| T16 | tools | Sonnet | done | 9b80ae6 | the shape check before every commit (0.2 s), second step of check-all |
| T17 | tools | Sonnet | done | a9be33a | `find-data-copies.py`: 21 hand-written copies, none false; Z1 cleans, then a step of check-all |
| T18 | tools | Sonnet | done | ff0b131 | `clean_targets.py`: deletes the build directory of a merged, clean, idle lane |
| T19 | sim | Sonnet | done | 621de86, c1eaeec | `question/` and `actions/dispatch/` by family |
| T22 | tools | Sonnet | done | 2f8bb69..c54622c | no rule goes by a name (F80): 40 functions converted, 47 stay in `scripts/name-tests-allowed.txt` with a reason (the quest M6, shops and priests M5, a client's words, a pack's names); `find-name-tests.py` is a step of check-all |
| GR3-a | stacks | Opus | done | b03b80b | batch Repair; GR3-4 to 7; `currency`, the kill lines of `xkilled` |
| GR3-b | terminal | Sonnet | done | 6a251a2 | GR3-10, 11, 12, 15, 16, 18, 19 |
| GR3-c | browser | Sonnet | done | d43da4a | GR3-9, 12, 13, 14, 17; the touch bar is in the page's flow |
| GR3-d | agent | orchestrator | done | 4b2623a, fd5606c | F77 (the engine asks before she leaves the dungeon); GR3-20 to 28 |
| Gate 3 |  |  | done | ce5a18b | tag `m4-gate-3` · check-all 34/34 (2,529 tests), page tests 68/68 · goldens: logs, combat and runs 2 to 4 moved by GR3-7, cause proven · rows applied, parity 131 ✅ of 543 · review GR3 in two parts: 28 confirmed (1 high), 2 refuted; all repaired |
| R | orchestrator | Opus, Sonnet | done | ebcd5ff | review GR-R of the whole branch in three areas (claims, late repairs, play): 23 confirmed (3 high), 0 refuted; all repaired on four lanes; `check-parity-evidence.py` is a step of CI · check-all 36/36 (2,547 tests), page tests 82/82, goldens did not move; F87 (bones, M8) and F88 (stairs lines, M6) moved on |
| V | orchestrator |  | done |  | release v0.7.0 |

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

Nothing. Owner decisions for M4 are in the spec (2026-12-12: answers 1–6 and A–D). Reviews run on Opus until 2026-12-18, then on Fable.
