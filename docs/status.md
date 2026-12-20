# Status

**M5c — Shops, temples and vaults** (v0.10.0): spec and plan reviewed, the owner's calls agreed (2026-12-20); wave 0 runs: K0 and D0 merged; X0, X1 and H0 (lane `sim`), O1 and X2 (lane `oracle`) merged into `feat/m5c` with gate 0's calls; Q1 → Q3 (lane `fix`) merged; gate 0 closing. Beside it, the first-person view, now its own repository [nethacked-view](https://github.com/dmytro-yemelianov/nethacked-view) (G1 glyphs and M1 maps merged; W4 handed to its own agent). Updated: 2026-12-20.
Latest release: [v0.9.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.9.0) (M5b, [PR #35](https://github.com/dmytro-yemelianov/NetHackED/pull/35), merge `e89fa97a`).
The board of M5b is in the git history (`0b35524e`); its reports are in `~/.cache/nethacked-m5b/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | 233a4ed3, 0b35524e | [design](superpowers/specs/2026-12-20-m5c-shops-design.md) and [plan](superpowers/plans/2026-12-20-m5c-shops.md) from `call_tree.py`: 13,356 C lines over the cards; `--owners` 364 reached, 0 without owner; `--seams-check` 0; 102 stubs in the plan's table |
| P review | orchestrator | Opus | done | 0b35524e | find-then-refute Workflow `wf_6329c2fc-f11`: 47 findings, none refuted, all applied by a Sonnet worker; 16 of them are now checked by `--seams-check` and the later draws |
| Owner | owner | | done | | calls 1 (C's level without themed rooms), 2 (`#chat` and sounds), 4 (D0 deletes `owner-runtime`), 5 (the angel to M6) and 10 (the kick to M7) agreed, 2026-12-20 |
| Prep | orchestrator | Opus | done | 2b21ed9b | worktrees `sim`, `oracle`, `tools`, `crates`; briefs in `~/.cache/nethacked-m5c/briefs/` |
| K0 | tools | Sonnet | done | e2d712d8, merge ac2131d9 | `map_lines.py`, `findings:` in `apply_rows.py`, `marker_defs.py` (GR12-20); `check-lane.sh` 54 PASS, 1 FAIL: `call_tree.py --calls`, a trunk defect (fixed, 8131bf40). The bare `M5` of `scripts/name-tests-allowed.txt` is `M5c` (f7964969) |
| X0 | sim | Sonnet | checked | 5d693132, d68bf207 | 26 arrays from C by name and line (`c_array` runs the preprocessor on `#if` bodies); `HALLU_SOUNDS` reads `H_SOUNDS`; `check-lane.sh` 54 PASS, 1 FAIL: the same trunk `--calls` |
| X1 | sim | Sonnet | checked | 27f6e04b | 103 stubs, the state, five commands, `m5c_seams` (7 tests); goldens unmoved. `check-lane.sh` 50 PASS, 5 FAIL (a hear-lines entry and parity evidence naming the moved `leave_shop_unpaid`, `gd.doorindex` marked a place, two generated files), fixed by the orchestrator in 27f6e04b. Adds `doinvbill` (P2) to the plan's stub table. The replay compare drops the M5c stubs from its log (`take_entered_stubs_but_m5c`): the suites before M5c compare as they did, but a wave 1 trace that reaches another lane's stub is not excused by it. Gate 0: the M5c stubs are named on a level with a shop, temple or vault (`m5c_level`), left out elsewhere |
| D0 | crates | Sonnet | done | 35e793e3, a3b07d93, 4ffbd75f, merge 55262e09 | `owner-runtime` and eight crates gone (−122,365 lines); `check-lane.sh` 47 PASS, 8 FAIL, then fixed: two wand test files lost their `mod` lines, links to the crates' READMEs, three hero.md rows cited code that was never built (now cite `nh_timeout_props`, `slimed_to_death`, `make_blinded`), stale generated files; `--calls` the trunk's |
| O1 → X2 | oracle | Sonnet | checked | 57cd32d9, 200a34d0 | 42 traces; the kit's `NH_ORACLE_PLAINLEVEL` (`@plainlevel`, and `@plainlevel topologize`, F198); `check-lane.sh` 54 PASS, 1 FAIL: the trunk `--calls`. Found F198 and F199 (C 5.0). X2 (7ef5accb) from lane oracle with lane sim 27f6e04b merged (1db35ce9): the loader reads and compares O1's rooms, doors, extensions, bill and the hero's shops, 11 tests; `check-lane.sh` 53 PASS, 2 FAIL (two generated files), fixed in 200a34d0. The door's state is compared as its `Tile`; X1's `SqRoom::doormask` repeated it: gate 0 removed it, and a secret door's `locked` is read from its `flags`. A dead resident is not cleared from its room: S1's `shkgone` (C keeps no resident for a temple) |
| H0 | sim | Opus | checked | 218cfa35, f9ec600b | the 58 predicates; 7 tests rebuilt with `Test-change:` trailers; `check-lane.sh` 51 PASS, 4 FAIL (the whistle's marker had no owner, now M8; three generated files), fixed in f9ec600b. Gaps: L3's makers do not fill eshk/epri; the hallucinated `shkname` wants an extraction; `has_shrine` wants `altarmask`; the shopkeeper's death line |
| Q1 → Q2 → Q3 | fix | Opus | checked | d05ccbf4, 824a9b44, 1cb6b10e, 0fd2f1ff, merge 074bfafc | closes F101, F108, F179, F193; F160 and F197 each need a field of state: X3 adds them, Q4 ports what reads them. Goldens moved: Q1 the logs of `look_here` and the stairs' passage lines (runs 1–3 also from the other calls together, to the review), Q2 the leprechaun's dodge `rn2(7)`, the Rogue's backstab and `confdir`'s `dirs_ord`, Q3 every family for one cause, `rnd(9000)` at the start (allmain.c:72). `check-lane.sh` 52 PASS, 3 FAIL (the pack test's seed, two parity rows' evidence, behaviour coverage), fixed in 0fd2f1ff |
| Gate 0 | orchestrator | Opus | in flight | 11738cca, 72a17ab4, aaa380a1, 269c5ec4 | lanes `sim` and `oracle` merged (no collisions); the calls in the plan (*Gate 0's calls*): the M5c stubs named on a level with a shop, temple or vault, `SqRoom::doormask` gone, `shkgone` at C's place (S1); 2151 oracle tests pass, goldens unmoved. Waits for Q3, then lane `fix`, the tag and the review |
| L1 → L2 | level | Opus | in flight | | started before the tag from 269c5ec4 (the longest chain, L1 → L2 → L3; no file shared with lane `fix`); gate 0 is merged into it when tagged |
| X3 | sim | Sonnet | waits | 689b6328 | the delayed killer's chain (F160) and the `o_id` of the hero's coins (F197), the fields Q3 could not add; after gate 0 |
| A0 | agent | Sonnet | waits | | MCP over a port; added by the owner 2026-12-20, starts when the owner says |
| View | view | Opus, then Sonnet | moved out | 10b18ed5 → 779b4245 | the owner's request 2026-12-20: the contract `nethacked-scene` (version 1), the engine and the page, built (W1 → W3) and reviewed (Workflow `wf_c00c60ee-5e9`: 31 findings confirmed, all fixed); then moved with its history into its own public repository [nethacked-view](https://github.com/dmytro-yemelianov/nethacked-view) (the owner, 2026-12-20). `feat/view` stays unmerged, as an archive. The translator T1 stays here, after v0.10.0, and pins the contract by a tag |

## Carried into M5c

- Open findings that name M5c, each routed to its card in the last cell of its row of [findings.md](findings.md): F138 (Q4, its M5c part), F160 and F197 (X3, then Q4), F198 (L1), F199 (V1); closed at gate 0: F101, F108, F179, F193 (Q1–Q3), F192 (D0).

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

Nothing. F198 was sent upstream with the owner's consent, [NetHack#1813](https://github.com/NetHack/NetHack/issues/1813) (2026-12-20); F199 is fixed there already. The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
