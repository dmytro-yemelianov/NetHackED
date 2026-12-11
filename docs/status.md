# Status

**M2 — Hero progression and endings** is merged ([PR #28](https://github.com/dmytro-yemelianov/NetHackED/pull/28)) and released as v0.5.0. Updated: 2026-12-11.
Latest release: v0.5.0. Running: the M2 closeout wave (plan, "Closeout wave"), branch `feat/m2-closeout`; then M3.
Design: [m2 design](superpowers/specs/2026-12-10-m2-progression-endings-design.md).
Plan: [m2 plan](superpowers/plans/2026-12-10-m2-progression-endings.md).
Reports: `~/.cache/nethacked-m2/reports/`.

| Slice | Lane | Model | State | Commit | Note |
|---|---|---|---|---|---|
| P | orchestrator | Opus | done | f8e1481 | branch, worktrees |
| O1 | oracle | Opus | done | 9f6a3fe | 28 traces; high-score list not recordable in wizard mode |
| S0a | sim | Sonnet | done | d43a050 | goldens unchanged; some draws still pass `&mut rng` on |
| S0b | sim | Opus | done | 0aef8ed | door opens or resists as in C; two agent tests fixed in 2c0ae80 |
| A0a | agent | Opus | done | c7ec032 | race adjective and hero gender missing in the greeting |
| A0b | agent | Opus | done | 27e6995 | welcome 🟡 until the race adjective is generated |
| W0 | browser | Sonnet | done | 124c8ea | canvas draws from Screen; tile art lost, W1 restores it |
| C1 | chores | Sonnet | done | bc34187 | 47 rows re-cited; 5 rows whose status cell is now stale go to Cw |
| Gate 0 | | | done | 884c91b | merged · Cw 760cf80 · pushed · CI green (run 48617741381) |
| S1a | sim | Opus | done | 8ed20c0 | goldens: one arena run and the combat family changed (death line, HP 0 at death) |
| S1b | sim | Opus | done | a8f8cee | goldens unchanged (1,162 logs compared); sustain ability and polymorph forms not modelled |
| S1c | sim | Opus | done | f481973 | C starting HP and Pw moved all three golden families; six asserts in agent and wasm fixed (0b79b71, ba990be) |
| A1a | agent | Opus | done | afc7918 | DYWYPI and dumplog 🟡; high-score rules from topten.c |
| A1b | agent | Opus | done | 086a30e | status lines, Ukrainian ranks, elven greeting, self direction; goldens unchanged |
| T1 | terminal | Sonnet | done | a276576 | save, restore and welcome seen in a pty; refused restore not run |
| W1 | browser | Sonnet | done | f8bec20 | save and continue seen in a browser; legacy tiles checked by the orchestrator |
| D1 | sim | Sonnet | done | 30756dc | rng.rs matches C on one ISAAC64 stream; port and 1,439 C cases now in the repo |
| Gate 1 | | | done | 398b62a | merged · Cw 7dd642f · pushed · CI green (run 48644818437) |
| S2a | sim | Opus | done | 51b5daa | C turn loop: regen, hunger, exercise, wipe, random monsters; all replay tests take C per-turn draws; goldens moved |
| S2b | sim | Opus | done | 28db12d | C occupations: a meal and a counted search run move by move, interrupts as C; only the logs golden moved (removed non-C search line) |
| A2 | agent | Opus | done | fce3afa | repeat counts: digits build C's count, the next command repeats, death ends once; goldens unchanged |
| T2 | terminal | Sonnet | done | 04fb881 | status lines, end flow, record, dumplog, `^C` quits; death run not seen in a pty |
| W2 | browser | Sonnet | done | e7216df | engine status lines, end flow, record in localStorage, `#quit`; checked in a browser by the orchestrator |
| Gate 2 | | | done | cdcc1c5 | merged · `act` split · Cw 6e8aa01 · pushed · CI green (run 48672701051) |
| R | | Fable | done | 3600a78 | Workflow review: 36 findings, 32 confirmed, 4 refuted; repairs merged (1befa01): sim 12, agent 11, terminal 3, browser 7; Cw 3600a78; local check 1,641/0 |
| V | orchestrator | | done | f372443 | PR #28 merged; v0.5.0 |
| K1 | sim | Opus | done | 37c8ab1 | exercise sites, Potion/wraith, occupation interrupts, life saving, ghost and priest killers, fainting; goldens: 3 runs, 17 fights (causes counted) |
| K2 | agent | Opus | done | 6ab0f6d | score valuables as C; dumplog end time and no-spells section; Fainted word waits for K1 |
| K3 | terminal, browser | Sonnet | done | df403d6, d8f1f24 | both frontends pass the local end time; checked in a pty and a browser |
| Gate K | orchestrator | | done | 5034907 | lanes merged; GemStone fix 84055ae; local 1664/0; Cw 898d3e4; Hunger states 🟡 (Weak Str loss, M2 repair) |
| KR | | Fable | running | | Workflow review (3 areas, find then refute), then repairs, PR, v0.5.1 |

## M2 exit rows still 🟡

The spec's exit asks these rows to be ✅; each stays 🟡 with its gap.

- hero.md "Level loss / drain": no drain resistance.
- hero.md "Potion/wraith gain level": the ceiling text is always "ceiling";
  the arrival spot is random.
- hero.md "Exercise / abuse": the uhitm Wis/Con, monster-hit, prayer and eating
  sites are not wired.
- hero.md "HP regeneration": no Regeneration intrinsic, sleep bonus or eel.
- hero.md "Energy regeneration": no Energy_regeneration or Magical_breathing.
- flow-ui.md "Occupations": only melee and a nearby monster interrupt; no
  mimics, hiders or sleeping monsters; no choking or rotten food.
- flow-ui.md "Death cause": shopkeeper, priest, ghost, named and invisible forms.
- flow-ui.md "Life saving": multi=-1, the sickness cure, releasing a holder.
- flow-ui.md "Score": valuables, artifacts and pets; ", while sleeping" and
  similar reasons need sim fields.
- flow-ui.md "Dumplog": times, gamelog, spells and skills.
- flow-ui.md "Status: hunger": Fainted is not shown.

## Open, for later milestones

- `#enhance` in the terminal calls `enhance_skill` on `world_mut()`: needs an
  enhance command in the agent API, then the TUI modal goes. [M3]
- `w -` and `Q -` do nothing: need `ActionAst` variants to unwield and to empty
  the quiver. [M3]

## Waiting on the owner

Nothing.
