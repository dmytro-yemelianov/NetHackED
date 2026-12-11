# Status

**M3 — Equipment** is running. Updated: 2026-12-11.
Latest release: v0.5.1. Branch `feat/m3`.
Design: [m3 design](superpowers/specs/2026-12-11-m3-equipment-design.md).
Plan: [m3 plan](superpowers/plans/2026-12-11-m3-equipment.md).
Reports: `~/.cache/nethacked-m3/reports/`.

| Slice | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | | spec and plan reviewed (103 confirmed, fixed in e2eeb62); owner decisions 6940394; worktrees |
| X0 | sim | Opus | todo | | extraction, actions, seams; goldens unchanged |
| X1 | sim | Opus | todo | | starting kits and gold as C; after X0 |
| S1 | sim | Opus | todo | | property model; after X1 |
| A0 | agent | Opus | todo | | commands and keymap; after X0 |
| O2 | oracle | Opus | todo | | 13 traces |
| Gate 0 | | | todo | | merged · Cw · pushed · CI · next-wave cards re-checked |
| S2 | sim | Opus | todo | | worn state, AC and MC |
| S3 | sim | Opus | todo | | wear and take off armor |
| S4 | sim | Opus | todo | | rings, amulets, eyewear |
| K1 | weapons | Opus | todo | | weapon skills; after X1 |
| K2 | weapons | Opus | todo | | wielding; after S2 |
| A1 | agent | Opus | todo | | wear, put on, take off all, see-worn; after S4 |
| T1 | terminal | Sonnet | todo | | wear and put on; after A1 |
| W1 | browser | Sonnet | todo | | wear and put on; after A1 |
| Gate 1 | | | todo | | merged · Cw · pushed · CI · next-wave cards re-checked |
| S5 | sim | Opus | todo | | property effects |
| S6 | sim | Opus | todo | | encumbrance |
| K3 | weapons | Opus | todo | | throwing and firing |
| A2 | agent | Opus | todo | | #enhance, throw, fire, questions; after K3 and S6 |
| T2 | terminal | Sonnet | todo | | weapons; after A2 |
| W2 | browser | Sonnet | todo | | weapons; after A2 |
| Gate 2 | | | todo | | merged · Cw · pushed · CI |
| R | | Fable | todo | | Workflow review (find, then refute), repairs, PR |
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
