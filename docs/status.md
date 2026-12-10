# Status

No milestone is running. Updated: 2026-12-10.

## Last milestone

**M1 — Playable core loop** ([roadmap](roadmap.md)) was merged into `main` in
[PR #25](https://github.com/dmytro-yemelianov/NetHackED/pull/25) (`248838a`).
Plan: [m1-core-loop](superpowers/plans/2026-12-09-m1-core-loop.md). The PR body
has the items with their tests, the route differences, the spikes and the run log.
Goldens unchanged. Parity rows: 64 ✅ / 208 🟡 / 268 ❌ / 3 ❔ of 543.

## Next

M2 — Hero progression and endings. It needs a spec and a plan in
`docs/superpowers/` before work starts.

## Open from M1

Not fixed in M1; each needs the change named:

- `#enhance` in the terminal calls `enhance_skill` on `world_mut()`: needs an
  enhance command in the agent API (menu of skills), then the TUI modal goes.
- `w -` while wielding and `Q -` with something quivered do nothing: need
  `ActionAst` variants to unwield and to empty the quiver.
- The browser holds "Not carrying anything." and `--More--`: the engine should
  supply both (`Messages::more_label` needs a wasm export).
- The self-direction keys `.` and `s` are not in the generated `DIRECTION_KEYS`
  (C `NHKF_GETDIR_SELF`, `NHKF_GETDIR_SELF2`).
- The old canvas path (`get_canvas_render_data_json`, `web/js/game.js`) ignores
  map memory; it should draw from `Screen` or go.
- `look_here` and `check_here` lack the blind branches; `^P` keeps messages, not
  C's packed top lines.
- The fourth column of `parity/flow-ui.md` still cites pre-M1 code.
- Spike follow-ups: the libnh C oracle (adopt, 5–6 slices, RNG seam first);
  the ISAAC64 dice port as a test oracle. Reports in `docs/plans/2026-12-09-*-spike.md`.

## Waiting on the owner

Nothing.
