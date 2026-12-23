# Card: up/fixes-2, the next upstream fixes (v0.11.2)

Written 2026-12-23 against `main` at v0.11.1 and upstream `6f2edd957a`. Read first `docs/workflow.md`, "Following upstream": it has the rules and the commands; this card has the choice and what we know about it.

**State of the evidence.** Every commit below was read, and our code on `main` was compared with it by reading. Nothing was built, ported or recorded. The patches of groups A and B were tried in a scratch folder on top of our nine: they apply, except the three hunks named below. Before porting a line, confirm that our code has the fault; where it was right already, take the patch and say so.

**Model:** Opus for the port (it is C logic), Sonnet for traces and generators.

## When, and which number

- Branch `up/fixes-2` from `main`, in a worktree of its own. Do not touch `feat/m6b` or its lanes: M6b gets the new C by merging `main` at a gate, then `scripts/regen-generated.sh`.
- The rule says "between two milestones"; the owner asked for v0.11.2 while M6b runs, so the work may start now. Released before v0.12.0 it is v0.11.2; after it, rebase on `main` and call it v0.12.1.
- M6b changes these files too, so keep the edits there small: `mdeath/shape.rs`, `muse.rs`, `muse/defensive.rs`, `muse/escape.rs`, `mgear/eat.rs`, `mkobj/species.rs`, `mkobj/corpstat.rs`, `mklev/traps.rs`, `vault/walk.rs`, `mturn/swap.rs`, `mtravel/elapsed.rs`.
- Group A alone is a release. Do B only if A is green; drop from B whatever grows.

## Group A: wrong results a player meets (22 commits)

Paths are under `crates/nethacked-sim/src/` unless they begin with `i18n/` (`crates/nethacked-i18n/src/`). Commits on one line are one chain: take all of them.

| # | Upstream | What was wrong | Our code |
|---|---|---|---|
| A1 | `9f7a9d2c88` | A monster off the map keeps getting movement and spends it all when it returns | `mturn/round.rs:98` returns without setting `movement` to 0; `turns.rs:157` gives it to all of `fmon` |
| A2 | `738aa5c076` | Monsters avoid Sokoban's rolling boulder traps, which cannot hurt them | `monmove/traps.rs:101` `m_harmless_trap` |
| A3 | `cd493962b1` | A sleeping hero catches thrown objects | `missile/hero.rs:223` `u_catch_thrown_obj`: no test of being unaware |
| A4 | `acfb7ea978` | A pet eats a corpse that is about to rise as a zombie | `pets/food.rs` `dogfood`. The hero's half (`eatcorpse`) is not ported: leave it |
| A5 | `9de45e5139` `bb5a95b0c6` `5a5f452fdc` | A pyrolisk egg eaten by a gelatinous cube never explodes | `mgear/meal.rs:83` `m_consume_obj` (its note "C never reaches it", about line 133, becomes false), `mgear/eat.rs:191` `meatobj` |
| A6 | `15a017c030` | A zombie's or mummy's corpse is aged too little, so it may be eaten safely. `TAINT_AGE` becomes 100; the new `INEDIBLE_AGE` 50 keeps a trap victim's age as it is. A troll's corpse now rolls `rn2(37)` for up to 100 turns, not 50 (mkobj.c `start_corpse_timeout`), so traces with one move | `mkobj/species.rs:33`, `mkobj/corpstat.rs:259`, `mklev/traps.rs` `mktrap_victim` (use `INEDIBLE_AGE`), `dig/grave.rs:73`, the note in `crates/nethacked-core/src/corpse_timeout.rs:45`. Look at every other use of `TAINT_AGE`, C's too |
| A7 | `c63ee6ac7e` | A pet left on another level does not get hungrier | `mtravel/elapsed.rs` `catch_up_restored`: `hungrytime -= elapsed` before `mon_catchup_elapsed_time` |
| A8 | `2651e0485d` | Entering a shop with no keeper forgets the bill of the shop she stands in | `shk/keeper/enter.rs:20`, `shk/keeper.rs:140` `shkgone` |
| A9 | `b54c38c65b` | A deaf hero hears the shopkeeper about a wielded pick; new line "%s looks apprehensive about your wielding %s %s." | `wield.rs:200` `keeper_minds_weapon`, `i18n/monster_lines/left.rs:14` (EN and UK) |
| A10 | `c94fd5225b` | The vault guard's "Well, begone" is heard across the level; now within 10 squares | `vault/walk.rs:81` |
| A11 | `60a39eb52e` | Travel burns turns against a pet that will not swap | `mturn/swap.rs` `domove_swap_with_pet`: stop the run |
| A12 | `38064d0dc9` | A box known to have no trap is still offered for disarming; new line "You know %s is not trapped." | `untrap/boxes.rs:55`, `:83`, `untrap/mod.rs:245`, `lock/work.rs`; the line in EN and UK |
| A13 | `27d655cac5` `741f70a908` | The death by a chest names the player's own label of it; now "killed by an exploding chest" | `untrap/boxes.rs:294` `chest_explodes`: `Killer::an(xname)` becomes `Killer::by("an exploding " + killer_xname)`; `killer_xname` changes too |
| A14 | `fc75a55d86` | "killed by a died" after an unseen explosion | `explode/hero.rs:84` `boom_hero_dies`. Ours may be right already |
| A15 | `40586e0e6c` `adc688807f` | A disguised shape changer's explosion tells its real name | `explode.rs:50` `mon_explodes`, `explode/boom.rs` |
| A16 | `228576628c` | "You see your kitten" while hallucinating gives the pet away | `mtravel/notice.rs:25`. Ours uses `a_monnam`; check the article |
| A17 | `f11b65c680` | "Your little dog devours ..." before it is hers | `pets/eat.rs` `tell_meal`, `i18n/monster_lines/pets.rs:341`; port C's names exactly, "devours" and "eats" differ |
| A18 | `33976d3646` | "The priest of Tyr turns into a priest of Tyr" when it became a newt | `i18n/monnam/priest.rs:36` `priestname` |

`741f70a908` needs a hand in one hunk of `src/trap.c`: our base says `Maybe_Half_Phys(d(6, 6))` where upstream has `Maybe_Adjust_Phys(d(6, 6), STRANGE_OBJECT)`. Keep our macro, change only `KILLED_BY_AN` to `KILLED_BY`. Do not take `5d0bc1bf1`: it renames a macro in 24 files.

## Group B: larger, after A

| # | Upstream | What was wrong | Our code |
|---|---|---|---|
| B1 | `768f362920` `3aa6b91cb4` `5b137dc1f8` `1b190d7ead` | Fleeing monsters waste escape and healing items when only other monsters crowd them (upstream issue 1748) | `muse.rs:48` `find_defensive`, `:350` `m_next2m`, `muse/defensive.rs`, `muse/escape.rs`; `mfndpos` gets a flag. Changes what monsters do, so expect replays to move |
| B2 | `98bbc7744b` | A flash of light blinds a monster that was put to sleep for a time | `ad_effects/blnd.rs:88`, the sleep attacks of `mhitm`, `mcalcdistress`; a new monster field, which is saved (no code for old saves) |
| B3 | `b1daec1157` | A monster petrified in the middle of its polymorph goes on as if alive | `mdeath/shape.rs:53` `newcham`, `:379` `normal_shape` |
| B4 | `3454168d7d` `c0b100f7d8` | Ammunition thrown by hand while levitating throws the hero back too far (upstream issue 1742) | `throw/range.rs:25` `throw_range`, `throw/flight.rs` |

- `b1daec1157` conflicts at one line of `src/mon.c`: keep the new `DEADMONSTER` test, leave out `maybe_set_terrain_effects`, which came after our base.
- `c0b100f7d8` conflicts at one declaration of `src/dothrow.c`: add `toss_type`, leave out `tether_released_msg`, which belongs to the aklys changes. Its wizard command `#wizthrowranges` is a feature: do not port it.

## Not in this release

| What | Why |
|---|---|
| `9b4a8dfb05` with `c42d35eac0` `d13eceb28b` `59080106b9` `1e749c28ce` `a9614ee8d6`, then `9877c3b127` | A monster changed over water or lava reacts at its next move. New state bits in the main loop, and two of the patches conflict: a card of its own |
| `0f0e7c99bf` `b2458e679a` | Shrines in irregular rooms. M6b rewrote level making: after its merge |
| `7e18df3c5f` | Bones: ours are not C's yet (M8) |
| `62bff00db` `de3875dcd` `700cfb027` `d7a8ab705` `7b2e7e8b4` `18b11583e` `0bd1e60fb` `8ad470db9` `b1c3c61a6` | Freed memory or a null pointer in C, which Rust does not have. Take one only if the oracle crashes on it |
| `2edf27f0f0` `393f42cd6f` `1f4198c705` | Aklys: many new messages, little gain |
| Steeds, the hero's polymorph, price quotes, the Master Key, stasis, ball and chain, tipping, caitiff | Functions not ported yet: they come with their milestones |
| Balance, new features, interface, refactoring | Not fixes: the version move brings them |

## Steps

1. The worktree, the link to `NetHack-5.0.0`, `python3 scripts/upstream.py sync`.
2. `python3 scripts/upstream.py take <sha>... --why "<what it repairs>"`, one call for each row, so that each patch has its own reason. The tool leaves a folder for a conflict; finish it with `--resolved`.
3. `python3 scripts/upstream.py work`: functions, our files, tests, traces, parity rows. `show <sha>` gives the same for one commit.
4. Port, with a test for each row that fails before the change. A row that C can show gets an oracle scenario.
5. Generators: `scripts/extract/c_tables.py`, `gen_rust.py`, `gen_mondata.py`, `c_logic.py --build`, `c_logic.py --messages`, then `scripts/regen-generated.sh`.
6. The oracle, then `scripts/check-all.sh`, the pull request, the merge, the tag `v0.11.2`, and release notes that begin with `python3 scripts/upstream.py notes`.
7. Delete this file in the same pull request, and move what is left of it to issue #44.

## What v0.11.1 taught

- Set `NETHACKED_ORACLE` for `build.sh`, `record.py`, `stops.py` and `check-all.sh`; without it they use plain 5.0.0. Use a new folder, `~/.cache/nethacked-oracle-up2`: M6b works with `~/.cache/nethacked-oracle-up`.
- To see what the new C changes, record with the same kit on the old C and on the new one and compare the two. Do not compare with the stored traces: older ones lack `# seed:`.
- A new scenario needs its `@want` line (`test_oracle_record.py`).
- `stops.py --check` rewrites the `.log` files: `git checkout -- tests/oracle/stops` afterwards.
- Do not record and test at once, nor run `test_upstream_diff.py` together with `stops.py`.
- A changed expectation needs a trailer in the commit: `Test-change: <test name>: <reason>`.
- `pre-push` wants a passed `check-all.sh` for that exact commit. Push the tag with `NETHACKED_TAG_PUSH=1`.
- The version is in `crates/*/Cargo.toml`, `Cargo.lock` and `README.md`.
- Write "upstream issue 1748", never NetHack's `owner/repo#number`.

## Done when

`upstream.py check` and `check-all.sh` pass, every taken row has a test or a note that our code was right already, the traces that moved are named with the row that moved them, and v0.11.2 is out with green CI.
