# Status

**M5b — Living monsters, part 2** (v0.9.0) is next: its design and plan. Updated: 2026-12-19.
Latest release: [v0.8.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.8.0) (M5a, [PR #34](https://github.com/dmytro-yemelianov/NetHackED/pull/34), merge `c507629d`). Branch `feat/m5b` from `main`.
The board of M5a is in the git history (`37c12c5a`); its reports are in `~/.cache/nethacked-m5a/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| Release v0.8.0 | orchestrator | Opus | done | c507629d | 6 exit rows ✅, 30 moved on (owner, 2026-12-18); `check-all.sh` 45 steps, 3,116 tests; CI green on #34 after F142; tag `v0.8.0`; the site serves build `c507629d` |
| P | orchestrator | Opus | next |  | the design and plan of M5b on Opus, in a new session (owner, 2026-12-18; Fable's limit is out until 2026-12-25); scope: the v0.9.0 row of [the roadmap](roadmap.md#m5--living-monsters--xl), monsters' attacks, their use of items, the Wizard of Yendor, 14,914 C lines; then a find-then-refute review of the plan on Opus |

## Carried into M5b

- Open findings that name M5b: F132, F135, F136, F137 (six stops of the turn replay), F138, F139 (the screen's second copy of the disguise drawing, in the first cleanup), F140. Each is a row of [findings.md](findings.md).
- The two guard hooks (agent model, kill by name) live in one user profile only, not in the repo; `scripts/tests/test_gate_metrics.py` is not a step of CI.
- Leftovers of M5a to clear: 24 `lane/*` branches and their worktrees, `.worktrees/review`, `.claude/worktrees/wf_dd552d57-3e8-*`; the local tags `m5-gate-0` to `m5-gate-3` are not pushed.

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

Nothing.
