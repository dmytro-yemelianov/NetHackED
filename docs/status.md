# Status

Milestone **M1 — Playable core loop** ([roadmap](roadmap.md)).
Plan: [m1-core-loop](superpowers/plans/2026-12-09-m1-core-loop.md).
Branch: `feat/m1-core`. Updated: 2026-12-10.

## Now

Waiting on the owner: review and merge [PR #25](https://github.com/dmytro-yemelianov/NetHackED/pull/25). CI green (48504547766 on `c383768`).

## Slices

| Wave | Slice | Lane | State | Commit | Note |
|---|---|---|---|---|---|
| prep | P | orchestrator | done | 42ccff5 | branch, worktrees, AGENTS.md, roadmap exit line |
| prep | C0 | chore | done | 0cbd6df | 12 rows noted; no row: run_configuration, P11b |
| 0 | L1a | logic | done | ddc7c6e | 5099 fns, 1661 mechanics, 8 regex-fallback files |
| 0 | L1b | logic | done | 69cbccf | sheets, cards, stubs, 4948 messages, code-shape check |
| 0 | E0a | engine | done | 280a3b1 | one core; tests 1886 -> 1408 (owner tests gated); goldens unchanged |
| 0 | E0b | engine | done | b2853fe | command API, getobj, messages; z row 🟡 (C zappable order) |
| 0 | E0c | engine | done | 0c47cf4 | key map + 21 arms; many rows 🟡; pre-existing clippy lint in ruleset.rs:1207 |
| 0 | T0 | terminal | done | 09dd2f3 | pure split, 14/14 tests; main() ~290 and render() ~320 lines stay |
| 0 | W0 | browser | done | f1948f5 | 6 ES modules, browser run clean; build-web.sh needs --release |
| 0 | S1 | spike | done | | libnh oracle works (door open 13/13); adopt, 5-6 slices |
| 0 | S2 | spike | done | | 4 files transpile; not an oracle in M1 (6-9 slices); report 73 lines |
| 0 | S3 | spike | done | | dice port 1439/1439 vs C; keep as test oracle, ISAAC64 switch only with goldens |
| 1 | E1a | engine | done | 878cde4 | map memory per level, C glyphs, one Screen; goldens unchanged |
| 1 | E1b | engine | done | 2084799 | `:` `;` `/` and You see here; `/` and farlook rows 🟡 |
| 1 | T1 | terminal | done | 82e76d9 | TUI on command API; local keys moved off C keys; Position/Menu wait for T2 |
| 1 | W1 | browser | done | 48845aa | web on command API, one prompt loop; Position/Menu wait for W2 |
| 2 | E2 | engine | done | 5450c58 | diagonal doors + bots + splits; goldens unchanged; touched tui/render.rs |
| 2 | T2 | terminal | done | 618e499 | TUI draws Screen, cursor, One-menus, looks; 25/0 |
| 2 | W2 | browser | done | c05edcc | browser draws Screen, getpos cursor, look menus |
| review | R | review | done | c383768 | 18 findings; repairs merged; PR #25 |

States: todo, running, done, blocked (`stopped` = blocked). Reports: `~/.cache/nethacked-m1/reports/`.

## Wave gates

| Wave | Merged | Cw | Pushed | CI |
|---|---|---|---|---|
| 0 | b6e99e0, fix aaefb55 | 809b53c, rerun clean | 5341150, 79470bf | red 48427042089 (code shape, tui); green 48428572936 |
| 1 | 2415f30 | d4a3219, 61f7831 | 6459ccd | green 48438399813 |
| 2 | 7add40f (render.rs from T2, owner's call) | dd5238f | a6d55c6 | green 48498002726 |
| review | f0a0de8 | 76cf671, b46f7e4 | c383768 | green 48504547766 |

## Waiting on the owner

Nothing.

## Differences and gaps to carry into the pull request

E0a's route differences and E2's golden fingerprints stay in their reports;
list here only one line each and the report's path.

- E0a: three owner-route laws revert to legacy (hero melee, Pw on level-up,
  mounting); M1 relies on none. `~/.cache/nethacked-m1/reports/E0a.md`.
- E2: goldens unchanged (doors only on quest levels). `reports/E2.md`.
- For R: flow-ui evidence column cites pre-M1 code; `:` row lost its
  engravings note (check look_here); `^P` showed one line twice. `reports/Cw-2.md`.
