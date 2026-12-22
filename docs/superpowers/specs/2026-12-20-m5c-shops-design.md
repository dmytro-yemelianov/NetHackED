# M5c: shopkeepers, temple priests and vault guards

Status: design, 2026-12-20, on `feat/m5c` from `main` at `d09e0e28`. Plan: `docs/superpowers/plans/2026-12-20-m5c-shops.md` (new).
Roadmap: [M5 — Living monsters](../../roadmap.md#m5--living-monsters--xl), part M5c, release v0.10.0.

## Intent

After M5b a monster fights, uses what it carries and summons as in C, but the
three monsters that keep a room do not. A shopkeeper stands in the middle of
a shop that has no door and sells five fixed items at a price worked out when
the hero pays. Nothing is sold back, nothing is billed for what the hero uses
up, and a thief meets an angry shopkeeper but no Keystone Kops. A priest never
moves and takes donations by rules that are not C's. There are no vaults, so
there is no guard.

After M5c the three are C's. A level of the main dungeon is laid out by C's
rooms-and-corridors code, with a typed shop behind one door, a temple with its
priest and a closed vault full of gold. The shopkeeper greets, bills, sells,
buys, charges for use and damage, blocks the door, follows a thief and calls
the Kops. The priest keeps the temple, talks, takes donations and lets the god
smite the hero who angers him. The vault guard comes, asks the hero's name, and
leads her out along a corridor that closes behind them. The hero can `#chat`,
run and travel.

The owner's standing goal is a game indistinguishable from NetHack 5.0, with
each mechanic checked against C. The way of working is that of M5b, with the
call tree (owner, 2026-12-20): the cards come from `scripts/plan/call_tree.py`,
and every port brief carries its skeleton from `scripts/plan/sheet_skeleton.py`.

**What M5c leaves as it is.** Special levels (Minetown's maps, Fort Ludios, the
Astral Plane), traps, fountains, sinks, thrones and the special rooms other
than shops and temples are M6. Prayer, the hero's spells and wands, polymorph
and artifacts are M7. Hallucinated names and the pager are M8.

## What was measured (2026-12-20, `feat/m5c` at `d09e0e28`)

**Size.** `shk.c`, `shknam.c`, `priest.c` and `vault.c` hold 202 functions with
7,976 C lines. With `lookaround` and `end_running`, the cards' **Ports** lines reach 204
functions and 8,167 lines (`scripts/plan/engine_map.py --size`). The nine naming
functions of `do_name.c` that `scripts/plan/c_file_milestones.toml` gave M5c
(99 lines) are no longer counted. The calls below add the level, running and
travel and `#chat` with the level's sounds. The plan's cards, measured on the
plan as it stands, come to 13,356 C lines, functions with an engine counterpart
included: H0 1,017; L1 1,198; L2 959; L3 921; B1 1,820; S1 1,208; S2 870; T1 519;
V1 1,080; R1 853; C1 1,077; P1 1,118; P2 716. The three Q cards add 995 more,
summed over the new functions they name.

**The call tree.** From those functions `call_tree.py --owners` reaches 63
unported functions of other files: 17 are M6's, 14 M7's, 3 M8's, 4 the
interface's, 3 M5c's by a marker (`check_special_room`, `in_town`,
`bill_dummy_object`), and 22 have no owner. These 22 are in done files:
`newmextra`, `init_mextra`, `newoextra`, `newomid`, `copy_oextra`, `free_omid`
and the rest of the object and monster extensions (`mkobj.c`, `makemon.c`,
`mon.c`), `count_unpaid`, `count_contents` and `o_on` (`invent.c`),
`pacify_guards` and `angry_guards` (`mon.c`), `paydoname` (`objnam.c`),
`move_update`, `monstinroom` and `furniture_present` (`hack.c`), and
`bogon_is_pname` (`do_name.c`). The plan gives each a card.

**Missing calls in done files.** With M5b's files marked done (this branch), the
ported functions of done files make 218 observable C calls their Rust does not,
and no marker with a live owner excuses them: `pickup.c` 30, `invent.c` 24,
`do.c` 21, `hack.c` 19, `dothrow.c` 17, `uhitm.c` 16, `end.c` 10 and 81 more
over 20 files. The most common callees are `useup`, `obfree`, `xname`,
`exercise`, `end_burn` and `currency`. A marker that names M5c no longer excuses
a call: `call_tree.py` takes the plan's own milestone from its file name and
counts only later owners as live.

**What the done ports reach.** The plan's Q cards name those ported callers on
their **Ports** lines, so `call_tree.py --owners` walks from them too. It then
reaches 260 unported functions of done files that no port and no marker owns
(9,843 C lines; 120 of them called directly). They are routed by theme in
`scripts/plan/c_file_milestones.toml`: 51 to the interface (the command queue,
menus, save files, the dump log), 12 to M6 (traps, water, ice, the planes,
objects falling between levels), 19 to M7 (polymorph, riding, artifacts, object
effects, and the kick, call 10), 6 to M8 (the end of the game's lists, options).
The cards take 44 (1,122 lines): 25 small functions of the Q cards' own files
(766 lines), the stairs list of `stairs.c` for L2, three helpers of running for
R1, and the rest beside the card that calls them. Below what is routed the
other 216 drop out. `--owners` then passes: 377 unported functions reached, all
with an owner (364 once the cards' Ports lines own what they name, 2026-12-20).

**Engine:**
- **Levels.** `crates/nethacked-dungeon/src/generator.rs` (152 lines, the `rand`
  crate, not C's draws) cuts four to six rectangles, joins them with corridors
  that go through the walls without doors, and makes room 1 a shop and room 2
  a temple. `DungeonLevel` has `rooms` (a rectangle, `RoomType::{Normal, Shop,
  Temple}` and the light) and no doors, room numbers or level flags. No level
  has a vault.
- **Shops.** `fill_first_level` (in `makemon`; L2 deleted it)
  puts a shopkeeper in the middle of the first level's shop and five fixed
  items around him (`stock_shop`). The bill is `SimulationWorld::unpaid_items`,
  a list of item and price used in 389 places, and `billing.rs` (gone since B1).
  `economy.rs` (in `actions`, gone since B1) has `get_cost` from C and two
  commands that are not C's: `ActionAst::PriceCheck` and the price of a sale.
  `leave_shop_unpaid` (`crates/nethacked-sim/src/actions/hero_step.rs`) angers the
  shopkeeper of a hero who walks out with unpaid items.
- **Priests.** `ActionAst::Donate` runs `handle_donate`
  (`crates/nethacked-sim/src/actions/religion.rs`), whose rules are not C's.
  `create_priest` (`crates/nethacked-sim/src/makemon/rooms.rs`) has no `EPRI`.
- **Speech.** `domonnoise` (`crates/nethacked-sim/src/pets/sounds.rs`) has the
  animal sounds only; its marker gives every other sound to M5c. There is no
  `#chat` (flow-ui `M-c`), no `dosounds`, no running and no travel.
- **State.** `MonState` (`crates/nethacked-arena/src/mon_state.rs`) has `isshk`,
  `ispriest`, `isgd`, `isminion`, `Emin` and `Edog`, and no `ESHK`, `EPRI` or
  `EGD`. `MmFlags::ESHK` exists.
- **Markers.** 132 lines of product code name M5c as the owner of something
  left out.
- **The October crates.** The feature `owner-runtime` of `nethacked-sim`
  (finding F192) compiles crates/nethacked-sim/src/owner_persistence (gone, D0) (49,834
  lines) and eight crates nothing else uses: `nethacked-kernel`,
  `nethacked-owners`, `nethacked-owner-services`, `nethacked-persistence`,
  `nethacked-inputs`, `nethacked-resources`, `nethacked-timers` and
  `nethacked-workflows` (66,628 lines). The feature does not build (95 errors),
  and CI does not build it.

**Data.** `shtypes` is generated (`crates/nethacked-data/src/generated/monster_tables.rs`).
Not yet generated: the shopkeepers' names (`shkliquors` to `shkhealthfoods`,
shknam.c:32-190), the level sounds of `dosounds` and the speech of
`domonnoise`. The C texts are in `data/nethack-5.0/logic-messages.tsv`: 191
lines of `shk.c`, 48 of `vault.c`, 32 of `priest.c`.

**Parity.** The sections `priest.c`, `shk.c / shknam.c` and `vault.c` of
[monsters-combat.md](../../parity/monsters-combat.md) hold rows 94–108: none ✅,
6 🟡, 9 ❌. Elsewhere: objects-dungeon "Shops (by type)" and "Price
identification", flow-ui `M-c` / `#chat`, `G`/`g` run/rush and `_` travel,
hero "Running (G/shift-move) and lookaround" and "Travel command `_`". M5b moved
M5c items of 15 rows on (its *Exit* table).

**C facts the plan rests on** (each read in the source):
- `makelevel` (mklev.c:1251) lays out an ordinary level.
  `makerooms` (mklev.c:367) cuts the rooms out of free rectangles (`rect.c`).
  Each room is made by `create_room` (sp_lev.c:1486).
  One 2×2 room is kept aside as the vault (mklev.c:404-408).
  `makecorridors` joins the rooms with `join` (mklev.c:439).
  `join` puts the doors with `dodoor` (mklev.c:1800) and `dosdoor` (mklev.c:615).
  Then the vault is placed (mklev.c:1316-1338) and a special room is chosen:
  a shop by `mkshop` (mkroom.c:95),
  a temple by `mktemple` (mkroom.c:598).
- `fill_special_room` (sp_lev.c:2731) fills a vault with gold and a shop with
  `stock_room`.
- `shkinit` (shknam.c:628) makes the shopkeeper inside the shop's one door,
  and `stock_room` (shknam.c:718) fills the shop by its type's goods.
- `check_special_room` (hack.c:3626) runs when the hero enters a room: a
  shop's `u_entered_shop` (shk.c:751), a temple's `intemple` (priest.c:410).
  `u_left_shop` (shk.c:579) runs when she leaves.
- Picking up an item in a shop calls `addtobill` (shk.c:3490); `dopay`
  (shk.c:1743) pays; dropping one calls `sellobj` (shk.c:3927); using one up
  calls `stolen_value` (shk.c:3754); damage to the shop's walls and doors goes
  to `pay_for_damage` (shk.c:5174).
- A shopkeeper moves by `shk_move` (shk.c:4880); a priest by `pri_move`
  (priest.c:177); both through `move_special` (priest.c:42), which the vault
  guard does not use: `gd_move` (vault.c:888) walks its own fake corridor.
- Every turn the loop calls `dosounds` and `invault` (allmain.c:352, :357).
  `invault` (vault.c:317) counts the hero's turns in a vault and sends the guard
  after `VAULT_GUARD_TIME` (include/hack.h:69); `paygd` (vault.c:1205) takes the
  gold of a hero who dies or leaves.
- An angry priest's god strikes with `ghod_hitsu` (priest.c:796);
  `priest_talk` (priest.c:558) is a donation.
- `dochat` (sounds.c:1257) is `#chat`; it calls `domonnoise` (sounds.c:679),
  whose `MS_SELL`, `MS_PRIEST` and `MS_GUARD` sounds reach `shk_chat`,
  `priest_talk` and the vault guard's lines.

**The oracle kit** records a `level room` line per room (its `rtype`, bounds and
`doorct`), the `roomno` plane, and `eshk` and `epri` on a monster's line
(`scripts/oracle/oraclestate.h`). It records no bill, no `egd`, no doors and no
`u.ushops`. No scenario has a shop, a temple or a vault.

## Decisions already made (by the owner)

- M5 ships in three releases, each with its own specification, plan, branch
  review and pull request (2026-12-13).
- The plan starts from the call tree; every port brief carries its skeleton
  (`sheet_skeleton.py`); wave 0 adds the state and its map in
  `scripts/plan/c_rust_map.toml` (2026-12-20).
- A lane's agent checks only the crates it changed and those that depend on
  them (`scripts/check-lane.sh`); the full check runs on the merged tree at a gate.
- No agent kills a process by name. The C tree is read-only. No browser with a
  window.
- Opus ports C. Sonnet does tools, wiring, frontends and mechanical work. Haiku
  does chores. Batches run as `porter`, `worker` and `chore` from
  `scripts/plan/brief.py`.
- A review runs after every gate on its diff, and the milestone ends with a short
  review of the whole branch. While the Fable limit is out (until 2026-12-25) a
  review runs on Opus.
- Saves need no backward compatibility during development. The orchestrator
  merges its own pull requests once CI is green.

## Calls made in this design

The owner agreed calls 1, 2, 4, 5 and 10 (2026-12-20). Calls 3 and 6 to 9 follow
`c_file_milestones.toml` and the decisions above, and were not put to the owner.

1. **C's ordinary level comes into M5c** (from M6), on its path without themed
   rooms: `makelevel`, `makerooms`, `makecorridors`, `join`, the doors, the
   rooms, `rect.c`, `dig_corridor`, the stairs and the branch, the vault,
   `do_mkroom` for a shop or a temple, `mkshop`, `mktemple` and
   `fill_special_room` (about 2,170 lines). Without it a shop has no door, and
   C's shopkeeper lives at the door (`shkinit`, `block_door`, `u_left_shop`); no
   level has a vault. The Dungeons of Doom name a Lua file of themed rooms
   (dat/dungeon.lua:13), and `makerooms` asks it for each room (mklev.c:415);
   with no such file it calls `create_room` (mklev.c:423). The themed rooms need
   C's Lua level language, which is M6's, so M5c ports the second path: a level
   is laid out as C lays out a branch with no themed rooms, and its draws are not
   yet those of the Dungeons of Doom. What `makelevel` calls that M6 owns (the
   themed rooms, traps, fountains, the other special rooms, mazes,
   `mineralize`) is a marker that names M6. L2 ports `make_niches` and
   `makevtele` with `cardinal_nextto_room` and `make_engr_at`; a niche's trapdoor
   is the one thing there that stays a stub (`maketrap`, M6). The special levels stay the engine's
   until M6. *Otherwise:* shops, temples and vaults are only staged until M6, and
   v0.10.0 has no shopkeeper in play: C's `shkinit` makes none without a door.
2. **`#chat` and the level's sounds come into M5c** (from M7): `dotalk`,
   `dochat`, the rest of `domonnoise`, and `dosounds` whole. The marker in
   `pets/sounds.rs` already gives M5c every sound beyond the animals', and
   `#chat` is how C's hero pays a priest and asks a shopkeeper. A sound of a room
   M6 makes (a fountain, a zoo, a throne) needs a level flag no level sets before
   M6. The rest of `sounds.c` stays M7. `ActionAst::Donate` and
   `ActionAst::PriceCheck` go.
3. **One bill, C's.** `ESHK` with its `bill`, the object flags `unpaid` and
   `no_charge`, the list of used-up objects (`gb.billobjs`) and the hero's
   `u.ushops`. `SimulationWorld::unpaid_items`, `billing.rs`, the old prices of
   `actions/economy.rs`, `handle_donate` and `leave_shop_unpaid` go at gate 1.
4. **F192: delete the feature `owner-runtime`**, with `owner_persistence`, its
   tests and the eight crates only it uses (about 116,000 lines). Nothing in the
   game, the frontends or the save format reads them, the feature does not
   build, and C's bill would change the state its codecs write. Git keeps them.
   *Otherwise:* build the feature in CI and keep it compiling through M5c.
5. **The guardian angel moves to M6.** Its only maker is `final_level`
   (do.c:2052), on the Astral Plane, which is M6's; `lose_guardian_angel`
   (dogmove.c:1051) goes with it. This changes M5b's call 7.
6. **Running and travel come into M5c**, as `c_file_milestones.toml` says:
   `lookaround`, `end_running`, `findtravelpath`, `is_valid_travelpt`,
   `u_rooted`, `nomul`, `domove`, `dotravel`, `dotravel_target`, `do_run`,
   `do_rush` and their direction commands (about 800 lines). The frontends get
   the keys, and the `m` prefix of F196.
7. **Wave 0 clears what earlier milestones left**: the 218 calls above, the 22
   functions without an owner, the 25 functions of done files that the Q cards
   take, and findings F108, F160, F179 and F193. Each call is made, or its
   marker names M6, M7, M8 or the interface with the reason.
8. **The engine's Minetown keeps its map until M6**, and its two shops and its
   temple go through `shkinit`, `stock_room` and `priestini`. It needs a door per
   shop, which the engine's map gets.
9. **Fort Ludios stays M6**: `mk_knox_portal` (mklev.c:2624) is a marker in the
   vault's code.
10. **The kick goes to M7.** `dokick` and what it calls (`kick_monster`,
   `kick_object`, `kick_door`, `really_kick_object`, about 1,100 lines with
   `scatter`) are not ported; the engine's `handle_kick` breaks a door its own
   way and its marker names cluster U-27. The kick is a hero system like those
   M7 brings, not a shop's; a kicked object in a shop is billed when M7 ports it. The hero's own damage to
   a shop (a door she kicks, a wall she digs) is billed in M6 and M7, with
   `dig.c` and `dokick.c`; the engine's `handle_kick` says so in a marker.

## Goals, non-goals, anti-goals

**Goals:**
1. **C's ordinary level**: rooms, corridors, doors, stairs, a typed shop, a
   temple, a vault.
2. **Shops by type**, with C's shopkeeper names, stock, greeting, prices and
   price identification.
3. **Buying, selling and credit**: the bill, `p`ay with its itemized menu,
   selling for gold or credit, containers, gold on the floor.
4. **Use and damage**: usage fees, used-up goods, a door a monster breaks or a
   wand or ray breaks, a wall a dwarf digs, the shopkeeper's repairs. (The
   hero's own kick and dig are M7's and M6's.)
5. **Theft**: leaving without paying, the shopkeeper's pursuit, the Keystone
   Kops, a shopkeeper who leaves his shop and comes back.
6. **Temples**: the priest keeps the temple, the entry messages, the sanctuary,
   donations, an angry priest's god.
7. **Vaults**: the guard, the fake corridor, the gold, the guard's anger.
8. **Talk, run and travel**: `#chat`, the level's sounds, `G`, `g`, shift-move,
   `_`.
9. **Both frontends** show what is new.

**Non-goals** (milestone in brackets):
- Special levels and their shops and temples (Minetown's maps, Orcish Town,
  the Oracle), Fort Ludios, the Astral Plane's priests. (M6, M8)
- Prayer and its effects on the temple. (M7)
- Hallucinated names and the pager. (M8)

**Anti-goals.** M5c fails, even with green tests, if:
- a price is worked out in two places, or a bill is kept in two places;
- `unpaid_items`, `handle_donate`, `PriceCheck`, `Donate` or `stock_shop` remain
  after gate 1;
- a shop, temple or vault of the main dungeon is laid out by engine code instead
  of C's;
- a replay passes because the harness skips what differs.

## Approaches considered

**How the new shop replaces the old.**
- **A. Grow the engine's shop.** Always playable, but two bills and two price
  codes until the end, and the anti-goals forbid that.
- **B. C's state first.** Wave 0 adds `ESHK`, `EPRI`, `EGD`, the room model and
  the object flags, and the loader fills them; the wave 1 cards replace the old
  code by function, and it goes when its last caller does, at gate 1.

**Pick B.** The same way as M5b.

**How a shop is replayed.**
- **A. Build each scene in a Rust test.**
- **B. The kit records scenes** with a shop, a temple or a vault from
  `des.region` and `des.room`, and the replay compares every draw, message and
  `mon` line, as for M5b.

**Pick B**, with Rust tests for what a scene cannot reach.

## Design

### Part 1. State, tables and seams (lane `sim`, Sonnet, wave 0)

- **X0** generates the shopkeepers' names and the texts of `dosounds` and
  `domonnoise`.
- **X1** adds C's state: `ESHK` with its bill, `EPRI`, `EGD` with its fake
  corridor; `struct mkroom`'s fields, `doors[]`, `roomno` and `edge` on a square,
  the level's flags; `u.ushops`, `u.uinvault`, the object flags; the run and
  travel fields of `context`. Each goes into `c_rust_map.toml` so the skeletons
  name it. Stubs with fixed signatures for the functions one lane calls in
  another. Its defaults change no golden.

### Part 2. The level (lane `level`)

- **L1** the rooms, corridors and doors: `rect.c`, `create_room`,
  `check_room`, `dig_corridor`, `makerooms`, `join`, `makecorridors`, the doors.
- **L2** the level: `makelevel`, `mklev`, the stairs and the branch, the niches,
  the vault, `fill_special_room` (call 1). The fountains, sinks, altars, graves
  and traps of `fill_ordinary_room` stay M6's, as today, so a level's trace is
  compared draw by draw up to the loop that fills each room (mklev.c:1404).
- **L3** (wave 2) the shop and the temple: `do_mkroom`, `mkshop`, `mktemple`,
  and the shopkeeper and the priest made: `shkinit`, `nameshk`, `stock_room`,
  the shop's goods, `priestini`. Between gates 1 and 2 a new level has no shop
  and no temple.

### Part 3. The bill and prices (lane `bill`)

- **B1** `addtobill`, `subfrombill`, `splitbill`, `bill_dummy_object`,
  `get_cost`, `set_cost`, `getprice`, `stolen_value`, `obfree`, usage fees,
  containers and globs.
- **P1** (wave 2) `dopay` and the itemized bill; **P2** `sellobj`, credit,
  `paybill` when the hero dies, `donate_gold`.

### Part 4. The shopkeeper (lane `shk`)

- **S1** entering and leaving: `u_entered_shop`, `u_left_shop`,
  `check_special_room`, `inhishop`, `shk_move`, `move_special`, `block_door`,
  `rob_shop`, `call_kops`, anger and pacifying.
- **S2** (wave 2) damage: `add_damage`, `pay_for_damage`, `repair_damage`,
  `shopdig`, the litter. The shop is damaged by a monster that breaks a door, a
  dwarf that digs a wall, a wand of striking or a fire ray that breaks a door;
  `shopdig` and `pay_for_damage` are tested from C.

### Part 5. Temples and vaults (lane `temple`)

- **T1** `priest.c`: `pri_move`, `intemple`, `priest_talk`, `ghod_hitsu`,
  `in_your_sanctuary`, `angry_priest`.
- **V1** `vault.c`: `invault`, `gd_move`, `paygd`, the fake corridor.

### Part 6. The hero (lane `hero`)

- **R1** running and travel, call 6.
- **C1** `#chat`, `domonnoise`'s speech, `dosounds`, call 2.

### Part 7. Oracle (lane `oracle`, Sonnet)

| Trace | What it records | Replayed by |
|---|---|---|
| `level-plain-*`, `level-door-*` | ordinary levels from three seeds: C's plain path (rooms only, F198), and with each room topologized (doors, corridors; shops on seeds 2 and 3) | L1, L2, L3 |
| `shop-*` | the hero enters each type of shop, picks up, pays, sells, uses up, leaves unpaid; a monster breaks a door, a dwarf digs a wall, a wand of striking breaks a door | L3, B1, P1, P2, S1, S2 |
| `temple-*` | a co-aligned and a cross-aligned temple; a donation; the priest attacked | T1, C1 |
| `vault-*` | the hero in a vault, the guard, the name, following and not following | V1 |
| `run-*` | `G`, `g` and travel through rooms and corridors | R1 |

### Part 8. Order of work

| Wave | Opus | Sonnet |
|---|---|---|
| 0 | H0: the predicates every lane calls · Q1–Q3: the calls of call 7 | X0, X1, the kit's scenes and loader, the tools, F192 if agreed |
| 1 | Level: L1, then L2 · Bill: B1 · Shk: S1 · Temple: T1, then V1 · Hero: R1, then C1 | fixtures at gate 1 |
| 2 | Level: L3 · Bill: P1, then P2 · Shk: S2 | fixtures at gate 2 |
| 3 | repairs and the markers left | wiring, terminal, page, cleanup |

No batch is over 2,200 lines (the plan's *Batching*). Wave 1 has five Opus
lanes, the most the run protocol allows at once.

## Exit

One line for each parity row, so that `exit_rows.py` judges each. Row 106 cites
`shknam.c` with `shkinit`, `nameshk` and `stock_room`, so it resolves to functions.
Ten rows that name M5c stood outside this table and are in it now: monsters-combat
11, 19, 28, 29, 30, 32, 79, 81 and 92, and flow-ui "Name a monster / pet". Row 29's
headstone and unfinished engraving are retagged (`make_grave` M7, `mkgrave` M6,
`engr_time` M7), so M5c does not have to clear them.

| Row | Target |
|---|---|
| monsters-combat 94 | ✅ |
| monsters-combat 95 | ✅ |
| monsters-combat 96 | ✅ |
| monsters-combat 97 | ✅ |
| monsters-combat 98 | ✅ |
| monsters-combat 99 | ✅ |
| monsters-combat 100 | ✅ |
| monsters-combat 101 | ✅ |
| monsters-combat 102 | ✅ |
| monsters-combat 103 | ✅ |
| monsters-combat 104 | ✅ |
| monsters-combat 105 | ✅ |
| monsters-combat 106 | ✅ |
| monsters-combat 107 | ✅ |
| monsters-combat 108 | ✅ |
| objects-dungeon "Shops (by type)" | ✅ |
| objects-dungeon "Price identification" | ✅ |
| flow-ui "`M-c` / `#chat`" | ✅ |
| flow-ui "`_` travel / `^_` retravel" | ✅ |
| flow-ui "`G`/`g` run/rush, shift-move" | ✅ |
| hero "Running (G/shift-move) and lookaround" | ✅ |
| hero "Travel command `_`" | ✅ |
| monsters-combat 11 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 16 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 19 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 26 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 27 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 28 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 29 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 30 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 31 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 32 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 43 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 48 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 73 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 74 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 77 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 79 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 80 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 81 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 83 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 87 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 92 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 112 | their M5c items done; 🟡 with later items moved on |
| monsters-combat 113 | their M5c items done; 🟡 with later items moved on |
| flow-ui "Main turn loop (hero acts, monsters move, timers tick)" | their M5c items done; 🟡 with later items moved on |
| flow-ui "Name a monster / pet" | their M5c items done; 🟡 with later items moved on |

The release: 6 rows ended ✅ and 41 🟡. The owner moved on the 18 of them planned ✅
(2026-12-22); each row of the parity tables lists its open items.

## Done when

- Every row above has its target, with a test or a replayed trace as evidence
  (`scripts/check-parity-evidence.py`), and `scripts/plan/exit_rows.py --spec`
  on this design exits 0.
- Every trace of Part 7 replays without a skip that the report does not list.
- The anti-goals hold: one bill, one price, no engine shop.
- No product line names M5c: each marker is ported or names a later milestone.
- `scripts/check-all.sh`, the docs check, the page tests, the Linux clippy and
  `cargo check -p nethacked-py` pass.
- Each gate's review has no open confirmed finding.
- Both frontends were checked in a headless run in a shop, a temple and a vault.
- v0.10.0 is released, and the pages serve it.

## Risks

- **The levels change twice**: at L2, when C's level without themed rooms
  replaces the engine's, and again in M6 with the themed rooms. Every golden
  that walks a generated level moves at L2; the plan says which.
- **Themed rooms change C's draws in a level.** The Dungeons of Doom name
  `themerms.lua` (dat/dungeon.lua:13), and `makerooms` asks it for each room
  (mklev.c:415). M5c ports the path without themed rooms, and the kit records
  `level-*` traces on that path with its `NH_ORACLE_PLAINLEVEL` switch; a
  level of the real game is not yet C's, until M6. On that path C 5.0 digs no
  corridor (F198: no room has its `roomno` before `makecorridors`); the port
  topologizes each room as it is made, as the themed path's `build_room`
  does, and the kit records that deviation as `level-door-*`.
- **Wizard mode changes C's draws in a level.** The kit runs C with `-D`, and
  `pick_room` has `|| wizard` (mkroom.c:237), so the room a temple or a shop
  takes would differ. The switch clears `flags.debug` around `mklev`, and no
  scenario sets `SHOPTYPE`.
- **Shopkeepers are dangerous.** A careless hero dies to an angry shopkeeper, as
  in C. The release notes must say it.
- **The bill touches everything that moves an item**: picking up, dropping,
  throwing, eating, breaking, burning. B1 reaches them through `addtobill`,
  `subfrombill` and `stolen_value` and their callers, which are done files;
  wave 0's Q cards make those calls.
- **Running crosses frontends.** The engine runs the hero; the terminal and the
  page only send the command and draw each step (`runmode_delay_output` is the
  interface's).

## Left to the builder

- The names of Rust types and modules, within the file sizes the code rules allow.
- The order of commits inside a batch.
