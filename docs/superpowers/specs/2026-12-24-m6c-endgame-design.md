# M6c: what happens on the levels, and the way to the end

Status: design, 2026-12-24, from v0.12.0 (`0325579d`), reviewed with its plan: `docs/superpowers/plans/2026-12-24-m6c-endgame.md`.
Roadmap: [M6 — Dungeon breadth](../../roadmap.md#m6--dungeon-breadth--xl), part M6c, release v0.13.0.

## Intent

Since M6b every level is the one C makes. Some of them stand still: the Castle's
bridge does not move, the bubbles of the Plane of Water do not drift, and the
last part of the game is the engine's own. The hero goes down from the vibrating
square without stairs, and wins with the Amulet on the first level, where C
sends her on to the Planes.

After M6c a game can be played from the first level to the Astral Plane's high
altar by C's rules, and there is no other way to win it.

## What was measured (2026-12-24)

**C, on the cards:** 63 functions with 2,690 lines, `destroy_drawbridge` (replaced in place) among them. Two arms come
besides, without their whole functions: the bridge's of `zap_updown`, and `special` of `mk_mplayer`.

| Card | Functions | Lines | |
|---|---:|---:|---|
| B1, the drawbridge | 18 | 689 | `dbridge.c`, `delallobj` |
| U1, music | 13 | 798 | what `music.c` still lacks, `ubuzz` |
| W1, water, air and fire | 10 | 410 | `movebubbles`, `fumaroles`, `do_storms`, the turbulence, `elemental_clog` |
| R1, the ritual | 8 | 449 | `mkinvokearea`, `mkinvpos`, `use_candelabrum`, `use_candle`, `openit` |
| E1, the end | 14 | 344 | `final_level`, the guardian angel, the rival adventurers, the offerings of the Amulet |

**The engine:**
- 33 markers name M6c.
- Three places end the game as won: `handle_ascend` on the first level with the
  Amulet, `rise_through_ceiling`'s caller `pluslvl` there too, and the high altar.
  Only the last is C's.
- `way_to_the_sanctum` moves her down by a state of `gehennom.rs` of
  `nethacked-core`, and no stairs are made.
- `mk_mplayer` is ported for level files only (M6b), without C's `special`; `create_mplayers` is not.
- The Amulet offered on a low altar is destroyed; C keeps it.

## Decisions already made (by the owner)

- M6 is three releases (2026-12-22). The guardian angel is M6c's (2026-12-20).
- Port C, function by function, checked by traces.
- No backward compatibility. A release is the owner's word.

## Calls made in this design

The owner may change any of them.

1. **All of `music.c` comes, not only the passtune.** The tune is a branch of
   `do_play_instrument`, and the rest of the file is what the same command does.
   It is 794 lines and would otherwise be opened twice.
2. **The two shortcuts to victory go.** With the Amulet, the stairs up from the
   first level lead to the Plane of Earth, as `goto_level` of C has it. A game
   is won only by the offering on the right high altar.
3. **`gehennom.rs`'s ritual goes** once `mkinvokearea` makes C's stairs. The state
   of the ritual is C's: `u.uevent.invoked` and the ages of the Bell and the Book.
4. **Only the offerings of the Amulet come from `pray.c`.** `offer_too_soon`, `fry_by_god`
   and `godvoice` come with them. Sacrifice, prayer and the gods' anger stay M7's; where an offering of the Amulet calls them, a marker
   says so.
5. **Lamps stay M7's**, but for what a candle and the Candelabrum need: they burn
   down here if the light's timer is within reach, else the row says what waits.

## Goals and non-goals

**Goals:**
1. A bridge that opens, closes and breaks as C's, with what it does to whoever
   stands on it or under it, for the hero, a monster and objects.
2. Instruments, the passtune and its game of gears and tumblers.
3. The Planes of Water, Air and Fire move: bubbles, clouds, storms, fumaroles.
4. The invocation, its stairs, and the way through the four Planes to the Astral one.
5. The guardian angel, the rival adventurers, and C's end at the altar.

**Non-goals:** bones, achievements and the end's pages (M8); prayer (M7);
the quest's talk (M8); what a drowned hero's steed does (M7).

**M6c fails, even with green tests, if** any way to win that C does not have
remains, or if the walk from the first level to the altar needs a stage or a
wizard's command to pass a step that C lets a player pass.

## Waves

| Wave | Cards |
|---|---|
| 0 | the state and the stubs (Sonnet); the oracle's scenarios: a bridge, a tune, each Plane, the ritual, each altar (Sonnet) |
| 1 | the bridge; music; the Planes; the ritual; the end (five cards, Opus) |
| 2 | the shortcuts go, the markers left, the APIs, both frontends, the cleanup |

Music calls the bridge, so its tune waits for the bridge's two functions behind a
stub. The end card and the ritual card both edit `actions/stairs/`: they go in
one lane, one after the other.

## Exit

Rows of [objects-dungeon.md](../../parity/objects-dungeon.md),
[hero.md](../../parity/hero.md) and [flow-ui.md](../../parity/flow-ui.md):

| Row | Planned |
|---|---|
| objects-dungeon "Castle (drawbridge, wand of wishing)" | ✅ |
| objects-dungeon "Drawbridge (open/close by tune, destroy)" | ✅ |
| objects-dungeon "Vibrating square / invocation" | ✅ |
| objects-dungeon "Elemental Planes (Earth, Air, Fire, Water)" | ✅ |
| objects-dungeon "Astral Plane" | ✅ |
| hero "Playing instruments (#apply flute/horn/harp/drum/bugle)" | ✅ |
| hero "Earthquake, sleep, charm, taming effects" | 🟡 (an altar's desecration: M7) |
| hero "High altar / Amulet offering" | ✅ on C's code |
| objects-dungeon "Invocation tools (Bell, Candelabrum, candles)" | 🟡 (the Bell's `findit`, the candles' fuel: M7) |
| hero "Passtune / drawbridge opening by tune" | ✅ |
| flow-ui "Ascension ending" | 🟡 (the end's pages: M8) |

## Done when

- Every card is done, and no marker in `crates/` names M6c.
- The rows above are as planned, or their notes name what each still waits for.
- Each scenario of wave 0 replays to its end, the random numbers included.
- One test walks from the invocation to the altar and wins, with no other way in.
- `check-all.sh`, the browser walk and CI are green.

## Risks

- **`do_entity` decides who dies under the bridge**, for two at once, in an order
  that draws. Its scenes are ordered from an empty bridge to one full on both sides.
- **`movebubbles` moves the hero, monsters and objects together.** The engine keeps
  no list of bubbles; it becomes state that is saved.
- **Bots and goldens** move only where a game reaches these levels; none does today.
