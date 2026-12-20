# Status

**M5c — Shops, temples and vaults** (v0.10.0): spec and plan reviewed, the owner's calls agreed (2026-12-20); wave 0 starts. Updated: 2026-12-20.
Latest release: [v0.9.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.9.0) (M5b, [PR #35](https://github.com/dmytro-yemelianov/NetHackED/pull/35), merge `e89fa97a`).
The board of M5b is in the git history (`0b35524e`); its reports are in `~/.cache/nethacked-m5b/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | 233a4ed3, 0b35524e | [design](superpowers/specs/2026-12-20-m5c-shops-design.md) and [plan](superpowers/plans/2026-12-20-m5c-shops.md) from `call_tree.py`: 13,356 C lines over the cards; `--owners` 364 reached, 0 without owner; `--seams-check` 0; 102 stubs in the plan's table |
| P review | orchestrator | Opus | done | 0b35524e | find-then-refute Workflow `wf_6329c2fc-f11`: 47 findings, none refuted, all applied by a Sonnet worker; 16 of them are now checked by `--seams-check` and the later draws |
| Owner | owner | | done | | calls 1 (C's level without themed rooms), 2 (`#chat` and sounds), 4 (D0 deletes `owner-runtime`), 5 (the angel to M6) and 10 (the kick to M7) agreed, 2026-12-20 |
| Prep | orchestrator | Opus | in flight | | worktrees `sim`, `oracle`, `tools`, `crates`; briefs in `~/.cache/nethacked-m5c/briefs/` |
| K0 | tools | Sonnet | next | | after Prep |
| X0 → X1 | sim | Sonnet | next | | X0 after Prep; X1 after D0's merge |
| D0 | crates | Sonnet | next | | after Prep; merges before X1 is cut |
| O1 → X2 | oracle | Sonnet | next | | X2 after O1's and X1's commits |
| H0 | sim | Opus | waits | | after X1 |
| Q1 → Q2 → Q3 | fix | Opus | waits | | after H0; Q3 also after X2 |

## Carried into M5c

- Open findings that name M5c, each routed to its card in the last cell of its row of [findings.md](findings.md): F101 (Q3), F108 (Q1), F138 (Q4, its M5c part), F160, F179, F193, F197 (Q3), F192 (D0).

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

Nothing. The miwaniza profile's two `PreToolUse` guard hooks are redundant since M5b's K0 and stay until the owner removes them.
