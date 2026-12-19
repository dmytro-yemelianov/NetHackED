# Status

**M5b — Living monsters, part 2** (v0.9.0): design and plan reviewed and fixed; Prep and wave 0 are next. Updated: 2026-12-19.
Latest release: [v0.8.0](https://github.com/dmytro-yemelianov/NetHackED/releases/tag/v0.8.0) (M5a, [PR #34](https://github.com/dmytro-yemelianov/NetHackED/pull/34), merge `c507629d`). Branch `feat/m5b` from `main`.
The board of M5a is in the git history (`37c12c5a`); its reports are in `~/.cache/nethacked-m5a/reports/`.

| Task | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| Release v0.8.0 | orchestrator | Opus | done | c507629d | 6 exit rows ✅, 30 moved on (owner, 2026-12-18); `check-all.sh` 45 steps, 3,116 tests; CI green on #34 after F142; tag `v0.8.0`; the site serves build `c507629d` |
| P | orchestrator | Opus | done |  | [design](superpowers/specs/2026-12-19-m5b-attacks-design.md) and [plan](superpowers/plans/2026-12-19-m5b-attacks.md) on Opus (owner, 2026-12-18); 18,521 C lines over the **Ports** lines (wave 0: 284; wave 1: 9,960 in five lanes; wave 2: 8,277), up from 14,914 by the ray, erosion, explosions, afflictions and long worms; the nine design calls agreed by the owner (2026-12-19) |
| P review | orchestrator | Opus | done |  | find-then-refute Workflow `wf_9abbe6ed-56c` (four finders, four refuters): 68 findings, 57 confirmed, 10 partly, 1 refuted; all fixed in the plan and the design. New: card H0 (shared helpers, Opus, after X1), the calls of wave 2 written by X1, design calls 10–14 for the owner |
| Prep | orchestrator | Opus | next |  | worktrees `sim`, `oracle`, `tools`, `agent`; the owner's profile hooks (*Waiting on the owner*) |
| K0 · Z0 · X0 → X1 → H0 · O7 → X2 | tools · agent · sim · oracle | Sonnet (H0 Opus) | waiting |  | wave 0: guards in the repo, F139, tables, state and seams, shared helpers, the kit's attack scenes and its loader |

## Carried into M5b

- Open findings that name M5b, each routed to its card in the last cell of its row of [findings.md](findings.md): F17, F43, F44, F49, F78, F83, F95, F99, F100, F102, F105, F106, F110, F132, F135, F136, F137 (six stops of the turn replay), F138, F139 (Z0 in wave 0), F140.
- The two guard hooks (agent model, kill by name) live in one user profile only, not in the repo; `scripts/tests/test_gate_metrics.py` is not a step of CI; the pre-push hook does not guard `m5b-gate-*` tags. All three are K0 in wave 0.
- The leftovers of M5a are cleared (2026-12-19): its worktrees and `lane/*` branches are gone; the local tags `m5-gate-0` to `m5-gate-3` are kept, not pushed.

## Open, for later milestones

Each open item is a row of [findings.md](findings.md) with its milestone.

## Waiting on the owner

- The profile's guard hook (`~/.claude-miwaniza/hooks/nethacked-agent-model-guard.py`) refuses the plan's dispatches: its pattern `^M\d+ (batch|repair)` does not match `M5B batch`, it does not know the types `porter`, `worker`, `chore` and `reviewer`, and it refuses an Opus review after 2026-12-18. Update it, or let the orchestrator update it, until K0 puts the repo's copies in `.claude/settings.json`.
- Design calls 10–14, which the plan's review added (the spec's *Calls made in this design*).
