# Status

**M5b — Living monsters, part 2** (v0.9.0): design and plan written; their review is next. Updated: 2026-12-19.
Latest release: [v0.8.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.8.0) (M5a, [PR #34](https://github.com/dmytro-yemelianov/NetHackED/pull/34), merge `c507629d`). Branch `feat/m5b` from `main`.
The board of M5a is in the git history (`37c12c5a`); its reports are in `~/.cache/nethacked-m5a/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| Release v0.8.0 | orchestrator | Opus | done | c507629d | 6 exit rows ✅, 30 moved on (owner, 2026-12-18); `check-all.sh` 45 steps, 3,116 tests; CI green on #34 after F142; tag `v0.8.0`; the site serves build `c507629d` |
| P | orchestrator | Opus | done |  | [design](superpowers/specs/2026-12-19-m5b-attacks-design.md) and [plan](superpowers/plans/2026-12-19-m5b-attacks.md) on Opus (owner, 2026-12-18); 17,359 C lines over the **Ports** lines (wave 1: 9,974 in five lanes; wave 2: 7,385), up from 14,914 by the ray, erosion, explosions, afflictions and long worms; `check-plan-refs.py` ok; lanes in `call_clusters.py` |
| P review | orchestrator | Opus | next |  | find-then-refute Workflow over the plan and the design (at most four finders and four refuters), then fix what it confirms |
| Prep | orchestrator | Opus | waiting |  | worktrees `sim`, `oracle`, `tools`, `agent`; after P review |
| K0 · Z0 · X0 → X1 · O7 → X2 | tools · agent · sim · oracle | Sonnet | waiting |  | wave 0: guards in the repo, F139, tables, state and seams, the kit's attack scenes and its loader |

## Carried into M5b

- Open findings that name M5b: F132, F135, F136, F137 (six stops of the turn replay), F138, F139 (the screen's second copy of the disguise drawing: Z0 in wave 0), F140. Each is a row of [findings.md](findings.md).
- The two guard hooks (agent model, kill by name) live in one user profile only, not in the repo; `scripts/tests/test_gate_metrics.py` is not a step of CI; the pre-push hook does not guard `m5b-gate-*` tags. All three are K0 in wave 0.
- The leftovers of M5a are cleared (2026-12-19): its worktrees and `lane/*` branches are gone; the local tags `m5-gate-0` to `m5-gate-3` are kept, not pushed.

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

Nothing.
