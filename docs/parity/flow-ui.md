# Gap audit: game flow, meta and player-facing UI

Scope: allmain, cmd, end, rip, topten, save/restore, options, pager, invent, do_name, botl, insight, rumors, questpgr, mail, calendar, u_init, role (+ dungeon.c overview, o_init discoveries, exper/attrib where they show up in the UI).
C tree: the NetHack 5.0.0 `src/` tree. Rust tree: `crates/*`, `web/play/play.js`.
Frontends checked: TUI (`crates/nethacked-tui/src/{keys.rs,main.rs}`), web (`web/play/play.js` + `crates/nethacked-wasm/src/lib.rs`). Agent/MCP/JSON-RPC APIs (`crates/nethacked-agent`) are mentioned only where they are the only route to a feature.
Audit date: 2026-10-05, main @ cdd7f2d.

Status key: PRESENT = works for the player as in C; PARTIAL = exists but reduced/different; MISSING = not reachable by a player; UNSURE = could not confirm.

Counts: PRESENT 39, PARTIAL 53, MISSING 70, UNSURE 0 (162 rows; a few rows carry an UNSURE note about one detail).

## A. Command table (cmd.c `extcmdlist[]`, cmd.c:1673)

TUI keys: `crates/nethacked-tui/src/keys.rs:127-180`. Web keys: `web/play/play.js:115-119,505-522`. Sim actions: `crates/nethacked-sim/src/actions/mod.rs:34-132`.

| Feature | C reference | NetHackED status | Evidence | Player impact |
|---|---|---|---|---|
| `#` extended command | cmd.c:493 doextcmd | 🟡 PARTIAL | `#` is a TUI local key (keys.rs:22): `run_extended` (app.rs:139) reads a name and runs `command_for_name` (keymap.rs:29), unknown names get `unknown_command_text` (keymap.rs:97); web `startExt`/`extKey` (prompt.js:144,150) through `command_for_name_json` (wasm/command.rs:151) | Open from the October run: UI01-CONFIG-COMMANDS; the browser takes any name through `command_for_name_json`. Names the engine does not run show the engine's unknown-command text, and `M-?` (list of extended commands) is not offered |
| `M-?` list extended commands | cmd.c:562 doextlist | ❌ MISSING | no match for grep `extlist` | No way to discover commands |
| `#adjust` (M-a) | invent.c:5033 doorganize | 🟡 PARTIAL | `agent/arms/stacks.rs` `adjust`; `sim/invent/adjust.rs` `doorganize`, `adjust_letters`, `adjust_split`; `i18n/invent.rs`; `stack_commands` (`adjust_asks_what_the_trace_asks`); `adjust_tests`; tui `flow_tests` (`hash_adjust_takes_any_key_and_keeps_its_case`); web `play/flows.mjs` | The engine moves, swaps, collects, merges and splits stacks with C's lines, and the command asks as C does in both frontends: the object with a count, the letter, the list of the letters in use, five tries; open: the option `fixinv` (M8) |
| `#annotate` (M-A) | do_name.c donamelevel | ❌ MISSING | no match for grep `annotate` | Cannot label levels |
| `a` apply | apply.c doapply | 🟡 PARTIAL | `Command::Apply` (command.rs:39) runs `item_arm` with the `APPLY` filter (arms.rs:35, filters.rs:41), the same item prompt in both frontends; key `a` (generated/commands.rs:10) | Every item counts as identified, and a hallucinated banana is not downplayed |
| `^X` attributes | insight.c:2009 doattributes | ❌ MISSING | no match for grep `doattributes\|enlighten` in frontends | No character sheet |
| `@` autopickup toggle | options.c:9295 dotogglepickup | ❌ MISSING | no match for grep `autopickup` | No autopickup at all |
| `C` / `#call` | do_name.c:499 docallcmd | 🟡 PARTIAL | `agent/arms/naming.rs` `call_or_name`; `sim/naming.rs`; `naming_commands` (`the_trace_naming_is_replayed`); tui `flow_tests` (`big_c_names_a_type_and_a_line_of_spaces_takes_the_name_away`); web `play/flows.mjs` | C's menu, its questions and refusals in both frontends: an object, its type, a type on the floor, a type of the discoveries; a line of blanks takes a name away. open: monsters (M5), the note on a level (M8) |
| `Z` cast | spell.c docast | 🟡 PARTIAL | `Command::Cast` (command.rs:53) runs `cast` (arms.rs:244): spell menu (arms.rs:265), then a direction; key `Z` (generated/commands.rs:14) | the menu shows names only (no level/fail columns); Cancel at the direction is Refused `""`, while C releases the energy; terminal side ready (One menu drawn, unit-tested), not run in a pty; the browser picks a spell from the menu, then a direction |
| `M-c` / `#chat` | sounds.c dotalk | ❌ MISSING | no match for grep `chat` | Cannot talk to priests, shopkeepers, Oracle |
| `v` chronicle | insight.c:2532 do_gamelog | ❌ MISSING | no match for grep `gamelog\|chronicle` | No journal of major events |
| `c` close door | lock.c doclose | ✅ PRESENT | `Command::Close` runs `toward` (arms.rs:50) and asks a direction; key `c` (generated/commands.rs:17) | Wrong door may close |
| `#conduct` (M-C) | insight.c:2081 doconduct | 🟡 PARTIAL | TUI `#conduct` modal with 8 conducts, read from the world directly (app.rs:147, modals.rs:18); `conduct` has no `Command` (keymap.rs:27-29); key `M-C` (generated/commands.rs:18); web none | Fewer conducts than C; web cannot view; `#conduct` modal with 8 conducts, read from the world directly, not through the engine; `M-C` is not bound |
| `#dip` (M-d) | potion.c dodip | 🟡 PARTIAL | `parse_action` `dip` only in agent API (agent/commands.rs:169, `parse_dip` :75); no `Command` for it (command.rs:25-68); key `M-d` (generated/commands.rs:20) | Not reachable from either frontend |
| `>` down | do.c dodown | ✅ PRESENT | `Command::Down` (command.rs:287); key `>` (generated/commands.rs:21, `DIRECTION_KEYS` :183) | - |
| `d` drop | do.c dodrop | ✅ PRESENT | `agent/arms/stacks.rs` `drop_item`; `sim/actions/drop.rs` `drop_gold`; key `d`; `purse_tests`; `purse_commands` (`the_trace_purse_is_replayed`) | gold leaves the purse as one object, a part of it with C's draw |
| `D` droptype | do.c doddrop | ❌ MISSING | no key for `D` | No multi-drop |
| `e` eat | eat.c doeat | 🟡 PARTIAL | `Command::Eat` runs `eat` (arms.rs:92, floor food not offered); key `e` (generated/commands.rs:24) | The floor food/corpse question `There is X here; eat it?` is not asked |
| `E` engrave | engrave.c doengrave | 🟡 PARTIAL | `Command::Engrave` runs `engrave` (arms.rs:177): text prompt, always the dust (arms.rs:175); key `E` (generated/commands.rs:25) | Always writes in the dust: the item's medium, "add to the current engraving?" and the `u_can_engrave` checks are not ported |
| `#enhance` (M-e) | weapon.c enhance_weapon_skill | ✅ PRESENT | agent `Command::Enhance` (command.rs) from `#enhance` and `M-e` (keymap.rs); arm `arms/enhance.rs`; TUI `app.rs`, `modals.rs`; web `web/play/prompt.js`; paged pick menu live in both frontends (R-browser, R-terminal); tui `menu_input.rs` `a_long_pick_any_menu_pages_like_tty`; web `web/play/prompt.test.mjs`; agent `weapons_commands.rs` `enhance_menu_picks_a_skill_to_advance` | - |
| `#exploremode` (M-X) | cmd.c enter_explore_mode | ❌ MISSING | no match for grep `explore` in frontends | No discovery mode |
| `F` fight prefix | cmd.c do_fight | ❌ MISSING | `fight` is key `F` (generated/commands.rs:28) with no `Command`; `kick` is `^D` (generated/commands.rs:40) | Cannot force-fight unseen/peaceful |
| `f` fire | dothrow.c dofire | ✅ PRESENT | agent `Command::Fire` (command.rs) runs `fire` in `arms/weapons.rs`; key `f` (keymap.rs); `SimulationWorld::fireassist` (`crates/nethacked-sim/src/throw.rs`); TUI `prompts.rs`; web `web/play/prompt.js`; agent `weapons_commands.rs` `fire_refills_the_quiver_as_dofire_does` (2b812c4, A14), `fire_readies_and_assists_before_it_asks_the_direction` (A13), `a_count_prefix_limits_the_volley_after_fire_assist`, `fire_assist_wields_the_launcher_and_a_count_limits_the_volley` | Moved on: wielded polearm or bullwhip apply (M7, call-clusters U-54, M7-18). |
| `#force` (M-f) | lock.c doforce | ❌ MISSING | no match for grep `force` in sim actions | Cannot force locks |
| `#genocided` (M-g) | end.c list_genocided | ❌ MISSING | registry exists (sim/world.rs:124), no display | Cannot review genocides |
| `;` glance / farlook | pager.c:2329 doquickwhatis | ✅ PRESENT | `Command::Glance` (command.rs:293) runs `glance` (look.rs:41), `farlook` (look.rs:24); key `;` (generated/commands.rs:32) | - |
| `?` help | pager.c:2860 dohelp | 🟡 PARTIAL | TUI key list modal (modals.rs:258, `help_lines` keys.rs:50); web `helpPages` (prompt.js:176) from `help_json` (wasm/command.rs:163), rows from `command_help` (keymap.rs:87); `?` is a TUI local key (keys.rs:21) | Only a key list; no guidebook/option help; key list only, built from the key map; no guidebook or option help |
| `#herecmdmenu` / `#therecmdmenu` | cmd.c | ❌ MISSING | no match | Minor |
| `#history` | pager.c:2961 dohistory | ❌ MISSING | no match | Minor |
| `i` inventory | invent.c:3047 ddoinv | 🟡 PARTIAL | `agent/arms/worn.rs`, `agent/naming.rs` `inventory_menu`; `menus/window.rs` `MenuWindow`; tui `flow_tests` (`i_draws_the_headings_and_any_key_closes_it`, `i_pages_with_the_keys_of_c`); web `play/flows.mjs` | C's menu in both frontends: class headings, the pack's letters, pages with C's keys, the purse's row. open: the actions a pick offers (`itemactions`, M8) |
| `I` inventtype | invent.c:3873 dotypeinv | 🟡 PARTIAL | `agent/arms/typeinv.rs`; `agent/menus/category.rs`; `naming_commands` (`the_inventory_by_type_filters_by_what_is_known`, `unpaid_objects_are_listed_with_their_prices`); `purse_commands` (`the_trace_purse_is_replayed`) | C's menu of classes, curse states and what was just picked up, then its list, with the hero's gold in both; open: a shop's used-up items (M5), the old style interface (M8), `itemactions` on a pick (M8) |
| `#invoke` (M-i) | artifact.c doinvoke | ❌ MISSING | no match for grep `invoke` | Artifact powers unusable |
| `#jump` (M-j) | apply.c dojump | ❌ MISSING | no match for grep `jump` | Knights/jumping boots lose ability |
| `^D` kick | dokick.c dokick | 🟡 PARTIAL | `Command::Kick` runs `toward` (arms.rs:46) and asks a direction; key `^D` (generated/commands.rs:40) | "Kick your steed?" and the no-legs/too-small checks are missing |
| `\` known / `` ` `` knownclass | o_init.c:764 dodiscovered | 🟡 PARTIAL | `agent/arms/naming.rs` `discoveries`, `class_discoveries`; `sim/discoveries.rs`; `naming_commands`; tui `flow_tests` (`backslash_lists_what_is_known_and_a_count_asks_the_order_first`, `the_backtick_asks_the_class_and_lists_it`); web `play/flows.mjs` | C's lists as windows in both frontends, in its four orders, the backtick after a menu of classes. open: the artifacts (M7), the prices that shopkeepers named (M5) |
| `:` look here | invent.c:4371 dolook | 🟡 PARTIAL | trap, feature, engraving and objects match C for a hero who can see; the blind `feel` branches, gas clouds and stairs names after traversal ("to level N", branch) are missing | trap, feature, engraving and objects match C; the blind `feel` texts match C, but a blind `:` passes no time and the reach check is levitation only; gas clouds and stairs names after traversal are missing |
| `#lookaround` | pager.c | ❌ MISSING | no match | Minor |
| `#loot` (M-l) / `#tip` (M-T) | pickup.c doloot / dotip | ❌ MISSING | `PutInContainer`/`TakeFromContainer` exist (actions/mod.rs:44-51) but no frontend key or parse_action name | Containers/bags cannot be used by players |
| `#monster` (M-m) | polyself.c domonability | ❌ MISSING | no match | Poly abilities unusable |
| `#name` (M-n) | do_name.c:199/290 | 🟡 PARTIAL | `agent/arms/naming.rs` `call_or_name`, `name_from_player`; `sim/naming/oname.rs` `do_oname`, `oname`; `naming_commands`; `naming_tests`; tui `flow_tests` (`hash_name_names_one_object`); web `play/flows.mjs` | The same menu as `C`, in both frontends. open: monsters (M5), artifact names (M7) |
| `#offer` (M-o) | pray.c dosacrifice | 🟡 PARTIAL | `Command::Offer` runs `offer` (arms.rs:137, floor corpses not offered); key `M-o` (generated/commands.rs:51); `S` is `save` (generated/commands.rs:77) | the floor food/corpse question `There is X here; eat it?` is not asked; works through `M-o` and `#offer`; Alt may not reach macOS Terminal; only `#offer` is sure |
| `o` open door | lock.c doopen | 🟡 PARTIAL | `Command::Open` runs `toward` (arms.rs:47) and asks a direction; key `o` (generated/commands.rs:52) | the `rnl(20)` resist roll matches C (replay test `oracle_door`); a locked door's autounlock and "Kick it?" prompt, door traps and tiny forms are not ported |
| `O` options | options.c:8796 doset | ❌ MISSING | no in-game options; only CLI `--lang/--seed/--pack` (tui args.rs:18-57), URL `?lang/?seed/?pack` (play.js:3), F2-F4 pixel toggles (play.js:42-45); `options` is key `O` (generated/commands.rs:53) with no `Command` | No in-game settings |
| `^O` overview | dungeon.c:3305 dooverview | ❌ MISSING | no match for grep `overview` in frontends | No dungeon summary |
| `p` pay | shk.c dopay | ✅ PRESENT | `Command::Pay` (command.rs:288); key `p` (generated/commands.rs:57) | - |
| `|` perminv | invent.c | MISSING | no match | Window-port convenience; low |
| `#pray` (M-p) | pray.c dopray | 🟡 PARTIAL | `Command::Pray` runs `pray` with the confirm (arms.rs:227-228); key `M-p` (generated/commands.rs:61); `P` is put-on (generated/commands.rs:63) | the confirm is asked; works through `M-p` and `#pray`; Alt may not reach macOS Terminal; only `#pray` is sure |
| `^P` prevmsg | cmd.c:164 doprev_message | 🟡 PARTIAL | `Command::PrevMsg` (command.rs:291) returns the `messages()` ring (command.rs:273; `push_step` messages.rs:100, `pack_messages` messages.rs:133); TUI `show_prev_messages` (app.rs:194); web `prevMessage` (prompt.js:168); key `^P` (generated/commands.rs:62) | The ring keeps messages, not packed top lines (C keeps the packed lines) |
| `P` puton / `R` remove | do_wear.c doputon / doremring | ✅ PRESENT | agent `Command::PutOn`/`Remove` (command.rs) run `put_on`/`take_off` in `arms.rs`; ring hand `ring_hand` (`arms/m3.rs`); keys `P`, `R` (keymap.rs); TUI `prompts.rs`, `modals.rs`; web `web/play/prompt.js`; `crates/nethacked-sim/tests/accessory_tests.rs` | agent: after armor is worn, `R` lists the armor as candidates and its prompt shows [*] with no letters (T1 gap 3); engine: armor delay does not hold a following `P` (T1 gap 5) |
| `q` quaff | potion.c dodrink | 🟡 PARTIAL | `Command::Quaff` runs `item_arm` with the `DRINK` filter (arms.rs:33, filters.rs:38); key `q` (generated/commands.rs:64) | the fountain/sink question is not asked |
| `#quit` | end.c:90 done2 | 🟡 PARTIAL | TUI `^C` asks `confirm_quit` (app.rs:128; `LocalKey::Quit` keys.rs:23); `Command::Quit` is refused (command.rs:297); `quit` has no key (generated/commands.rs:65); web none | No end-of-game summary after quitting |
| `Q` quiver | dothrow.c dowieldquiver | ✅ PRESENT | agent `Command::Quiver` (command.rs) runs `quiver` in `arms/weapons.rs`; key `Q` (keymap.rs); TUI `prompts.rs`; web `web/play/prompt.js`, `crates/nethacked-wasm/src/command.rs` (`quivercount`); agent `weapons_commands.rs` `item_counts_follow_getobj`, `wield_asks_before_the_quivered_stack`, `quiver_asks_before_the_wielded_and_alternate_weapons`, `quivercount_takes_its_token_in_text`; sim `wield_tests.rs` `wield_one_of_a_quivered_stack` | - |
| `r` read | read.c doread | ✅ PRESENT | `Command::Read` runs `item_arm` with the `READ` filter (arms.rs:34, filters.rs:39); key `r` (generated/commands.rs:67) | - |
| `^R` redraw | cmd.c | ❌ MISSING | `redraw` is key `^R` (generated/commands.rs:68) with no `Command` (keymap.rs:29-69) | Low; resize redraws |
| `^A` repeat / count prefix `n`/digits | cmd.c | 🟡 PARTIAL | digits map to `Command::Count` (keymap.rs:18), built by `count_digit` (count.rs:20) and run by `act_counted` (count.rs:38); `repeat` is `^A` (generated/commands.rs:70) with no `Command` | digits build C's count in both frontends and the next command repeats; `^A` and `n` (number_pad) not bound; a counted command that asks something runs once |
| `m` reqmenu prefix | cmd.c | ❌ MISSING | no match | Minor |
| `_` travel / `^_` retravel | hack.c dotravel | ❌ MISSING | no match for grep `travel` in frontends | Long walks are tedious |
| `#ride` (M-R) | steed.c doride | 🟡 PARTIAL | `Command::Ride` runs `ride` (arms.rs:292); key `M-R` (generated/commands.rs:73) | Works through `M-R` and `#ride`; Alt may not reach macOS Terminal; only `#ride` is sure |
| `#rub` (M-r) | apply.c dorub | 🟡 PARTIAL | `Command::Rub` runs `item_arm` with the `RUB` filter (arms.rs:36, filters.rs:42); key `M-r` (generated/commands.rs:74) | Works through `M-r` and `#rub`; Alt may not reach macOS Terminal; only `#rub` is sure |
| `G`/`g` run/rush, shift-move | hack.c | ❌ MISSING | `run` is `G` (generated/commands.rs:75), `rush` is `g` (generated/commands.rs:76), the `run<dir>`/`rush<dir>` names (generated/commands.rs:149-164) have no `Command` (keymap.rs:68); `L` is the TUI language key (keys.rs:21) | Movement is one step at a time |
| `S` save | save.c:43 dosave | ✅ PRESENT | tui `input.rs` `read_event`, `input/parse.rs`, `app.rs` `end_after_hangup`, `endgame.rs` `end_without_input`; `tests/hangup.rs` (10 tests in a pty); agent `save.rs` `save_bytes` | A closed window, a lost ssh or SIGTERM saves the game as `S` does and ends (a pending question stays in the save); a dead hero runs the end flow without input; a failed save says why on stderr and exits 1. The terminal client reads its own input, so the client does not spin at the end of input.. |
| `s` search | detect.c dosearch | 🟡 PARTIAL | reveals adjacent hidden traps only, never secret doors/corridors (actions/mod.rs:73-98) | Secret doors cannot be found by searching |
| `*` seeall, `"` `[` `=` `(` `)` see-worn | invent.c:4602-4792 | ✅ PRESENT | agent `Command::SeeAll`, `SeeWeapon`, `SeeArmor`, `SeeRings`, `SeeAmulet`, `SeeTools` (command.rs) from keys `*`, `)`, `[`, `=`, `(` and the quote key (keymap.rs), dispatched in `arms/m3.rs`, pages in `arms/worn.rs`; TUI `modals.rs`; web `web/play/prompt.js`; agent `wear_commands.rs` `see_worn_commands_print_cs_lines`, `seearmor_with_nothing_worn_says_noarmor`, `two_rings_and_bare_hands_show_as_c_sorts_them` | Gloves and boots are a "pair of" (`i18n/objnam/xname.rs`). |
| `$` showgold | invent.c:4555 doprgold | ❌ MISSING | gold only on status line | Low |
| `+` showspells | spell.c:2021 dovspell | ❌ MISSING | no key `+`; `known_spells` (sim/world.rs:87) not displayed | Cannot see spells/failure rates |
| `^` showtrap | pager/trap.c | ❌ MISSING | `showtrap` is key `^` (generated/commands.rs:89) with no `Command`; `untrap` is `M-u` (generated/commands.rs:106) | Cannot identify trap type |
| `#sit` (M-s) | sit.c dosit | ❌ MISSING | no match | Thrones unusable |
| `x` swap weapons | wield.c dowieldswap | ✅ PRESENT | `Command::Swap` (command.rs) from key `x` (keymap.rs) plans `ActionAst::Swap` (arms/m3.rs) | - |
| `T` takeoff / `A` takeoffall / `W` wear | do_wear.c | ✅ PRESENT | agent `Command::Wear`/`TakeOff` run `put_on`/`take_off` in `arms.rs`; `Command::TakeOffAll` runs `take_off_all` in `arms/remarm.rs`; keys `W`, `T`, `A` (keymap.rs); TUI `prompts.rs`, `modals.rs`; web `web/play/prompt.js`; `crates/nethacked-sim/tests/wear_tests.rs` (`takeoff_all_order`); engine side: `crates/nethacked-sim/tests/review_wear_tests.rs` `an_interrupted_takeoff_all_continues` (44a20f7, A15), `a_command_waits_for_the_armor_delay` | As C: with a takeoff under way `A` says 'You continue disrobing.' and asks no menu (do_wear.c:3025-3029; agent `arms/remarm.rs` `take_off_all`, test wear_commands.rs `takeoffall_continues_an_interrupted_disrobing_without_menus`). |
| `^T` teleport | teleport.c dotelecmd | ❌ MISSING | no match | Teleportitis control unusable |
| `#terrain` | pager.c doterrain | ❌ MISSING | no match | Low |
| `t` throw | dothrow.c dothrow | ✅ PRESENT | agent `Command::Throw` (command.rs) runs `throw` in `arms/weapons.rs`, plans `ActionAst::Throw{item, shotlimit, dir}` to `SimulationWorld::throw` (`crates/nethacked-sim/src/throw.rs`); key `t` (keymap.rs); TUI `prompts.rs` (count at the prompt); web `web/play/prompt.js`; the count split off the stack and unsplit on cancel (165ea4d): sim `throw_tests.rs` `a_counted_throw_splits_first_and_unsplits_what_is_left`; agent `weapons_commands.rs` `a_counted_throw_splits_the_part_off_and_a_cancel_puts_it_back`, `throw_limits_by_the_count_prefix_never_by_getobjs_count` | - |
| `#turn` (M-t) | pray.c doturn | ❌ MISSING | no match | Priests/Knights lose turn undead |
| `X` twoweapon | wield.c dotwoweapon | ✅ PRESENT | `Command::TwoWeapon` (command.rs) from key `X` (keymap.rs) plans `ActionAst::TwoWeapon` (arms/m3.rs) | - |
| `#untrap` (M-u) | trap.c dountrap | 🟡 PARTIAL | `Command::Untrap` runs `toward` (arms.rs:51) and asks a direction; key `M-u` (generated/commands.rs:106) | No direction prompt; works through `M-u` and `#untrap`; Alt may not reach macOS Terminal; only `#untrap` is sure |
| `<` up | do.c doup | ✅ PRESENT | `Command::Up` (command.rs:286); key `<` (generated/commands.rs:107, `DIRECTION_KEYS` :184) | - |
| `#vanquished` (M-V) | insight.c:2769 dovanquished | ❌ MISSING | no match for grep `vanquished` | No kill list |
| `V` / `#version` | cmd.c | ❌ MISSING | no match | Low |
| `.` wait | cmd.c donull | ✅ PRESENT | `Command::Wait` (command.rs:283); key `.` (generated/commands.rs:112); counts repeat it (agent count.rs act_counted) | - |
| `&` whatdoes / `/` whatis | pager.c:2659 / 2322 | 🟡 PARTIAL | `Command::WhatIs` runs `what_is` (look.rs:47, command.rs:294); key `/` (generated/commands.rs:115); `whatdoes` is `&` (generated/commands.rs:114) with no `Command` | terminal part of `/` done; browser `/` works (menu, Text prompt); `&` has no engine command, so neither frontend binds it; `/` done except the encyclopedia (a word gives `whatis` of its first letter), C's other menu entries (inventory, nearby monsters, objects, traps, engravings), the repeat after a map pick and "More info about" |
| `w` wield | wield.c dowield | ✅ PRESENT | agent `Command::Wield` (command.rs) runs `wield` in `arms/weapons.rs`; key `w` (keymap.rs); `w -` reaches the engine (`commands/m3.rs`); TUI `prompts.rs`; web `web/play/prompt.js` | browser: stack-question prompts not reached live (no stack staged) |
| `#wipe` (M-w) | do_wear.c dowipe | ❌ MISSING | no match | Minor |
| `z` zap | zap.c dozap | 🟡 PARTIAL | direction only; legacy/default action picks first carried wand; [OB01-WAND-ID1](obligations/2026-10-07-ob01-wand-id1/README.md) fixes owned definition identity, while public selection/cancellation remains P11a-S1 | Cannot choose which wand; open from the October run: P11a-C1, P11a-B1, P11a-D1, P11a-A1, P11a-S1-M, P11a-S1-F, P11a-S1-MC, P11a-B1-V3; frontends pending; Esc at the direction steps CancelZapSelection and now says "Never mind." in the locale (no time). In C, zappable() runs first: the charge is spent, `<The wand> glows and fades.` prints and a turn passes; an unzappable wand prints `Nothing happens.` with no direction prompt. |
| Movement hjklyubn + arrows | cmd.c move cmds | ✅ PRESENT | `walk_dir` (keymap.rs:102) over `DIRECTION_KEYS` (generated/commands.rs:174-182); `Command::Move` (command.rs:282) | - |
| Wizard-mode commands (`^W`,`^E`,`^F`,`^G`,`^I`,`^V`, #wiz*) | cmd.c:1673+ | ❌ MISSING | no match for grep `wizmode\|wizwish` | Debug only; agent API has `wish` (agent/commands.rs:134) |
| `!` shell / `^Z` suspend / #saveoptions / #bugreport | cmd.c:5697/5717 | ❌ MISSING | no match | Low (port-level) |

## B. Game flow and endings (allmain.c, end.c, rip.c, topten.c, save.c, restore.c)

| Feature | C reference | NetHackED status | Evidence | Player impact |
|---|---|---|---|---|
| Main turn loop (hero acts, monsters move, timers tick) | allmain.c:173 moveloop_core | 🟡 PARTIAL | sim/actions/mod.rs:19-161 `step_player_action` + `process_turn_ticks` | C's per-turn hero steps (regeneration, hunger, exercise, engraving wipe, random monsters) replay against C traces; monster speed and species M5; teleportitis, polymorph, lycanthropy and sounds not yet |
| Welcome message | allmain.c:897 welcome | ✅ PRESENT | TUI custom marketing text (i18n/lib.rs:541-546); web close to C (play.js:49) | - |
| Occupations / interruptible multi-turn actions | allmain.c:691 stop_occupation | 🟡 PARTIAL | `stop_occupation` (sim/occupation.rs:167), called by breath and gaze (sim/monsters.rs:98, :148); a meal and a counted search or wait run move by move (replayed against C traces) | Breath, gaze, theft and spells stop an occupation as in C. Missing: mimics, hiders and sleeping monsters (M5) and rotten food (M7). |
| Death ("You die...") | end.c:1023 done | ✅ PRESENT | `is_dead` flag; TUI "You have died... Press Esc" (i18n:234); web "You die..." then back to role pick (play.js:310-313) | - |
| Death cause / killer string | end.c:188 done_in_by | 🟡 PARTIAL | sim/killer.rs:25 `done_in_by_killer`, ghost form :29, priest form :33; `killer_text` (sim/end.rs:236) | C's killer text ("killed by a jackal") and the ghost and priest forms match C. Missing: shopkeeper names, invisible, named and imitating monsters and the high priest (M5); hallucinated names (M8). |
| Life saving | end.c:707 savelife | 🟡 PARTIAL | sim/end.rs:389 `use_up_lifesaver`, :411 `savelife`; sim/moveloop.rs:38 `nomovemsg`, :40 `multi_reason` | C's messages, the amulet use-up, HP and nutrition reset, the monster's remaining attacks, multi=-1, nomovemsg and multi_reason match C. Missing: the sickness cure (M7) and releasing a holder (M5). |
| DYWYPI disclosure (inventory, attributes, vanquished, genocided, conduct, overview) | end.c:622 disclose | 🟡 PARTIAL | `agent/ending.rs` `disclose` calls `identify_at_end`; `ending_api.rs` `the_disclosure_and_the_dumplog_list_the_identified_pack_by_class` | The pack is identified before the questions and listed by class as C's `display_inventory` does; open: status and attributes sections missing |
| Tombstone (RIP) | rip.c:86 genl_outrip | ✅ PRESENT | `tombstone` (agent rip.rs:51) in the end flow (ending.rs `disclose`); terminal endgame.rs, browser prompt.js `disclose`; checked against a C trace in ending_api | - |
| Score calculation and high-score list | topten.c:628 topten, :946 outentry | 🟡 PARTIAL | agent/valuables.rs:106 `final_points` (set at agent/ending.rs:150); agent/topten.rs:225 `score_page`; agent `final_score` is a benchmark metric (agent/arena.rs:953) | The valuables in the score (gems and amulets, containers searched, sorting, "(worth ...)" lines) and the list in both frontends match C. Missing: artifact points (M7) and pets that escape with the hero (M5). |
| Ascension ending | end.c done(ASCENDED) | 🟡 PARTIAL | sim emits `GameEvent::Victory` (actions/religion.rs:211-219); TUI and web ignore it (no match for grep `Victory` in tui/wasm/play.js) | the ending is C's, but it is reached by the DL1-with-Amulet shortcut until the Planes (M6) |
| Escape the dungeon (up stairs on DL1) | do.c goto_level / end.c ESCAPED | ✅ PRESENT | `doup` asks "Still climb?" of every client (sim question/climb.rs); up on DL1 ends as `EndHow::Escaped` (actions/stairs.rs:1184, end.rs) | - |
| Quit flow | end.c:90 done2 | ✅ PRESENT | TUI confirm then exit (main.rs:772-794); web only by reload | - |
| Bones on death in a real game | bones.c savebones (called from end.c) | 🟡 PARTIAL | `save_bones` exists (sim/bones.rs:30) but called only from agent bones client (agent/bones/mod.rs:28) | Normal TUI/web deaths leave no bones (UNSURE for agent-driven play) |
| Save game | save.c:43 dosave | ✅ PRESENT | `Command::Save` runs `ask_save` (command.rs:295, save.rs:98); `save_bytes` (save.rs:47) writes the versioned envelope | - |
| Restore game | restore.c:806 dorecover | ✅ PRESENT | `AgentSession::restore` (save.rs:67) checks the envelope and returns the session with the greeting | - |
| Dumplog | end.c:545 dump_everything | 🟡 PARTIAL | `agent/ending.rs` `inventory_page`; `ending_api.rs` `the_disclosure_and_the_dumplog_list_the_identified_pack_by_class` | The dumplog inventory is the identified pack by class in C's menu shape; open: caster's spell lines (M7); gamelog and start time (M8) |

## C. Inventory, status line, look, naming (invent.c, botl.c, pager.c, do_name.c)

| Feature | C reference | NetHackED status | Evidence | Player impact |
|---|---|---|---|---|
| Fixed inventory letters | invent.c:694 assigninvlet | ✅ PRESENT | `sim/invent/letters.rs` `assigninvlet`, `inv_letter`; `stacks_tests` (`a_letter_returns_to_its_object`, `the_53rd_object_is_a_hash`) | An object keeps its letter while she carries it and gets it back when it returns; `#adjust` is its own row |
| Inventory grouped by class with headers | invent.c:3474 display_inventory | ✅ PRESENT | `sim/invent/show.rs` `display_pickinv`; `sim/memory.rs` `obj_to_glyph`; `agent/naming.rs` `inventory_rows`, `inventory_menu`; `invent_show_tests`; `look_unknown_names.rs`; `command_api.rs`; tui `flow_tests` (`i_draws_the_headings_and_any_key_closes_it`); web `play/flows.mjs` | The engine and the command API give C's list: headings, letters, the purse's `$` row, `doname`, C's colors (gray for an unseen potion, gem or spellbook, a corpse in its species' color), a menu that takes no pick (`MenuMode::None`) or one line; both frontends draw it, GraphQL, MCP, JSON-RPC and wasm carry the rows |
| Quantity/stacks in inventory | invent.c / objnam.c | ✅ PRESENT | `i18n/weapons/objnam.rs` `prinv`; `sim/wield/names.rs` `prinv`; `stacks_tests` (`stack_merge_replays_up_to_its_adjust`) | Stacks show and keep their count: "3 daggers", "(3 in total)" |
| BUC/enchantment shown only when known | objnam.c doname | ✅ PRESENT | `i18n/objnam/doname.rs`, `doname_uk.rs`; `sim/invent/show.rs`; i18n `objnam` tests, `invent_show_tests` | Both frontends draw the `doname` line of the engine, which tells the curse state, the enchantment and the charges only when `bknown` or `known` is set |
| Unidentified appearances in inventory | objnam.c xname | ✅ PRESENT | `i18n/objnam/xname.rs`, `xname_uk.rs`; `look_unknown_names` (`carried_unknown_types_keep_their_looks_in_every_row`), `no_true_names_tests` | An unknown type shows its look in the pack, in every menu, on the floor and in the messages, in both languages |
| "(weapon in hand)" / worn tags | objnam.c doname | 🟡 PARTIAL | TUI "in hand" tag only (main.rs:360-364); web none; no "(being worn)" | Cannot tell what is worn |
| Unpaid item cost in inventory | invent.c:3700 dounpaid | 🟡 PARTIAL | web shows unpaid cost (play.js:269); TUI no | TUI shoppers lack prices |
| Item pick-up menu for piles | pickup.c pickup | 🟡 PARTIAL | `sim/pickup.rs` `dopickup_some`, `menu_pickup`; `agent/arms/stacks.rs` `pick_up`; `pickup_tests`, `stack_commands`; tui `flow_tests` (`comma_picks_from_a_pile_that_is_longer_than_a_page`); web `play/flows.mjs` | `,` lists the pile in both frontends, with pages and a count before a letter; the list is one command. open: the options `autopickup` types and `menustyle` (M8) |
| Status: name and title | botl.c:48 do_statusline1 | ✅ PRESENT | agent status.rs status_lines; terminal render.rs, browser statusJson | - |
| Status: St Dx Co In Wi Ch | botl.c:48 | ✅ PRESENT | agent status.rs status_lines; terminal render.rs, browser statusJson | - |
| Status: alignment | botl.c:48 | ✅ PRESENT | TUI 3-letter (main.rs:1164-1165); web full (play.js:207) | - |
| Status: Dlvl | botl.c:101 | ✅ PRESENT | main.rs:1218; play.js:217 | - |
| Status: $ gold | botl.c:101 | ✅ PRESENT | main.rs:1220; play.js:217 | - |
| Status: HP(max) | botl.c:101 | ✅ PRESENT | main.rs:1222; play.js:213 | - |
| Status: Pw(max) | botl.c:101 | ✅ PRESENT | main.rs:1225; play.js:214 | - |
| Status: AC | botl.c:101 | ✅ PRESENT | main.rs:1228 | - |
| Status: Xp level / Exp points | botl.c:101; exper.c:300 newexplevel | ✅ PRESENT | agent status.rs status_lines; terminal render.rs, browser statusJson | - |
| Status: T turn counter | botl.c:101 | ✅ PRESENT | main.rs:1231; play.js:217 | - |
| Status: hunger | botl.c:101 | ✅ PRESENT | sim/helpless.rs:61 `fainted`, :67 `multi_reason`; agent status.rs:207 "Fainted" (`status_lines` :59); i18n/status.rs:68 (Ukrainian); terminal render.rs, browser statusJson | Fainting, the "Fainted" status word (English and Ukrainian) and regaining match C. The faint mechanics themselves are tracked in hero.md "Hunger states". |
| Status: encumbrance (Burdened...) | botl.c:101 | ✅ PRESENT | agent status.rs status_lines; terminal render.rs, browser statusJson | - |
| Status: conditions (Blind, Conf, Stun, Hallu, Ill, FoodPois, Lev, Fly, Ride...) | botl.c condition flags | 🟡 PARTIAL | agent status.rs status_lines; terminal render.rs, browser statusJson | terminal: Strngl and Fly not staged live; browser: Strngl and Fly not staged live; core does not track FoodPois, TermIll or Deaf |
| Map memory (remembered tiles out of sight) | display.c (shown via botl/map) | ✅ PRESENT | TUI and web draw only currently visible cells (main.rs:983-986; agent/ascii.rs:39-41) | - |
| Monster glyphs | drawing.c / display | ✅ PRESENT | glyph = first letter of monster name, lower-cased (main.rs:990-997; agent/ascii.rs:27-33) | - |
| "You see here X" on stepping onto items | invent.c:4150 look_here | 🟡 PARTIAL | matches C check_here (engraving on an empty square, feature line, pile limit); the blind branches are missing; the 2–4 object list is a C window but arrives as message lines and goes to ^P | - |
| Farlook / `;` / `/` / `:` | pager.c:657 lookat, :1673 do_look | 🟡 PARTIAL | `agent/look.rs` `screen_description`, `farlook`; `sim/pager.rs` `look_at_object`; `farlook_commands` (`the_trace_farlook_is_replayed`, `a_hallucinating_hero_is_told_what_she_sees`); `look_api` | an object is named as the map shows it, with C's draws ("a potion" for an unseen stack, the random object of a hallucinating hero, "embedded in a wall"), and a client's look under its cursor draws nothing; open: race in the self description and the '@' "or you" entry (the world does not keep the race), bogus monster names (M7), statue glyphs, a pet's own name, sleeping and trapped notes, "[seen: ...]", blind wording, ice condition, the map cursor's own lines (F75, M8) |
| Name a monster / pet | do_name.c:199 do_mgivenname | ❌ MISSING | no match | - |
| Name an object / artifact naming | do_name.c:290 do_oname | 🟡 PARTIAL | `sim/naming/oname.rs` `do_oname`, `oname`; `naming_tests`, `naming_commands` | `#name` and `C` give one object a name, with C's questions and the length cap. Moved on: the names that make an artifact, and C's slip of the hand at the name of one that exists (M7) |
| Call an object type | do_name.c:636 docall | ❌ MISSING | no match | Cannot track unidentified types |
| Character name entry | role.c plnamesuffix / askname | ❌ MISSING | TUI uses role name as hero name (main.rs:191-200); web fixed `STR.hero` (play.js:378) | Players cannot name their hero |

## D. Insight, text content, calendar (insight.c, rumors.c, questpgr.c, mail.c, calendar.c)

| Feature | C reference | NetHackED status | Evidence | Player impact |
|---|---|---|---|---|
| Enlightenment / attributes screen | insight.c:383 enlightenment | ❌ MISSING | potion item list mentions "enlightenment" (actions/items.rs:512) but no display routine | Potion/wand of enlightenment shows nothing; open from the October run: UI04-CONFIG-INPUTS, UI04-zap-messages |
| Conduct display | insight.c:2089 show_conduct | 🟡 PARTIAL | 8 conducts (TUI main.rs:432-441); C tracks more (weaponless, foodless, sokoban, elbereth, ...) | Fewer challenges tracked |
| Achievements | insight.c:2243 show_achievements | ❌ MISSING | no match for grep `achievement` | - |
| Dungeon overview | dungeon.c:3305 dooverview | ❌ MISSING | no match | - |
| Discoveries list | o_init.c:764 dodiscovered | 🟡 PARTIAL | `agent/arms/naming.rs` `discoveries`; `sim/discoveries.rs` `dodiscovered`; `naming_commands`; `discoveries_tests`; tui `flow_tests`; web `play/flows.mjs` | `\` shows C's list as a window in both frontends; MCP, JSON-RPC, GraphQL and wasm carry its rows; open: the artifacts (M7) |
| Fortune cookies / rumors | rumors.c:117 getrumor, :529 outrumor | ❌ MISSING | no match for grep `rumor\|fortune\|cookie` | No rumors |
| Oracle consultations | rumors.c:697 doconsult, :641 outoracle | ❌ MISSING | no match for grep `doconsult\|oracle` (only a comment, actions/movement.rs:38) | Oracle is useless |
| Quest text (leader, nemesis, home messages) | questpgr.c:640 com_pager, :646 qt_pager | 🟡 PARTIAL | short one-line messages only (i18n/lib.rs:1141-1180, 1531) | No quest story text |
| Level entry messages (special levels) | questpgr.c:671 deliver_splev_message | ❌ MISSING | no match | - |
| Mail daemon / scroll of mail | mail.c:461 ckmailstatus, :763 readmail | ❌ MISSING | no match for grep `mail` outside armor names | Not relevant on most ports; low |
| Full moon luck (+1) and message | calendar.c:191 phase_of_the_moon; allmain/u_init | ❌ MISSING | comment "moon phase / Friday 13th are not tracked" (sim/world.rs:572) | No full-moon luck |
| New moon (hearing cockatrice risk) | calendar.c:191 | ❌ MISSING | same | - |
| Friday 13th luck (-1) | calendar.c:206 friday_13th | ❌ MISSING | same | - |
| Night / midnight effects (undead, werecreatures) | calendar.c:215/223 night, midnight | ❌ MISSING | no match for grep `midnight\|night()` | - |

## E. Character creation and starting kit (role.c, u_init.c)

| Feature | C reference | NetHackED status | Evidence | Player impact |
|---|---|---|---|---|
| All 13 roles | role.c roles[] | 🟡 PARTIAL | 9 roles; no Caveman, Priest, Ranger, Samurai (data/roles.rs:11-21) | Four classic roles unplayable |
| Race choice | role.c:2177 genl_player_selection | ❌ MISSING | races exist (Human, Elf, Dwarf, Gnome, Orc; data/roles.rs:26-33) but each role has one fixed race (tui main.rs:186-268; play.js:99-109) | Cannot play e.g. an elf wizard |
| Gender choice | role.c:2177 | ❌ MISSING | fixed per role in TUI (main.rs:186-268); web always female (wasm/lib.rs:97) | No gender choice |
| Alignment choice | role.c:2177 | ❌ MISSING | fixed per role (main.rs:186-268; wasm/lib.rs:100) | No alignment choice |
| Random character (`*`) | role.c | 🟡 PARTIAL | web `*` picks random role (play.js:420); TUI none | - |
| Role/race compatibility rules | role.c:1235 rigid_role_checks | ❌ MISSING | no validation (combinations fixed in code) | - |
| Starting inventory per role | u_init.c:1301 ini_inv | ✅ PRESENT | `sim/u_init.rs` (`ini_inv`, `inv_subs`, `ini_inv_use_obj`, starting gold), `sim/mkobj.rs` `mksobj` | the 9 engine roles and the C race substitutions (`kit_fixed_entries_every_role`, `orcish_rogue_kit`, `starting_gold_is_cs`); the Valkyrie's and the Wizard's kits replay five startup traces (`the_kit_is_made_as_c_makes_it`). Moved on: Caveman, Priest, Ranger, Samurai (M7); the kit's first object id (M5, M6; F26) |
| Starting intrinsics/knowledge (pre-identified items, knows_class) | u_init.c:586 knows_class, :1398 u_init_skills_discoveries | 🟡 PARTIAL | `sim/u_init/knows.rs` (`knows_object`, `knows_class`), `sim/u_init.rs` `discover_kit_object` | known types equal C's for the Valkyrie and the Wizard (`valkyrie_start_knowledge`, `wizard_start_knowledge`); open: the four roles the engine does not have (M7) |
| Starting pet (kitten/little dog/pony) | u_init.c / dog.c makedog | ❌ MISSING | `spawn_starting_pet` exists (data/roles.rs:422) but nothing calls it (grep `spawn_starting_pet` only finds its definition and re-export) | Hero starts without a pet |
| Starting attributes (init_attr) | attrib.c:723 init_attr | ❌ MISSING | no attribute fields | - |
| Starting spells | u_init.c | 🟡 PARTIAL | Wizard force bolt, Healer cure light wounds (sim/world.rs:190-195); C gives Priest/Monk etc. their spells | - |
| Starting skills | u_init.c / weapon.c skill_init | ✅ PRESENT | data/roles.rs:243 starting_skills; `sim/skills/mod.rs` `skill_init`; `crates/nethacked-sim/tests/skills_tests.rs` (`new_valkyrie_skills`) | - |

## F. Options (options.c, player-visible only)

| Feature | C reference | NetHackED status | Evidence | Player impact |
|---|---|---|---|---|
| In-game options menu | options.c:8796 doset | ❌ MISSING | no `O` key | - |
| autopickup / pickup_types | options.c | ❌ MISSING | no match | - |
| number_pad | options.c | ❌ MISSING | vi keys only, arrows for cardinals (keys.rs:131-138) | No numpad diagonals |
| Language | n/a (NetHackED extra) | ✅ PRESENT | TUI `L`/`\` toggle (keys.rs:132), `--lang`; web `?lang=uk` | Extra feature, but steals `\` (discoveries) |
| Seed / rule pack selection | n/a (extra) | ✅ PRESENT | `--seed`, `--pack` (main.rs:1300-1329); URL params (play.js:376-379) | Extra |
| Display settings (pixel system/palette/effects) | n/a (extra) | ✅ PRESENT | F2-F4, stored in localStorage (play.js:398-404) | Extra |
