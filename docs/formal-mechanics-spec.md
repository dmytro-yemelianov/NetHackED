# NetHack & NetHackED Formal Mechanics Specification

The game-independent [ownership model](ownership-proof-map.md) now formalizes heterogeneous owner state, gated atomic publication and authenticated derived queries. Independent typed/blob owner storage, pure command preparation and sealed multi-owner publication are implemented in nethacked-owners (`nethacked-owners`, removed by M5c D0, F192; in git before 35e793e3). Publication uses a common visibility gate, fresh authority checks and typed workflow cleanup; native adapter purity and alias exclusion remain trusted assumptions. Compatible live Wasm behavior and authenticated derived-query caches are implemented in the O4a API (`nethacked-owners`, removed by M5c D0, F192; in git before 35e793e3). Retained workflow/timer execution, authenticated recorded inputs, and entity-free/equipment composition are implemented and reviewed in the O4b integration (`nethacked-owner-services`, removed by M5c D0, F192; in git before 35e793e3). Concrete restoration (M4d) and full ownership/alias correspondence remain pending; these proofs do not establish NetHack behavior parity.

This document provides the formal mathematical specification for core NetHack mechanics, cross-referencing the verified **Lean 4 formalization** in [NetMechanics/](../NetMechanics/) with the legacy C implementation in `NetHack-5.0.0/`.

---

## Known divergences from NetHack C

The Lean models and the Rust engine are simplified abstractions of NetHack mechanics and are **not** a faithful transcription of NetHack 5.0. The formulas in this document describe the models, and in several places they differ from the C source. Known divergences:

- **Random item initialization**: (M4 Z1 removed the data crate's item generator and the pack key `initialization`; the sim's `mkobj` makes objects now. Where the text below speaks of owned profiles, represented container contents or their bounds, it describes the removed code.) ordinary-room class proportions use the extracted C tables; within-class selection uses owned definitions and weights, including custom definitions without canonical IDs. Built-ins use canonical C ID order, then custom definitions retain pack Vec order. Explicit zero weights and artifact identities are excluded. Omitted legacy compiled-pack weights inherit extracted canonical-ID probabilities only for room selection; omitted custom weights remain zero. Serialization preserves omission versus explicit zero without adding a provenance field. Empty or overflowing pools consume no kind draw and do not retry another class; the room continuation draw remains unchanged. Ordinary-room items sample supported C BUC/enchantment/charges branches and weapon quantity/poison plus represented gem/rock stack quantities from owned profiles. Chest, large box, sack, oilskin sack, holding bag and ice box generate represented contents through owned C-order class/kind weights; chest/box lock/trap/obvious-trap state, coin quantities, rock replacement and holding-bag sanitization are supported. Containment survives saves; effective weight sums descendants with blessed/uncursed/cursed holding-bag scaling. Explicit factories and definitions without profiles retain fixed defaults. Ordinary-room weapon/armor generation applies C existing-object artifact chances after supported BUC/spe/poison draws, using all previously created artifacts (including destroyed ones). Owned artifact metadata follows extracted C order and filters existence, nogen, unique bases, gift value and role before matching base; selection consumes a draw even for a singleton, and none for an empty pool. Conversion records canonical ART identity, uses the owned artifact name, resets erosion, conditionally adds gen_spe within [-10,10), and marks Grimtooth permanently poisoned. Arena history registers explicit/scripted/quest/bones/imported artifacts, persists across destruction and saves, and includes cached levels; legacy identities recover only through owned canonical definitions. Container children disable artifacts; explicit inventory remains RNG-free. Divine gifts, naming/wishing, artifact powers and role-specific hack_artifacts remain unimplemented. Ice boxes draw up to 20 corpses with typed canonical/custom species identities, owned extracted body weights and C undead conversion, keeping their elapsed age at zero during generation. Corpse age advances once per world turn in active and cached levels and freezes only when the corpse is directly inside an ice box. A sack inside an ice box does not freeze its corpses; moving an enclosing container does not change descendant timers. Selected corpse transfers cancel or resample timers at the direct ice-box boundary, using saved species for thaw norevive policy and body species for timeout sampling. Species and cannibalism race are distinct; death corpses use the same owned payload factory. Corpse selection uses actual level/hero geography and genocide filtering in C's level-appropriate branch, then C's uniform canonical common-species fallback. Pathological fallback rejects at most 256 draws before selecting the first eligible canonical species without a draw; 50 no-corpse results fall back to the owned human definition. Supported corpse creation samples initial gender and timeout in C order, applies final species/sex and supported saved-traits overrides, and installs an ordered start/cancel stream through one persisted timer owner. Due rot timers delete ordinary childless corpses and clear references; old saves migrate scheduling only when the timer owner is absent, while an explicit empty owner is authoritative. Ordinary Troll timers now attempt actual revival with adjusted-level detached initialization, C placement search and saved-traits restoration; failure samples a fresh rot timeout. Successful revival consumes one corpse unit, preserving remaining stack references and timer serial effects. Broader revival families, glob timers, corpse-with-contents burial, broader Rider/hiding/shop/mextra effects, other species payloads (egg/tin/figurine/statue), nutritional effects beyond existing food state, food variants, candle/lamp fuel, erosion/grease and role-specific extras remain incomplete; their omitted draws mean this is a partial `mksobj_init` port. Generation is bounded at depth 8 or 1024 records (empty contents without further count draws); pathological cancellation replacement retries stop at 64, then select the first surviving safe canonical wand without extra draws, or omit the child if no safe kind survives. Carried coin records preserve quantity; currency-account conversion remains separate. Weapon stack weight is represented; firing/splitting a stack and applying generated poison damage remain separate mechanics.
- **Item definition identity (OB01-WAND-ID1)**: factories store canonical C symbols or normalized custom definition keys separately from display/artifact names. Optional identity survives initialization, active/cached saves and local/remote bones; missing legacy identity preserves omission and existing behavior. Existing public Zap resolves explicit identity through the owned Ruleset, so renamed canonical create-monster wands and owned overrides retain their definition. An explicit unavailable identity logs `You cannot zap that wand: its definition is unavailable.` before charge/RNG/time/scheduler/target/effect changes. This reviewed prerequisite does not implement public wand selection, signed charges/wrest/dust, backfire, direction cancellation or full effects; those remain the P11a successors. Native continuation and old-pack/schema/hash fixtures pass; see the [unit record](parity/obligations/2026-10-07-ob01-wand-id1/README.md).

* **Explicit wand selection backend**: [P11a-S1](parity/obligations/2026-10-07-p11a-selected-wand/README.md) adds native/shared-parser selected-wand and selection-cancel actions. The complete direct-carried inventory index is validated before optional captured generational identity, wand class and owned definition, before charge/effects. Ready/reconciled refusal/cancellation preserves RNG/time/scheduler apart from message logs. Legacy first-wand Zap/defaults remain unchanged. Fresh1,021 tests/all3 frozen goldens/all12 gates pass; independent semantic and one-line lint-delta reviews pass. Interactive menus, machine inventory/schema adapters, signed charges/wrest/backfire, charged direction continuation and preflight/unpaid remain explicit successors. This closes no full wand family.

* **Signed wand-charge prerequisite**: [P11a-C1-API1](parity/obligations/2026-10-07-p11a-charge-api1/README.md) adds a pure prescribed-draw signed-charge API with typed input errors. Positive charges decrement once without RNG, negatives stay unzappable, and zero requires a draw in 0..120 (zero wrests to -1; others retain zero). Native integration uses it for existing positive charges only, preserving selection, effects and time. Public positive boundaries and active/cached modern/old-save continuation pass independent review. Native zero/negative activation, billing/lifetime, backfire/exercise/halfphys, preflight/direction and frontend successors remain required; no full wand-family closure.
* **Monster attacks (simplified C `mattacku`/`mattackm`)**: monsters resolve their C `mattk[]` hand-to-hand slots (claw, bite, kick, touch, weapon) in order with `tmp > rnd(20 + i)` and `d(n, d)` damage (`mhitu.c:768-912`, `mhitm.c:375-441`), but: (a) only AD_FIRE/AD_COLD damage is zeroed by resistance; every other AD type deals its dice as physical damage without its side effect (poisoning `rn2(8)`, level drain, slow, stun, stoning, AD_SAMU theft, paralysis), and magic cancellation (`mhitm_mgc_atk_negated`'s `rn2(10)`), item destruction (`rn2(20)`), knockback and the undead midnight double damage are not modelled (their draws are skipped); (b) monsters wield no weapons, so AT_WEAP adds no `hitval`/`dmgval` and never throws at range; (c) the to-hit omits the helpless/confused `+4`, invisible/blind and trapped `-2`, and the elf-vs-orc `+1`; (d) AT_MAGC is not `castmu`/`buzzmu`; only the summon/curse spellcaster abilities act, on their own cooldowns, for the master lich, Dark One, Thoth Amon and Wizard of Yendor. An adjacent caster resolves its hand-to-hand slots and then its spell ability in the same round (C `castmu` is a slot of the `mattacku` loop, `mhitu.c:926-931`); Thoth Amon's claw (slot 3, after his two AT_MAGC slots) therefore resolves before his spell instead of after it. A caster 2..6 tiles away on its cooldown turn casts instead of moving; (e) actor records persist owned species identity; renamed canonical/custom actors resolve their owned attack definition by identity, with name lookup retained for legacy migration; an unresolved actor attacks once with a `d(1, 6)` claw; (f) breath (AT_BREA, `breamm` `mthrowu.c:1093`): a breather in range of the hero (`dist2 <= BOLT_LIM * BOLT_LIM`, `monmove.c:540`) but not adjacent draws `mattacku`'s `AC_VALUE(u.uac)` (`rnd(-u.uac)` when `u.uac < 0`, `mhitu.c:709`) before the breath check, before rather than after its move; the ranged `mattacku` calls of other monsters (AT_WEAP `thrwmu`, monsters that did not move) are not modelled, so their `AC_VALUE` draw is skipped. The breath fires at a lined-up hero 2..7 tiles away on `rn2(3)`, hits per `zap_hit` and deals `d(n, 6)` (resisted by fire/cold resistance; a fire breath burns away sliming even when resisted, `zap.c:4432`), and after breathing at the hero `!rn2(3)` sets the `mspec_used` cooldown to `8 + rn2(18)` turns (`mthrowu.c:1131-1132`, decremented once per turn as in `mon_regen` `monmove.c:311`), but the sleep-breath `rnd(20)` cooldown extra, beam range `rn1(7,7)`, bounces and the reflected ray's return path are not modelled (a reflected breath hurts no one; every breather resists its own element); (g) Medusa's gaze (C `m_respond_medusa`, `mon.c:4109-4118`, run in `dochug` before the move and attack phases, `monmove.c:753`) fires when she is within 4 tiles in a clear line (C: whenever `couldsee`), then she moves or resolves her W/C/B melee slots in the same turn (`mattacku` skips her AT_GAZE slot, `mhitu.c:832-836`); the gaze keeps its 30-damage approximation instead of stoning, and the floating eye's passive paralysis (`passive`, `uhitm.c:5865`) is not modelled.
* **Bare-handed damage**: bare-handed base damage draws $R \in [1, 2]$ (or $R \in [1, 4]$ for Monk martial arts) per C `uhitm.c:847`, but the skill damage bonus uses the standard table (Unskilled $-2$) rather than C's $0/{+1}/{+1}/{+2}$, and martial-arts damage doubling is not modelled.
* **Hero weapon damage (simplified C `dmgval`, `weapon.c:216-356`)**: the hero's base weapon damage is only `rnd(oc_wsdam)` / `rnd(oc_wldam)` (drawn only on a hit, as in `hmon_hitmon` after `tmp > rnd(20)`). Omitted terms: (a) the per-weapon extras (`weapon.c:228-295`; e.g. mace/war hammer/flail `+1` vs small, broadsword/morning star `+rnd(4)` vs small, Tsurugi/two-handed sword/dwarvish mattock `+d(2,6)` vs large, halberd `+rnd(6)` vs large); (b) C adds `spe` inside `dmgval` and clamps the result to $\ge 0$ (`weapon.c:297-301`), while NetHackED adds the enchantment with the skill bonus in `melee_damage` and clamps once to $\ge 1$ (`uhitm.c:1505`); (c) the erosion reduction (`weapon.c:344-353`); (d) the blessed-vs-undead/demon `rnd(4)`, axe-vs-wooden `rnd(4)`, silver `rnd(20)` and light-hating `rnd(8)` bonuses (`weapon.c:322-341`), thick-skinned and shade zeroing, and the heavy iron ball weight bonus. C's `martial_bonus()` (`skills.h:81`) covers Samurai and Monk; only Monk gets the `rnd(4)` bare-handed die because NetHackED has no Samurai role.
* **Attribute to-hit scope**: ordinary-form melee includes the C `abon()` strength/dexterity tiers and $+1$ below experience level 3 using stored base attributes, clipped to C effective ranges. Equipment/temporary effective attributes and the distinct polymorphed `adj_lev` formula remain incomplete; the existing polymorph path is preserved. Ordinary stored-strength `dbon()` is connected before the final damage floor ([P04b](plans/2026-10-07-attribute-damage.md)); equipment/temporary strength, twohand/dual scaling and rings remain incomplete. Ordinary capacity and load refusals are connected ([P04c](plans/2026-10-07-attribute-capacity.md)); P09 now connects tier-dependent slowdown to live hero replenishment; independent review passed and final integration passed999 tests, all3 goldens and all12 gates. See [P04a](plans/2026-10-07-attribute-to-hit.md).
* **Temple priest donations**: the NetHackED priest additionally uncurses carried items for an offer of at least $200 \times$ level and grants divine favor $+2$ for any donation that is not refused or a cheapskate offer; neither exists in C `priest.c`. The clairvoyance band (`priest.c:671-680`) and the selfless band's alignment gain / cleansing (`priest.c:706-719`) are not applied (message only).
* **Mysterious Force depth mapping**: C gates the force on `dunlev < dunlevs_in_dungeon - 3` of the real Gehennom (about 20+ levels); NetHackED's Gehennom has 6 levels, so the force is only active at depths 1 and 2 (`do.c:1541-1573`).
* **Mysterious Force RNG and teleport**: the sim draws four random values unconditionally on every Amulet ascent attempt in Gehennom (trigger, push, and counter draws are not consumed lazily as in C), and the same-level outcome teleports the hero to a uniformly random passable, unoccupied tile instead of C `safe_teleds` (`do.c:1555`).
* **Bag of Holding explosion scatter**: surviving contents are dropped at the hero's square; C `scatter()` flies them outward with damage (`pickup.c:2517-2532`).
* **Starting inventories**: the kits are C's (`u_init.c` `ini_inv`: the role's items with their `trspe`, the optional extras, the race's substitutes and the starting gold), made by `mkobj` in `crates/nethacked-sim/src/u_init.rs`. The roles that are not engine roles (Caveman, Priest, Ranger and Samurai; M7) have no kit, and none of what the hero knows from it (`u_init/knows.rs`).
* **Attributes**: all six base attributes are stored in `HeroProgress`; ordinary melee now uses base Strength/Dexterity. Some other consumers still use constants (starvation Constitution and shop Charisma), and equipment/temporary effective-attribute sources remain incomplete. Unchanging is a core polymorph parameter, not a tracked hero property.
* **Worn armor and hero AC**: hero AC follows C `find_ac` (`do_wear.c:2473-2507`) in `crates/nethacked-sim/src/worn/ac.rs`: base AC 10 (`do_wear.c:2475`), the worn armor with C's `ARM_BONUS` (`a_ac` from the C armor table, `objects.h:445-725`, plus `spe`, less erosion), rings of protection, the amulet of guarding, divine protection (with C's `HProtection & INTRINSIC` gate) and spell protection. The Valkyrie starts at AC 6 with C's small shield, the Rogue's +1 leather armor gives AC 7 and the Wizard's +0 cloak AC 9. Old saves lacking equipment state migrate the former first-carried-per-slot representation. Hero AC is recomputed once per player input, after the monsters have moved (C `moveloop_core`; `crates/nethacked-sim/src/actions/mod.rs`). Spell protection is read, but nothing casts it yet (M7). A polymorphed hero still starts from base AC 10: C starts from the form's `mons[u.umonnum].ac` (`do_wear.c:2475`); this is M7.
* **Fainting**: while Fainting, NetHackED drains 1 HP every 10 turns and the hero dies at 0 HP (with a death message); this is an approximation, C instead makes the hero faint and lose turns (`eat.c` `newuhs`/`done_in_by` starvation only below the Starved threshold).
* **Shop, priest, luck and headgear simplifications**: the shop price is computed at payment time rather than stored when the item is billed; the priest uses the hero's current level as the peak level and a single global cheapskate counter; a carried dunce cap counts as worn; luck ignores every source other than the luckstone (base luck is 0).
* **Create-monster wand**: P10a2 supports the positive-charge uncursed dryland ordinary public Zap branch through owned wand and original-role species identity, with placement before random selection, source count draws, one charge and one action cost. Optional serialized role metadata defaults on old loads; unknown legacy identity has an explicit supported-trigger error. Independent review passed; final999 tests, all3 goldens and all12 gates pass after the scoped user-approved rebaseline. P10b adds independently reviewed owned small-group expansion after leader insertion, with hero-level count divisor, first peacefulness before selected-species placement, normal child initialization and second peacefulness before forced hostility/malign. Rooms and fixed-coordinate creation suppress groups. Revenge state remains unrepresented; other group flags remain incomplete. The bounded completion audit and final integration passed. Cursed/wrest/backfire variants, water, polymorph, perception and broader special initialization remain incomplete.
* **Bestiary data**: archetype stats (level, speed, AC, alignment, class glyph, size, uniqueness via G_UNIQ) follow C `monsters.h` (generated from C by `scripts/extract/gen_rust.py` and pinned by `crates/nethacked-data/tests/ruleset_vanilla.rs`) and flow into spawned actors. The archetype `attacks` (`mattk[]`) lists drive monster melee and breath (see *Monster attacks*). Vanilla HP uses the owned definition and seeded world RNG with C `newmonhp` formulas, including fixed golems, 10d8 Riders, adult dragons, level-zero and encoded-level cases. Explicit pack HP overrides stay fixed. Existing explicit factories sample the definition level. P10a adds C depth/hero `adj_lev` to the ordinary random-spawn path and room integration; independent review passed, final999 tests, all3 goldens and all12 gates pass after the approved rebaseline. Astral plane context is supplied; other elemental planes are sampler-only. Intrinsics cover only what `Intrinsics` can represent (no stone resistance, no per-monster MR percentage; shopkeeper keeps `magic_resistance`, silver dragon keeps `reflection`). The per-monster MR percentages (e.g. guardians 10-30%) and `M2_MAGIC` (guide, apprentice) are not modelled. Names "The Norn"/"The Dark One" remain approximations; the invented floating-eye active gaze and Surtur/Huhetotl breath were removed, and spell summoning/cursing is an approximation of AT_MAGC. Pets promote at levels 4/7 instead of C's 4/6 (`makemon.c:2121`).
* **Ghost class letter**: the ghost's class letter is `' '` per C `S_GHOST` (`defsym.h`); display paths use their own glyphs, so only class genocide and `monster_class_of` see it.
* **Peacefulness, Elbereth and attacking peacefuls**: monsters created through the sim's generation path (`spawn_monster_near` and the starting-level goblins) get C `peace_minded` (`makemon.c:1299`, `:2268-2308`): `M2_PEACEFUL`/`M2_HOSTILE`, `MS_LEADER`/`MS_GUARDIAN`/`MS_NEMESIS`, the hero race's love/hate masks (`role.c`), the alignment sign, the Amulet rule and the co-aligned `rn2(16 + max(record, -15)) && rn2(2 + |mal|)` (second draw only after a non-zero first). Not ported: (a) the Erinys rule (`u.ualign.abuse`, no Erinys species) and the minion rule (no `M2_MINION` species); (b) the post-creation adjustments of `makemon` (`makemon.c:1333-1340`: orcs hostile to elves, which the elf hate mask already gives for every BESTIARY orc; co-aligned unicorns, none exist); (c) the djinni from a lamp and the cursed-genocide goblins are created hostile without `makemon`'s `peace_minded` draw (C draws for a co-aligned hero); (d) temple priests keep the archetype alignment instead of the altar's (`EPRI shralign`). Peaceful monsters do not attack or approach: stationary ones stay put, the others take a random step (not C `m_move`). Pets skip every peaceful target; C skips one only when the pet is below 25% HP or the target is a leader or guardian (`dogmove.c:1119-1128`). Attacking (melee, thrown, force bolt/magic missile, wand) runs C `setmangry` (`mon.c:4265-4318`): the Elbereth hypocrisy penalty `-5`/`-rnd(5)` with the engraving erased, `adjalign(-1)` (temple priest: `-5` co-aligned, `+2` otherwise), "<Mon> gets angry!" and the quest guardians turning hostile when the hero attacks their leader; not ported: `growl()` (every peaceful the sim makes is humanoid), `peacefuls_respond` (the watch's arrest, other peacefuls fleeing), `u.ualign.abuse`, and `ghod_hitsu`/`hot_pursuit` for angered priests/shopkeepers. Walking into a peaceful follows C `is_safemon` (`uhitm.c:462-509`, `hack.c:2141-2176`): `!rn2(7)` or a tended shop stops the hero ("You stop. <Mon> is in the way!"), a temple priest, shopkeeper or the quest leader (`mundisplaceable`) or a trap on the hero's square refuses to swap, anyone else swaps places; not ported: Punished, long worms, the `dopay()` bump on a blocking shopkeeper, the speed-0 "doesn't seem to move" case (no speed-0 species), monster traps after the swap. A confused, stunned or hallucinating hero who walks into a peaceful attacks it, as in C (no `is_safemon`, no confirmation); "can spot" is approximated by "the hero is not blind", and a blind hero also attacks, whereas C prints "Wait! There's something there you can't see!" and angers the monster without an attack (`uhitm.c:230-251`). Pets keep the sim's unconditional swap (C applies the same `rn2(7)` stop and `monflee` to pets). The Sanctum's high priest is created by `spawn_monster_near` and made hostile as soon as the hero arrives on the Sanctum level, with "Infidel, you have entered Moloch's Sanctum!" / "Be gone!"; C `priestini` makes him peaceful and `intemple` turns him hostile when the hero first enters the temple room (`priest.c:449-456`, no alignment penalty via `set_malign`). The repeat-visit "You desecrate this place by your presence!" and the `enter_time` `d(10, 100)` draw (`priest.c:471`) are not modelled. Shoplifting angers the shopkeeper (`is_peaceful = false`) without C's `rob_shop`/`hot_pursuit` effects. Elbereth (`onscary`, `monmove.c:240-302`) ignores `@`-class, unique, shopkeeper, blind and peaceful monsters; not ported: the Gehennom/endgame suppression (`:302`), Angels and lawful minions (`:251`; none exist), minotaurs, Riders and vault guards (no such species; the core predicate keeps the flags), the scare-monster scroll and displaced image. A scared adjacent monster steps away for that turn instead of C `monflee(rnd(rn2(7) ? 10 : 100))` (`monmove.c:560-564`).
* **Starting alignment record and kill alignment adjustments (C fidelity)**: hero starting alignment record now follows C `urole.initrecord` (`role.c`, `attrib.c:1094`: 10 for Archeologist, Barbarian, Healer, Knight, Monk, Rogue; 0 for Tourist, Valkyrie, Wizard). Monster creation precalculates canonical `malign` per C `set_malign` (`makemon.c:2320-2366`), and monster deaths trigger canonical alignment adjustments, luck deductions, divine favor penalties, and guardian anger per C `mon.c:3676-3726`.
* **Peaceful swap**: swapping places with a peaceful monster (`is_safemon`, `hack.c:2141-2176`) moves the hero without arrival effects (no trap trigger, no object-at-square message), the same shortcut the sim takes for pet displacement.
* **Older saves**: the save format has no version marker, so nothing is migrated. A save without `hero_race` loads it as Human (the serde default), so its `peace_minded` race masks follow Human, not the original hero's race. A save without `ActorRecord::is_peaceful` (written before the peacefulness port) loads every monster hostile (the serde default `false`), including shopkeepers, which the old sim spared by the rule "named `shopkeeper` and Neutral"; quest leaders, guardians, watchmen and priests in such a save are hostile too. An actor without the new optional species identity retains legacy name lookup; factories now attach canonical C symbols or stable custom-definition keys. Present identity is authoritative for converted definition lookups, even after an actor display rename. A missing identity definition uses existing generic behavior rather than another species inferred from the display name. Direct quest/demon/genocide/shop name branches remain incomplete; see the [P03 scope](plans/2026-10-07-actor-identity.md). A save from v0.9.0 or older kept the unpaid goods in a list `unpaid_items`; since M5c an object is unpaid by its own flag and the keeper's bill, and the old list is not read: goods unpaid in such a save are the hero's.
* **Quest leader and guardians**: the quest leader and guardians are recognised by name (the role's quest config), not by `MS_LEADER`/`MS_GUARDIAN` on a species; the guardian-anger message counts every guardian that turned hostile, not only those the hero can see (C `qst_guardians_respond`, `mon.c:4156-4157`).
* **Monster names in messages**: English `Monnam` messages ("The priest gets angry!", "You stop.  The gnome is in the way!") prefix "The" for every non-unique bestiary monster; C also drops the article for named monsters (shopkeepers, guards, temple priests) and uses "the peaceful ..." forms in some places.
* **Rules that go by a name**: no rule asks the name of an object or a monster where C asks a kind, a species or a flag (T22). What is left is on the allow list `scripts/name-tests-allowed.txt`, each entry with its reason: shopkeepers and priests (M5), the quest people (M6), the intrinsics of corpses, the genocide registry (keyed by the species' name), lookups of a rule pack's own definitions, and what a player or a client typed.
* **Rule packs and mechanics data**: The Lean 4 models, formal theorems, and legacy C citations in this document describe the **canonical vanilla ruleset**. When running NetHackED with a rule pack (`--pack`), game data values (such as monster attack dice, monster AC/HP/speed, item weight/cost, or role starting inventories) may be customized by the pack while preserving deterministic engine execution. See [docs/rule-packs.md](rule-packs.md) for details.

* **Retained unpaid-wand debt prerequisite**: [P11a-P1-BILL-API1](parity/obligations/2026-10-07-p11a-billing-api1/README.md) adds public frozen-receipt admission, whole carried ordinary-wand disposal and deterministic outstanding-bill views. Retirement preserves admitted quantity, unit price, creditor and the detached object; missing legacy receipts retain liability with explicitly unknown historical terms. Receipt repeats, protected clearing and requested Pay refuse before mutation. Quantity1/3, canonical/custom renamed identities, stale generations, lifecycle-reference refusal and scoped absent-owner loads pass independent review. SAVE1 malformed-load validation/cache remapping, settlement and wand activation remain mandatory successors; this closes no full family.

* **Billing save/load and cache prerequisite**: [P11a-P1-BILL-SAVE1](parity/obligations/2026-10-07-p11a-billing-save1/README.md) validates active/cached receipts and detached consumed records after supplied ruleset binding, before timer catchup. Public cached restoration remaps live receipt IDs through its existing item map and preserves historical origins/creditors. Modern, absent and explicit-empty owners, malformed-input precedence, public stairs and continuation fixtures pass independent review. Schema/pack/oldpack scratch comparisons pass. Exact native-byte evidence covers empty-skill fixture worlds; populated-skill serialization ordering remains the registered NATIVE-SAVE-SKILL-ORDER obligation. Lifecycle cleanup, wand activation and settlement remain required.

These divergences are planned to be corrected in a later fidelity pass. Until then, do not treat the formulas in this document as authoritative descriptions of NetHack C behavior.

---

## 1. BUC (Blessing / Uncursed / Cursed) Mechanics

### Mathematical Model
In standard NetHack, an item's status is an element of the discrete three-element set:
$$\text{BUC} \in \{ \text{Blessed}, \text{Uncursed}, \text{Cursed} \}$$

In NetHack 5.0.0 C (`NetHack-5.0.0/include/obj.h`), this was represented using two independent bitfields:
```c
Bitfield(cursed, 1);
Bitfield(blessed, 1);
```
Where uncursed is implied when `!cursed && !blessed`. This allows the contradictory state `cursed && blessed`.

### Lean 4 Formalization
Defined in [NetMechanics/BUC.lean](../NetMechanics/BUC.lean):
```lean
inductive BUC where
  | Blessed
  | Uncursed
  | Cursed
deriving Repr, DecidableEq
```

### Transition Functions
1. **Water Dipping (`dipWater`)**:
   $$\text{dipWater}(w, b) = \begin{cases} \text{Blessed} & \text{if } w = \text{Holy} \\ \text{Cursed} & \text{if } w = \text{Unholy} \\ \text{Uncursed} & \text{if } w = \text{Plain} \end{cases}$$

2. **Uncursing (`uncurse`)**:
   $$\text{uncurse}(b) = \begin{cases} \text{Uncursed} & \text{if } b = \text{Cursed} \\ b & \text{otherwise} \end{cases}$$

### Machine-Checked Proofs
* `buc_not_blessed_and_cursed`: Mutual exclusion invariant:
  $$\forall b \in \text{BUC},\; \neg (\text{isBlessed}(b) \land \text{isCursed}(b))$$
* `dip_holy_idempotent`: Idempotency of Holy water dipping:
  $$\text{dipWater}(\text{Holy}, \text{dipWater}(\text{Holy}, b)) = \text{dipWater}(\text{Holy}, b)$$
* `uncurse_never_cursed`: Guarantee that uncursing never yields a cursed item:
  $$\forall b \in \text{BUC},\; \text{uncurse}(b) \ne \text{Cursed}$$

---

## 2. Inventory, Container Hierarchies & Encumbrance

### Mathematical Model
An item is either an atomic item or a container containing a finite multiset or list of items.
$$\text{Item} = \text{Single}(\text{name}, \text{kind}, w_{\text{base}}, b) \;\mid\; \text{Box}(\text{name}, w_{\text{base}}, b, \text{isBoH}, \text{contents})$$
Where $\text{contents} \in \text{List}(\text{Item})$.

### Effective Weight Recurrence
The effective weight $W(i)$ of an item $i$ is defined recursively:
$$W(\text{Single}(\_, \_, w, \_)) = w$$
$$W(\text{Box}(\_, w_{\text{base}}, b, \text{isBoH}, C)) = w_{\text{base}} + \Omega(b, \text{isBoH}, \sum_{c \in C} W(c))$$

Where the Bag of Holding scaling factor $\Omega$ is defined by NetHack 5.0 exact rounding-up rules (`NetHack-5.0.0/src/mkobj.c`:1951):
$$\Omega(b, \text{true}, W_{\text{inner}}) = \begin{cases} \lfloor (W_{\text{inner}} + 3) / 4 \rfloor & \text{if } b = \text{Blessed} \\ \lfloor (W_{\text{inner}} + 1) / 2 \rfloor & \text{if } b = \text{Uncursed} \\ W_{\text{inner}} \times 2 & \text{if } b = \text{Cursed} \end{cases}$$
$$\Omega(\_, \text{false}, W_{\text{inner}}) = W_{\text{inner}}$$

*Notice on Integer Rounding*: In NetHack C, `(cwt + 3) / 4` ensures that an item weighing 1 unit inside a blessed Bag of Holding still contributes at least 1 unit of effective weight ($4 / 4 = 1$), rather than truncating to 0.

### Insertion Safety & Nesting Explosions
When an object $o$ is put into a Bag of Holding, C `mbag_explodes(o, d)` (`NetHack-5.0.0/src/pickup.c`:2488-2507, called with $d = 0$ at :2658) decides whether the bag explodes. Empty (spe $\le 0$) wands of cancellation and bags of tricks never explode. Otherwise a Bag of Holding, bag of tricks or wand of cancellation explodes if $\text{rn2}(2^{\min(d,7)}) \le d$ (odds $1/1, 2/2, 3/4, 4/8, \ldots$); failing that, each content item is checked recursively at depth $d+1$ and the first explosion wins. Draws happen only where C draws. Hence a BoH, charged bag of tricks or charged wand of cancellation always explodes at depth 0, and a container holding one at depth 1 always explodes.

### Carrying Capacity & Encumbrance Tiers
Carrying capacity $C$ for a hero with (reduced) Strength $S$ and Constitution $K$ (`hack.c:4295`, `weight_cap`):
$$C = \max\bigl(1,\; \min(1000,\, 25(S + K) + 50) - 100 \cdot \text{woundedLegs}\bigr), \qquad C = 1000 \text{ if levitating}$$

Encumbrance tier $\mathcal{E}(W, C)$ (`hack.c:4372`, `calc_capacity`): Unencumbered if $W \le C$; Overloaded if $C \le 1$; otherwise tier rank
$$\min\bigl(\lfloor 2(W - C) / C \rfloor + 1,\; 5\bigr)$$
(1 Burdened, 2 Stressed, 3 Strained, 4 Overtaxed, 5 Overloaded). Hunger (`eat.c:3362`): Satiated $h > 1000$, Normal $h > 150$, Hungry $h > 50$, Weak $h > 0$, Fainting above $-(100 + 10\,\text{Con})$, else Starved; nutrition is signed.

### Machine-Checked Proofs in [NetMechanics/Inventory.lean](../NetMechanics/Inventory.lean)
* **Acyclicity by Construction**: Because `Item` is defined inductively, self-containment cycles ($A \in \text{contents}(B) \land B \in \text{contents}(A)$) are impossible.
* `contents_weight_ge_tail`: Monotonicity of weight under addition:
  $$\forall x, xs,\; W(x :: xs) \ge W(xs)$$
* `unencumbered_when_le_cap`: Soundness of unencumbered boundary:
  $$\forall W, C > 0,\; W \le C \implies \mathcal{E}(W, C) = \text{Unencumbered}$$
* `encumbrance_tier_rank`: for $C \ge 2$, $W > C$: $\text{rank}(\mathcal{E}(W, C)) = \min(\lfloor 2(W-C)/C \rfloor + 1, 5)$.
* `weight_cap_le_1000`, `weight_cap_pos`: $1 \le C \le 1000$.

---

## 3. Turn Execution & Speed System

### Mathematical Model
NetHack executes turns via discrete movement credits (`allmain.c:moveloop_core`, released 5.0). P09 implements the selected natural-speed allocation path; independent review passed and final999 tests, all3 goldens and all12 gates pass.
* Standard action cost is $\Delta E = \text{NORMAL\_SPEED} = 12$.
* Each monster owns persisted movement credit. Fresh monsters start at zero; saved and cached actors retain their credit. Natural allocation rounds speed to a multiple of twelve using one bound-twelve draw, including speed zero and twelve.
* Every time-spent hero action receives an initial eligible monster snapshot pass. Further passes precede replenishment while the hero remains below twelve; replenishment does not immediately trigger another pass once the hero is ready.
* Hero Fast and Very_fast use the selected bound-three bonus draw, with Very_fast taking precedence. Live burden applies afterward: a gain of twelve becomes twelve, nine, six, three, two, or twelve across the six tiers. The overloaded tier retains the source default; overloaded movement refusal still spends time.
* Timeouts, corpse ages, regeneration, hunger and dressing advance once per world tick. Monster speed transformations, riding/gallop, hero polymorph and C linked-list actor order remain outside this path.

The Lean model below proves progress for a simplified shared-budget scheduler. It does not model production per-actor snapshot passes, random speed allocation or burden phases.

### Scheduler State Machine
$$\text{SchedulerState} = \langle \text{turn}, E_{\text{hero}}, V_{\text{hero}}, E_{\text{monster}}, V_{\text{monster}} \rangle$$

Transition Step:
$$\text{step}(s) = \begin{cases}
\langle s \text{ with } E_{\text{hero}} \leftarrow E_{\text{hero}} - 12, \text{HeroAct} \rangle & \text{if } E_{\text{hero}} \ge 12 \\
\langle s \text{ with } E_{\text{monster}} \leftarrow E_{\text{monster}} - 12, \text{MonsterAct} \rangle & \text{if } E_{\text{hero}} < 12 \land E_{\text{monster}} \ge 12 \\
\langle \text{tickTurn}(s), \text{TurnTick} \rangle & \text{otherwise}
\end{cases}$$

Where:
$$\text{tickTurn}(s) = \langle s.\text{turn} + 1, E_{\text{hero}} + V_{\text{hero}}, V_{\text{hero}}, E_{\text{monster}} + V_{\text{monster}}, V_{\text{monster}} \rangle$$

### Machine-Checked Proofs in [NetMechanics/Energy.lean](../NetMechanics/Energy.lean)
* `scheduler_progress`: **The Progress Theorem**:
  Every step either consumes hero energy, consumes monster energy, or strictly advances the global turn counter:
  $$\forall s,\; \text{let } (s', \text{act}) = \text{step}(s) \text{ in } (s'.E_h < s.E_h) \lor (s'.E_m < s.E_m) \lor (s'.T = s.T + 1)$$
  *Corollary*: This abstract scheduler cannot repeat steps indefinitely without state advancement. The proof alone does not establish production-loop termination.

---

## 4. Dungeon Grid & Tile Invariants

### Mathematical Model
Grid dimensions: $80 \times 21$ coordinates:
$$\text{Coord} = \{ (x, y) \in \mathbb{N}^2 \mid x < 80 \land y < 21 \}$$

### Door State Machine
Doors follow a strict deterministic finite automaton (DFA):

```
                   openDoor()
         ┌────────────────────────────┐
         │                            │
         v        closeDoor()         │
     [ Closed ] ───────────────> [ Open ]
         │                            │
unlock() │ lock()                     │
         v                            │ breakDoor()
     [ Locked ]                       │
         │                            │
         │ breakDoor()                │
         v                            v
    [ Broken ] <──────────────────────┘
```

### Tile Accessibility
$$\text{isPassable}(t) = \begin{cases}
\text{true} & \text{if } t \in \{ \text{Room}, \text{Corr}, \text{StairsUp}, \text{StairsDown}, \text{Altar}, \text{Pool}(\text{frozen}=\text{true}) \} \\
\text{true} & \text{if } t = \text{Door}(s, \_) \land s \in \{ \text{Open}, \text{Broken} \} \\
\text{false} & \text{otherwise}
\end{cases}$$

### Machine-Checked Proofs in [NetMechanics/Grid.lean](../NetMechanics/Grid.lean)
* `secret_door_impassable`: Secret doors are strictly impassable: $\forall l,\; \text{isPassable}(\text{SecretDoor}(l)) = \text{false}$.
* `break_door_idempotent`: $\text{breakDoor}(\text{breakDoor}(t)) = \text{breakDoor}(t)$.
* `reveal_secret_door_locked`: Revealing a locked secret door transitions cleanly to $\text{Door}(\text{Locked}, \text{false})$.

---

## 5. Combat & Damage Algebra

### Mathematical Model
NetHack uses the descending Armor Class (AC) system. Hero melee to-hit (`NetHack-5.0.0/src/uhitm.c`:365, `find_roll_to_hit`), minimal terms tracked by NetHackED:
$$\text{tmp} = 1 + \text{AC}_{\text{target}} + \text{level} + \text{sgn}(L)\left\lfloor\frac{|L| + 2}{3}\right\rfloor + \text{spe} + \text{skill} + A$$
with Luck $L$ clamped to $[-13, 13]$ (bonus in $[-5, 5]$). For ordinary-form simulation melee, $A$ is the C `abon()` strength/dexterity contribution and level-below-three bonus from stored base attributes. The core base-sum API leaves $A$ to its caller; the existing partial polymorph path omits the ordinary contribution. Equipment/temporary effective attributes, rings of increase accuracy, monster-state bonuses, encumbrance and trap penalties remain incomplete. Bare-handed skill uses the C table (`weapon.c`:1601: Unskilled/Basic $+1$, Skilled/Expert $+2$).
* Roll on 20-sided die: $D_{20} \in [1, 20]$ (out-of-range rolls are clamped).
* Hit condition (`uhitm.c`:780): $\text{Hit} \iff D_{20} < \text{tmp}$. Higher target AC makes the target easier to hit.

Monster attacking the hero (`mhitu.c`:709): $\text{tmp} = \max(1, \text{AC\_VALUE}(\text{AC}_{\text{hero}}) + 10 + m_{\text{lev}})$ with $\text{AC\_VALUE}(a) = a$ for $a \ge 0$ and $-\text{rnd}(-a)$ otherwise (`hack.h`:1538).

Monster attacks use the archetype's C attack list. For the hand-to-hand slot $i$ (0-based C slot index) the hit test is $\text{tmp} > \text{rnd}(20 + i)$ (`mhitu.c`:806, `mhitm.c`:441), with $\text{tmp}$ computed once per round against the hero and $\text{tmp} = \text{find\_mac}(\text{def}) + m_{\text{lev}}$ (no $+10$, no floor; `mhitm.c`:321) against another monster. A landed attack deals
$$D = \begin{cases} 0 & \text{if the defender resists AD\_FIRE / AD\_COLD} \\ d(n, d) = \textstyle\sum_{k=1}^{n} \text{rnd}(d) & \text{otherwise} \end{cases}$$
($d(0, x) = 0$), then the hero's negative-AC absorption below (`mhitu.c`:1187-1211). A breath ray hits the hero iff `zap_hit` (`zap.c`:4705): $c = \text{rn2}(20)$; $c = 0 \Rightarrow \text{rnd}(10) < AC$, else $3 - c < \text{AC\_VALUE}(AC)$.

### Damage Resolution & Negative AC Absorption
Hero base weapon damage draws $R = \text{dmgval}(W, \text{large}, \text{martial}, \text{roll})$ (`NetHack-5.0.0/src/weapon.c`:216, `uhitm.c`:847): for bare hands, $R \in [1, 2]$ ($[1, 4]$ with Monk martial arts); for a wielded weapon with small die $d_s$ and large die $d_l$ from the catalog, $R \in [1, d_l]$ against large targets ($\ge \text{MZ\_LARGE}$) and $R \in [1, d_s]$ otherwise; non-weapon objects deal $\text{rnd}(2)$ (`uhitm.c`:895).

Given base damage roll $R$, weapon enchantment $S$, and skill bonus $B$, a landed hit deals at least 1 (`uhitm.c`:1505):
$$D_{\text{raw}} = \max(1, R + S + B)$$

Negative AC reduces damage **only when the hero is the defender** (`NetHack-5.0.0/src/mhitu.c`:1208), using an explicit roll $r = \text{rnd}(-\text{AC}_{\text{hero}})$:
$$D_{\text{final}} = \begin{cases}
\max(1, D_{\text{raw}} - r) & \text{if the hero is hit and } \text{AC}_{\text{hero}} < 0 \\
D_{\text{raw}} & \text{otherwise (including every monster defender)}
\end{cases}$$

HP state transition:
$$HP_{\text{after}} = \max(0, HP_{\text{before}} - D_{\text{final}})$$
$$\text{isDead} = (HP_{\text{after}} = 0) \lor (D_{\text{final}} \ge HP_{\text{before}})$$

### Armor Class & ARM_BONUS Calculation
Hero AC is determined by `find_ac(void)` (`NetHack-5.0.0/src/do_wear.c`:2473-2507). In human form, base AC is 10:
$$\text{AC}_{\text{uncurbed}} = \text{baseAC} - \sum_{i \in \text{worn}} \text{ARM\_BONUS}(i) - \text{protection}$$
$$\text{AC}_{\text{hero}} = \min(99, \max(-99, \text{AC}_{\text{uncurbed}}))$$
with $\text{ARM\_BONUS}(i)$ (`NetHack-5.0.0/include/hack.h`:1526-1528) for an armor item with base AC bonus $a_{\text{ac}}$, enchantment $\text{spe}$, and erosion $e$:
$$\text{ARM\_BONUS}(i) = a_{\text{ac}} + \text{spe} - \min(e, \max(0, a_{\text{ac}}))$$
Erosion degrades only the intrinsic base bonus of the piece ($a_{\text{ac}}$ down to 0) and never erodes magical enchantment ($\text{spe}$).
Worn armor items are partitioned into slots ($\text{Suit}, \text{Cloak}, \text{Helmet}, \text{Shield}, \text{Gloves}, \text{Boots}, \text{Shirt}$), with at most one item contributing per slot.

### Machine-Checked Proofs in [NetMechanics/Combat.lean](../NetMechanics/Combat.lean)
* `apply_damage_monotone_hp`: Damage application is strictly monotonic:
  $$\forall c, D,\; HP(\text{applyDamage}(c, D)) \le HP(c)$$
* `lethal_damage_kills`: Lethal damage sets $HP = 0$ and `isDead = true`:
  $$\forall c, D \ge HP(c),\; HP(\text{applyDamage}(c, D)) = 0 \land \text{isDead}(\text{applyDamage}(c, D)) = \text{true}$$
* `apply_damage_preserves_max_hp`: $HP_{\max}$ is invariant under damage application.
* `miss_leaves_defender_unchanged`: A missed attack roll guarantees zero damage and identity preservation.
* `hit_monotone_target_ac` / `hit_monotone_luck`: raising target AC or Luck never turns a hit into a miss.
* `attack_always_hits_above_20` / `attack_never_hits_le_1`: $\text{tmp} > 20$ always hits; $\text{tmp} \le 1$ never hits.
* `melee_damage_pos`, `calculate_damage_pos`, `hit_deals_positive_damage`: a landed hit deals at least 1 damage.
* `hero_absorb_le` / `hero_absorb_pos` / `hero_absorb_nonneg_ac`: hero AC absorption never increases damage, never drops positive damage below 1, and is a no-op for $\text{AC} \ge 0$.
* `monster_to_hit_pos`: the monster-vs-hero to-hit value is at least 1.
* `die_roll_bounds` / `melee_damage_die_pos`: a damage die of any size $d \ge 1$ rolls in $[1, d]$, and a landed hit from it deals at least 1.
* `dmgval_bounds` / `melee_damage_dmgval_pos`: for any weapon with positive die, base weapon damage $R \in [1, d]$ and a landed hit deals at least 1.
* `dice_damage_bounds`: $n \le d(n, d) \le n \cdot d$ for $d \ge 1$.
* `resisted_hit_zero` / `resisted_hit_hp_unchanged`: a resisted monster attack deals 0 and leaves the defender's HP unchanged.
* `unresisted_hit_pos` / `monster_vs_monster_damage_le`: an unresisted landed attack with $n, d \ge 1$ deals at least 1; against a monster it deals at most $n \cdot d$.
* `mhitm_no_plus_ten` / `monster_attack_never_hits_le_1`: monster-vs-monster $\text{tmp} = AC + m_{lev}$ on the $\text{rnd}(20+i)$ die; $\text{tmp} \le 1$ never hits.
* `arm_bonus_bounds`: for non-negative $a_{\text{ac}}$, $\text{spe} \le \text{armBonus}(a_{\text{ac}}, \text{spe}, e) \le a_{\text{ac}} + \text{spe}$.
* `find_ac_monotonic_armor_piece`: adding an armor piece with non-negative bonus never increases AC ($\forall p,\; 0 \le \text{armBonus}(p) \implies \text{findAc}(\text{baseAc}, p :: \text{worn}, \text{prot}) \le \text{findAc}(\text{baseAc}, \text{worn}, \text{prot})$).
* `find_ac_monotonic_protection`: divine protection monotonically decreases or preserves AC ($\text{prot}_1 \le \text{prot}_2 \implies \text{findAc}(\text{worn}, \text{prot}_2) \le \text{findAc}(\text{worn}, \text{prot}_1)$).
* `find_ac_bounds`: hero AC is unconditionally clamped within $[-99, 99]$ (`AC_MAX`).
* `armor_list_bonus_nonneg` / `find_ac_le_base_nonneg_armor`: when every worn piece has $a_{\text{ac}} \ge 0$ and $\text{spe} \ge 0$ and $\text{prot} \ge 0$, the total armor bonus is non-negative and $\text{findAc}(10, \text{worn}, \text{prot}) \le 10$.


---

## 6. Wand Beam Raycasting & Specular Wall Reflection

### Mathematical Model
Wand beams in NetHack (`NetHack-5.0.0/src/zap.c`) travel with discrete velocity $(dx, dy)$ on the $80 \times 21$ grid until depleted or reflected by obstacles:
$$\vec{v} = (dx, dy) \in \{-1, 0, 1\}^2 \setminus \{(0, 0)\}$$

### Discrete Specular Reflection Operator
Given surface orientation $S \in \{ \text{Horizontal}, \text{Vertical}, \text{Corner} \}$:
$$R(\vec{v}, \text{Horizontal}) = (dx, -dy)$$
$$R(\vec{v}, \text{Vertical}) = (-dx, dy)$$
$$R(\vec{v}, \text{Corner}) = (-dx, -dy)$$

### Machine-Checked Proofs in [NetMechanics/Raycast.lean](../NetMechanics/Raycast.lean)
* `reflect_involution`: Reflection is an involution:
  $$\forall \vec{v}, S,\; R(R(\vec{v}, S), S) = \vec{v}$$
* `reflect_preserves_speed_sq`: Speed squared / kinetic magnitude is invariant under reflection:
  $$\forall \vec{v}, S,\; \|\vec{v}'\|^2 = \|\vec{v}\|^2$$
* `step_decreases_energy`: Strict attenuation: Every advance or reflection step strictly decreases beam energy:
  $$\forall \text{ray}, W,\; \text{energy}(\text{stepRay}(\text{ray}, W)) < \text{energy}(\text{ray})$$
* `beam_terminates_after_energy_steps`: One-step helper: a beam with energy 0 terminates on its next step.
* `beam_terminates_within`: Guaranteed loop termination: for any wall sequence, the fuel-bounded runner `runRay` with fuel greater than the initial energy $E$ returns `Terminated` ($E$ advance/reflect steps, then the terminating call), proving freedom from infinite reflection loops. `beam_live_within_energy` shows the bound is tight.

---

## 7. Floor Engravings, Elbereth Ward Repulsion & Monster Peacefulness

### Mathematical Model of Floor Engravings
Floors may hold engravings with medium $M \in \{ \text{Burned}, \text{Carved}(d), \text{Marked}(d), \text{Dust}(d) \}$ where $d \in \mathbb{N}$ denotes remaining durability (`NetHack-5.0.0/src/engrave.c`).

### Smudge Operator
Physical trampling or monster steps apply the smudge transition:
$$\text{smudge}(e) = \begin{cases}
e & \text{if } M = \text{Burned} \\
\text{Some}(e[d \mapsto d - 1]) & \text{if } d > 0 \\
\text{None} & \text{if } d = 0
\end{cases}$$

### Elbereth Ward Predicate & Monster Exemptions
The ward under the hero scares an adjacent monster only if it is inscribed with "Elbereth", the monster can see (not blind), is not unique, is not peaceful, and is not otherwise exempt (C `onscary`, `NetHack-5.0.0/src/monmove.c`:240-302). Adjacency is checked by the sim, not by the predicate:
$$\text{isElberethWardActive}(e, \text{blind}, \text{unique}, \text{peaceful}, \text{exempt}) = \begin{cases}
\text{true} & \text{if } e = \text{Some}(\text{"Elbereth"}) \land \neg \text{blind} \land \neg \text{unique} \land \neg \text{peaceful} \land \neg \text{exempt} \\
\text{false} & \text{otherwise}
\end{cases}$$

Here `unique` is C `unique_corpstat` (`monmove.c:260`, which also covers the Wizard of Yendor). Exempt monsters (`onscary_exempt`):
* `@`-class monsters (`mlet == S_HUMAN`, `monmove.c:260`): humans, shopkeepers, temple priests, watchmen
* Minotaurs (`monmove.c:301`)
* Shopkeepers (anywhere) and vault guards (`isshk || isgd`, `monmove.c:299`)
* The Riders (`monmove.c:251-252`)

### Machine-Checked Proofs in [NetMechanics/Engraving.lean](../NetMechanics/Engraving.lean)
* `burned_engraving_permanent`: Burned engravings are strictly immune to smudge degradation ($\text{smudge}(e_{\text{burned}}) = \text{Some}(e_{\text{burned}})$).
* `blind_monster_ignores_elbereth`: Blind monsters cannot perceive the ward runes.
* `unique_monster_ignores_elbereth`: Unique monsters (`unique_corpstat`) disregard Elbereth.
* `arbitrary_text_not_warding`: Text other than "Elbereth" produces no ward repulsion.
* `dust_zero_durability_erased`: Dust engravings with zero durability are completely wiped upon smudging.
* `peaceful_monster_ignores_elbereth`: Peaceful monsters ignore Elbereth.
* `exempt_monster_ignores_elbereth`: Exempt monsters ignore Elbereth.
* `human_onscary_exempt`: Monsters of the `@` class are always exempt.
* `shopkeeper_onscary_exempt`: Shopkeepers (and vault guards) are always exempt.

### Monster Peacefulness (`peace_minded`)
Monster creation in NetHack 5.0 C sets `mpeaceful = peace_minded(ptr)` (`NetHack-5.0.0/src/makemon.c`:1299, :2268-2308). With $\text{mal}$ the monster's `maligntyp`, $\text{ual}$ the hero's alignment type and $\text{record}$ the hero's alignment record, the steps are, in order:
1. `M2_PEACEFUL` $\implies$ peaceful; 2. `M2_HOSTILE` $\implies$ hostile;
3. `MS_LEADER` or `MS_GUARDIAN` $\implies$ peaceful; `MS_NEMESIS` $\implies$ hostile;
4. `race_peaceful` (hero race love mask) $\implies$ peaceful; `race_hostile` (hate mask) $\implies$ hostile;
5. $\text{sgn}(\text{mal}) \ne \text{sgn}(\text{ual}) \implies$ hostile;
6. $\text{mal} < 0$ and the hero carries the Amulet $\implies$ hostile;
7. a minion is peaceful iff $\text{record} \ge 0$;
8. otherwise two draws $r_1 = \text{rn2}(A)$ and, only if $r_1 \ne 0$, $r_2 = \text{rn2}(B)$ with
   $$A = 16 + \max(-15, \text{record}) \ge 1, \qquad B = 2 + |\text{mal}| \ge 2,$$
   and the monster is peaceful iff $r_1 \ne 0 \land r_2 \ne 0$. Of the $A \cdot B$ equally likely $(r_1, r_2)$ outcomes exactly $(A-1)(B-1)$ are peaceful; with $\text{record} \le -15$, $A = 1$ and the monster is always hostile.

The Rust core splits this into `peace_decision` (steps 1-7, or the roll arguments $A$, $B$) and `peace_minded`, which draws $r_1$ and $r_2$ through a C `rn2` callback.

### Machine-Checked Proofs in [NetMechanics/Peace.lean](../NetMechanics/Peace.lean)
* `peace_minded_always_peaceful`, `peace_minded_always_hostile`, `peace_minded_nemesis_hostile`: the flag and `msound` steps, for any rolls.
* `peace_minded_cross_aligned_hostile`: with no flag, `msound` or race rule, a cross-aligned monster is hostile.
* `peace_minded_amulet_chaotic_hostile`: a chaotic monster is hostile to a hero carrying the Amulet.
* `peace_decision_roll_args`, `peace_minded_roll_args_valid`: the roll arguments are $A$ and $B$ above, with $A \ge 1$ and $B \ge 2$.
* `peace_minded_coaligned_iff`: in the co-aligned case the monster is peaceful iff $r_1 \ne 0 \land r_2 \ne 0$.
* `peace_minded_first_draw_zero_hostile`: $r_1 = 0$ is hostile whatever $r_2$ (the second draw is never taken).
* `peace_minded_low_record_always_hostile`: with $\text{record} \le -15$ every $r_1 < A$ gives hostile.

---

## 8. Epistemic Item Identification Lattice

### Mathematical Model
NetHack items possess an epistemic knowledge level $K \in \{ \text{Unidentified}, \text{TypeIdentified}, \text{BucKnown}, \text{FullyIdentified} \}$ (`NetHack-5.0.0/src/read.c`).
* Knowledge is equipped with a total preorder ranking $\text{rank}(K) \in \{0, 1, 2, 3\}$.
* Partial order: $k_1 \le k_2 \iff \text{rank}(k_1) \le \text{rank}(k_2)$.

### Machine-Checked Proofs in [NetMechanics/Identification.lean](../NetMechanics/Identification.lean)
* `knowledge_le_refl`: Knowledge ordering is reflexive ($\forall k,\; k \le k$).
* `knowledge_le_trans`: Knowledge ordering is transitive ($\forall k_1, k_2, k_3,\; k_1 \le k_2 \land k_2 \le k_3 \implies k_1 \le k_3$).
* `knowledge_le_antisymm`: Knowledge ordering is antisymmetric ($k_1 \le k_2 \land k_2 \le k_1 \implies k_1 = k_2$).
* `learn_type_monotone`: Learning the item type never degrades player knowledge ($\forall k,\; k \le \text{learnType}(k)$).
* `learn_buc_monotone`: Altar testing never degrades player knowledge ($\forall k,\; k \le \text{learnBUC}(k)$).
* `identify_fully_monotone`: Full identification maximizes player knowledge ($\forall k,\; k \le \text{identifyFully}(k)$).
* `identify_fully_idempotent`: Full identification is idempotent ($\text{identifyFully}(\text{identifyFully}(k)) = \text{identifyFully}(k)$).

---

## 9. Polymorph & Shape-Shifting HP Buffers

### Mathematical Model
Entities maintain base attributes alongside an optional shape-shifted polymorph form with distinct HP pools (`NetHack-5.0.0/src/polyself.c`).
$$\text{Entity} = \langle \text{Base}, \text{PolyForm}? \rangle$$

### Damage Resolution & Reversion Rule
$$D(e, \text{dmg}) = \begin{cases}
\langle \text{Base}[\text{hp} \mapsto \text{hp} - \text{dmg}], \text{None} \rangle & \text{if } \text{PolyForm} = \text{None} \\
\langle \text{Base}, \text{Some}(\text{Poly}[\text{hp} \mapsto \text{hp} - \text{dmg}]) \rangle & \text{if } \text{dmg} < \text{Poly.hp} \\
\langle \text{Base}, \text{None} \rangle & \text{if } \text{dmg} \ge \text{Poly.hp} \land \lnot\text{Unchanging}
\end{cases}$$

### Machine-Checked Proofs in [NetMechanics/Polymorph.lean](../NetMechanics/Polymorph.lean)
* `poly_fatal_damage_reverts`: Lethal damage to the polymorph form strictly forces form reversion to base ($\forall e, \text{dmg} \ge \text{Poly.hp},\; \text{isPolymorphed} = \text{false}$).
* `poly_exact_depletion_preserves_base_hp`: Reverting (damage $\ge$ Poly.hp) discards the excess: base HP is untouched (C `hack.c:4256` `losehp`, `polyself.c:1367` `rehumanize`).
* `poly_reversion_preserves_base_hp`: Rehumanizing leaves the whole base form unchanged; death only if base HP was already 0.
* `poly_unchanging_fatal_dies`: With Unchanging, fatal polyform damage kills instead of reverting.
* `poly_non_fatal_damage_preserves_poly`: Non-fatal damage maintains shape-shifted state.
* `poly_damage_preserves_base_max_hp`: Base maximum HP is invariant under polymorph damage resolution.

---

## 10. Discrete Dijkstra Scent Gradient Pathfinding

### Mathematical Model
Monsters without line-of-sight track player scent through integer metric gradient fields generated by breadth-first / Dijkstra diffusion (`NetHack-5.0.0/src/monmove.c`).
* Metric state: $\text{distToTarget} \in \mathbb{N}$.
* Steepest descent step:
  $$\text{step}(s, n) = \begin{cases}
  s & \text{if } s = 0 \\
  n & \text{if } n.\text{dist} < s.\text{dist} \\
  s & \text{otherwise}
  \end{cases}$$

### Machine-Checked Proofs in [NetMechanics/Pathfinding.lean](../NetMechanics/Pathfinding.lean)
* `target_is_fixed_point`: Once distance is 0, entity has arrived at target and remains stationary.
* `descent_step_decreases_distance`: Stepping to an admissible neighbor strictly decreases distance to target:
  $$\forall s, n,\; n.\text{dist} < s.\text{dist} \implies \text{step}(s, n).\text{dist} < s.\text{dist}$$
* `pathfinding_step_bounded`: One-step helper: any step along an admissible gradient decreases distance by at least 1.
* `pathfinding_converges_within`: If the neighbour oracle always offers a strictly closer state away from the target, iterating the descent step $k \ge D$ times from distance $D$ reaches distance 0.


Natural ordinary-form HP regeneration now runs once per world tick after fatal afflictions and before hunger. Eligible injured living heroes draw `rn2(100)` and heal one HP when level plus stored Constitution strictly exceeds the draw; actual walking and burden gate eligibility. Regeneration/Sleepy/prayer, effective equipment Constitution, polymorph and Pw branches remain separate unsupported contexts. See the [P05 contract](plans/2026-10-07-natural-hp-regeneration.md).
