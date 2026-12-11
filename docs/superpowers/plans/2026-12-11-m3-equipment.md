# M3 Equipment Implementation Plan

> **For agentic workers:** this plan is run by the *Run protocol* below. One
> orchestrator dispatches the lane agents, and one review runs at the end. Do not
> wrap tasks in a per-task review loop. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Deliver roadmap milestone M3 (equipment) on C's property model, with
every ported mechanic checked against the C source and, where C can be recorded,
against oracle traces.

**Architecture:**
- **First slice.** X0 generates every C table M3 needs and adds every new `ActionAst` variant, with refusing stubs.
- **Two engine lanes**, working in disjoint new files:
  - `sim` builds the property model, the worn state, wear and take off, and the property effects.
  - `weapons` builds skills, wielding and throwing.
- **Agent lane.** It gives each command C's `getobj` callback, prompts and menus.
- **Frontends.** They only draw.

**Tech stack:** Rust workspace (cargo), Python 3 standard library, the C oracle kit (`scripts/oracle/`, local only), wasm-pack, browser ES modules.

**Spec:** [`docs/superpowers/specs/2026-12-11-m3-equipment-design.md`](../specs/2026-12-11-m3-equipment-design.md).
**Worker rules:** [`docs/workflow.md`](../../workflow.md).

## Global Constraints

**Branches and C source:**
- The milestone branch is `feat/m3`, cut from `main` at `c95fea1` or later.
- Lanes work in `.worktrees/<lane>` on `lane/<lane>`.
- `$NETHACK_SRC` is the absolute path of `NetHack-5.0.0/` in the main checkout. It is read-only, not in the repo and never committed. Every worktree has a symlink `NetHack-5.0.0` to it.
- Only the oracle kit builds or runs C. Product code and CI never do.

**Models:**
- X0, S1–S6, K1–K3, A0–A2 and O2 run on Opus.
- The terminal and browser slices run on Sonnet.
- Cw runs on Haiku.
- The review runs on Fable, as a find-then-refute Workflow.
- Repair and CI-fix agents use the model of the slice they fix.

**Reading C:**
- Read C through the logic map first:
  1. `python3 scripts/extract/c_logic.py --card <command or function>`;
  2. then `--sheet <function>` for every function you port;
  3. `sed` on a C file only for what a sheet leaves out.
- Your report lists the functions you carded and sheeted.
- Never write a C message or prompt from memory. Copy it from `data/nethack-5.0/logic-messages.tsv` (`grep -P '\t<function>\t'`) or from a trace. Your report lists the lookups.
- Where a trace in `tests/oracle/traces/` covers your code, replay it. For a new dice use, check it against `tests/oracle/dice/` where the draw is covered.

**Lane ownership:**
- `oracle`: `scripts/oracle/`, `tests/oracle/`.
- `sim`:
  - `crates/nethacked-{core,data,types,dungeon,arena}` (except `core/src/skills.rs` and the skill types in `types/src/lib.rs`);
  - in `crates/nethacked-sim`, everything except the files `weapons` owns;
  - `data/`, `scripts/extract/`, `Cargo.lock`;
  - `crates/nethacked-i18n/src/hero.rs` and the new `crates/nethacked-i18n/src/equipment.rs`.
- `weapons`:
  - `crates/nethacked-core/src/skills.rs` and the skill types in `crates/nethacked-types/src/lib.rs`;
  - the new sim files `src/skills/`, `src/wield.rs`, `src/throw.rs` and their tests;
  - the melee skill and two-weapon parts of `crates/nethacked-sim/src/combat.rs`;
  - `crates/nethacked-i18n/src/weapons.rs`.
- `agent`: `crates/nethacked-agent` and the rest of `crates/nethacked-i18n`.
- `terminal`: `crates/nethacked-tui`.
- `browser`: `crates/nethacked-wasm`, `web/play`, `web/js`, `web/index.html`, `scripts/build-cf.sh`.
- Chores (main checkout): `docs/`.
- `crates/nethacked-agent/tests/golden_determinism.rs`: either engine lane may update the expected values. See *Golden conflicts*.
- `crates/nethacked-py` and `crates/nethacked-pack` belong to no lane. A change that breaks them is a bug of the slice that made it.

**API rules:**
- After X0, no slice adds an `ActionAst` variant or a C extraction. A slice that needs one stops and reports.
- The engine lanes only add public API. A change that would break another lane's caller stops and reports.
- New `Command`, `PromptKind` and `Reply` variants are added in A0 only. A0 may add the minimal match arms in the terminal and wasm crates that keep them compiling.
- MCP, JSON-RPC, GraphQL and wasm `step` keep working and take the new action names.

**Goldens** (`golden_determinism.rs`):
- They may change in S1, S2, S3, S4, S5, S6, K1, K2 and K3.
- Such a slice updates the expected values in its commit. Its report lists each family's old value, its new value and the cause, checked by reverting the change locally.
- Anywhere else, a changed fingerprint is a bug to report.

**Game text:**
- All game text comes from the engine, in English and Ukrainian.
- `sim` strings go in `i18n/src/equipment.rs` (or `hero.rs` for hero-side lines). `weapons` strings go in `i18n/src/weapons.rs`. Both are `impl Messages` functions. Frontends hold no game text and no rules.

**Code rules:**
- Tables are never typed by hand (`scripts/check-no-static-tables.sh`). Production code outside `nethacked-data` and `nethacked-core` reads item data through the Ruleset.
- Code shape: a new or changed function is at most 60 lines, and a new or changed product file at most 500. A touched file over the cap ends no longer than it started. Splits go in their own `split: ...` commit. Run `python3 scripts/check-code-shape.py --base origin/main` before committing.
- New hero, item or session fields are `#[serde(default)]`, each with a load test that deletes the key from a saved JSON.
- New code cites C at function level: `// C: do_wear.c Ring_on`.
- Python scripts use the standard library only.

**Before every push or report,** run CI's whole gate locally:
1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets --locked -- -D warnings`
3. `cargo test --workspace --exclude nethacked-py --locked`
4. `cargo build -p nethacked-wasm --target wasm32-unknown-unknown --locked`
5. These doc checks:
   - `C_LOGIC_NO_CLANG=1 python3 scripts/tests/test_c_logic.py`
   - `bash scripts/check-doc-links.sh`
   - `bash scripts/check-no-static-tables.sh`
   - `python3 scripts/behaviour-coverage.py --check`
   - `python3 scripts/check-code-shape.py --base origin/main`
   - `python3 scripts/extract/c_logic.py --check` (regenerate with `--join`)
   - `python3 scripts/extract/c_tables.py --check`
   - `python3 scripts/extract/gen_rust.py --check`
   - `python3 scripts/parity-summary.py --check`
   - `python3 scripts/tests/test_code_shape.py`

Lane slices run their own crates' tests. The orchestrator runs the whole list at every gate.

**Commits:** subjects start with `feat:`, `fix:`, `split:`, `test:` or `docs:` and end with the attribution lines your harness gives you.

## Review Focus

Inputs the spec implies and a person will hit. Each has a test in the task in brackets.

1. **Taking off under a cloak.** Taking off body armor while a cloak is worn is refused with C's text and no time passes. Putting on a third ring is refused with C's "You're already wearing two rings." [S3, S4]
2. **Cursed items.** A cursed ring of teleportation cannot be removed. A cursed two-hander welds, and `x`, `w -` and `X` all refuse with C's welded text. [S4, K2]
3. **An old save.** A save from v0.5.1 loads. Its wielded weapon, quiver, suit and amulet are in the new worn state, and its intrinsics are `FROMOUTSIDE`. [S1, S2]
4. **Throwing more than the stack holds.** `t` with a count larger than the stack, a stack of one, or the wielded weapon: C's prompts and splits; nothing is duplicated or lost. [K3]
5. **Dying while levitating or strangling.** Death from strangulation, or a cursed ring of levitation removed by a remove curse effect, ends or lands as C does, and the end flow runs once. [S4, S5]

---

## Run protocol (orchestrator)

You read this plan, `docs/status.md`, worker reports and CI results. You never read code or diffs.

**Tick.** Each time you wake (start, an agent's completion notice, a CI result, a restart), make one pass, then end the turn:
1. Read `docs/status.md`. If a gate is in progress, continue it from its first unfinished step and do nothing else this tick.
2. For each agent that finished, save its reply verbatim to `~/.cache/nethacked-m3/reports/<slice>.md`. Then set the slice's row: state, commit, a one-line note. A reply of `stopped` is `blocked`.
3. **Tooling check.** If a report does not list carded and sheeted C functions and `logic-messages.tsv` lookups for the C it ported, send the agent one message asking it to do so and fix what that changes. This counts as its one failure retry.
4. Dispatch every `todo` slice whose predecessors are `done` and whose previous wave's gate is green. Mark it `running` first.
5. When every lane slice of the wave is `done`, run the gate.

**Cross-lane edge.** Before dispatching a slice with an *after* note, merge the other lane into its worktree: `git -C .worktrees/<lane> merge --no-edit lane/<other>`. If the conflict is in `golden_determinism.rs` only, go to *Golden conflicts*. Any other conflict: stop and ask.

**Golden conflicts.**
1. In the merging worktree, take the current side of `golden_determinism.rs`.
2. Dispatch a Sonnet agent with both slices' golden lines. It runs the golden test, sets the expected values to the printed actual ones, and checks that every moved family is explained by one of the two reports' causes. It reports any family neither cause explains as `blocked`.

**Concurrency.** At most five agents at once.

**Dispatch.** One `Agent` call per slice, `subagent_type: general-purpose`, with the model the task names. Use this prompt, verbatim apart from the blanks:

```text
You are the worker for slice <ID> of NetHackED milestone M3.
Worktree: <absolute path> (branch <branch>). C source: NETHACK_SRC=<absolute path>.
Read docs/workflow.md, then in docs/superpowers/plans/2026-12-11-m3-equipment.md
read lines <a>-<b> (Global Constraints) and <c>-<d> (your task). Read nothing else first.
Handoff from the previous slice in your lane: <its handoff lines, or "none">.
Handoff from the slice you depend on in another lane: <its handoff lines, or "none">.
Extra step from the orchestrator: <text, or "none">.
Do the steps in order. Commit in your worktree. Do not push.
Reply with the report format from docs/workflow.md, plus a `tools:` line listing
the C functions you carded and sheeted, the logic-messages.tsv lookups and the
traces you replayed, and nothing else.
```

**Strings.** A report's `strings:` lines go as the `Extra step` to the next agent-lane slice dispatched.

**Failure.**
- On `blocked`, do not design a fix.
- If the report names one small concrete cause, send the agent one instruction of at most five lines.
- Otherwise dispatch a fresh agent of the same model with the report as the handoff, once per slice.
- After that the slice stays `blocked`. Write the question under *Waiting on the owner* in `docs/status.md`.

**Gate.** In the main checkout:
1. Merge each lane with work in the wave (`git merge --no-ff lane/<lane>`).
2. Run the whole local check from the Global Constraints. Regenerate the generated docs if a check says stale.
3. Dispatch Cw with the wave's `rows:` lines, then push `feat/m3`.
4. Wait for CI with one background command:
   `until id=$(gh run list -b feat/m3 -c "$(git rev-parse HEAD)" -w CI --json databaseId --jq '.[0].databaseId') && [ -n "$id" ]; do sleep 10; done; gh run watch "$id" --exit-status >/dev/null; echo "ci=$? id=$id"`.
5. **Red:** dispatch a fresh agent of the owning lane with `gh run view <id> --log-failed | tail -40`. A second red run at the same gate: stop and ask.
6. **Green:** record the gate in `docs/status.md` and post a progress note to the hub. Fast-forward every lane worktree (`git -C .worktrees/<lane> merge --ff-only feat/m3`), then start the next wave.

**GitHub.** Push only `feat/m3`. Write through `gh` as the owner: `GH_TOKEN="$(gh auth token --user "$(gh repo view --json owner --jq .owner.login)")" gh ...`. Never print a token.

**Restart.** Resume from `docs/status.md` and the saved reports. A slice marked `running` with no live agent is dispatched again with this handoff: "an earlier worker may have left work in the worktree; run `git status` and `git log --oneline feat/m3..HEAD` first".

| Wave | `sim` | `weapons` | `agent` | `oracle` and frontends |
|---|---|---|---|---|
| Prep | | | | P |
| 0 | X0 → S1 | | A0 (after X0) | O2 |
| 1 | S2 → S3 → S4 | K1 (after X0) → K2 (after S2) | A1 (after S4) | T1 · W1 (after A1) |
| 2 | S5 → S6 | K3 | A2 (after K3) | T2 · W2 (after A2) |
| Review | | | | R, repairs, Cw, PR, V |

---

### Task P: Prep (orchestrator)

- [ ] `git switch -c feat/m3` from `main`; push it.
- [ ] Create the worktrees `oracle`, `sim`, `weapons`, `agent`, `terminal` and `browser` on `lane/<lane>`, each with the `NetHack-5.0.0` symlink.
- [ ] `mkdir -p ~/.cache/nethacked-m3/reports`.
- [ ] Set the board in `docs/status.md` (one row per slice, all `todo`). Commit it with this plan and the spec, then push.

### Task X0: Extraction and actions (Opus, lane `sim`)

**Files:**
- Modify `scripts/extract/c_tables.py` and `gen_rust.py`, and the generated files in `crates/nethacked-data/src/generated/`.
- Modify `crates/nethacked-data/src/{items,ruleset}.rs` and `crates/nethacked-core/src/ast.rs`.
- Modify `crates/nethacked-sim/src/actions/mod.rs`.
- Create stub modules `crates/nethacked-sim/src/{wear,wield,throw}.rs` and `src/skills/mod.rs`, and `crates/nethacked-i18n/src/{equipment,weapons}.rs`.

**Interfaces produced:**
- `nethacked_data::Prop` (C `prop_types`, with C's numeric values), `Prop::name()` (C `propertynames[]`, English), `Prop::ALL`.
- `ItemDef.oprop: Option<Prop>` (C `oc_oprop`). This replaces `worn_property` and `WornProperty`; migrate their readers.
- `nethacked_data::WornMask` with C's `W_*` bits from `prop.h`.
- `nethacked_data::Skill` (C `p_skills`, values 0–37), `SkillLevel` (C `P_ISRESTRICTED`..`P_GRAND_MASTER`), `role_skill_max(RoleId, Skill) -> SkillLevel` from `u_init.c` `Skill_*` (and the `Skill_*` of every role).
- New `ActionAst` variants: `PutOn { item, hand: Option<RingHand> }`, `TakeOff(usize)`, `TakeOffAll(Vec<usize>)`, `WieldHands`, `QuiverEmpty`, `Swap`, `TwoWeapon`, `Throw { item, count: Option<u32>, dir }` and `Enhance(Skill)`. Keep `Wear` and `Remove` as they are. Each reaches a stub `pub(crate) fn` in its module that returns C's "not yet" refusal: an empty Refused, with the reason in the event.
- The text action names for MCP, JSON-RPC and GraphQL, and wasm `step`: `puton`, `takeoff`, `takeoffall`, `wieldhands`, `quiverempty`, `swap`, `twoweapon`, `throw`, `enhance`.

- [ ] Card and sheet: `setworn`, `Ring_on`, `dowear`, `doputon`, `dothrow`, `enhance_weapon_skill`, `skill_init`. Read `include/prop.h`, `include/skills.h`, `timeout.c propertynames` and `u_init.c Skill_*` through the extractor.
- [ ] Tests (`crates/nethacked-data/tests/m3_tables.rs`):
  - `prop_ids_are_cs`: `Prop::FireRes as u8 == 1`, `Prop::Antimagic == 12`, `Prop::Levitation == 48`, `Prop::Regeneration == 57`, `Prop::Reflecting == 65`, `Prop::FreeAction == 66`, `Prop::Lifesaved == 68` and the last id.
  - `prop_names_are_cs`: `Antimagic.name() == "magic resistance"`, `Regeneration.name() == "HP regeneration"`.
  - `every_oc_oprop_maps`: 80 objects have `oprop`, matching `objects.toml`'s `property`; the ring of regeneration has `Regeneration`; the cloak of magic resistance has `Antimagic`.
  - `skills_are_cs`: `Skill::Dagger == 1`, `Bow == 20`, `UnicornHorn == 27`, `BareHanded == 35`, `Riding == 37`.
  - `archeologist_skills`: Pick-axe Expert, Dagger Basic, Sling Skilled, Bare hands Expert; a skill not in `Skill_A` is Restricted.
- [ ] Tests (`crates/nethacked-agent/tests/m3_actions.rs`): each new action name parses through the text API and through JSON-RPC, and returns Refused with no turn spent.
- [ ] `ActionAst` serde: a save or tape with the old variants still loads.
- [ ] Goldens must not move. Run the whole local check, then commit.
- **Report handoff:** the interface names above, for S1, K1 and A0.

### Task S1: Property model (Opus, lane `sim`, after X0)

**Files:**
- Create `crates/nethacked-sim/src/props.rs` and `src/props/` as needed.
- Modify the readers of the hero's `Intrinsics` and of `effective_hero_intrinsics`, found with `grep -rn 'intrinsics\.\|effective_hero_intrinsics' crates/nethacked-sim/src`.

**Interfaces produced:**
- `HeroProps` with `intrinsic: u32` (timeout in C's `TIMEOUT` bits plus `FROMOUTSIDE`, `FROMEXPER`, `FROMRACE`, `FROMFORM`), `extrinsic: u32` (`WornMask` bits) and `blocked: u32` per `Prop`. It is saved on the hero with `#[serde(default)]`.
- On `SimulationWorld`, C's `youprop.h` predicates for every property M3 reads or sets, named for C: `fire_resistance()`, `antimagic()`, `reflecting()`, `free_action()`, `regeneration()`, `levitation()` and so on, each with `// C: youprop.h <Macro>`.
- `set_intrinsic(prop, from_bits)`, `clear_intrinsic(prop, from_bits)` and `incr_itimeout(prop, n)`.
- `nh_timeout` handling for levitation, fast, see invisible, sleepy and strangled, at C's turn-loop place. Each expiry runs its C dialogue or effect: `float_down` is a stub that S4 fills.

- [ ] Card and sheet: the `youprop.h` macros you port (sheet `nh_timeout`, `float_down`, `HFast`-using code as needed), `adjabil`, `u_init` race intrinsics, `pluslvl` level abilities.
- [ ] Migration: race intrinsics go to `FROMRACE`, `progress.level_intrinsics` to `FROMEXPER`, and other `Intrinsics` booleans to `FROMOUTSIDE`. Monsters keep `Intrinsics`.
- [ ] Every hero-side reader moves to a predicate. `effective_hero_intrinsics` and the `Lifesaved` and half-physical-damage helpers become `extrinsic` bits that S2 sets. Until S2, set them where they are set today.
- [ ] Tests (`crates/nethacked-sim/tests/props_tests.rs`):
  - `old_save_maps_intrinsics`: a v0.5.1 JSON with `fire_resistance: true` loads with `FROMOUTSIDE` on `FireRes`; an elf's sleep resistance is `FROMRACE`.
  - `level_ability_is_fromexper`: a Valkyrie reaching XL 7 gets `Fast` from `FROMEXPER`.
  - `timeout_runs_out`: levitation set to 3 turns floats down on the fourth with C's `float_down` text (stub text until S4).
  - `predicate_reads_extrinsic`: setting a `WornMask::ARM` extrinsic on `Antimagic` makes `antimagic()` true.
- [ ] Goldens: may move. Report each family's old and new value and the cause.
- **Report handoff:** the predicate list and every reader you moved, for S2 and K1.

### Task O2: Oracle traces (Opus, lane `oracle`)

**Files:** `scripts/oracle/scenarios/*.{lua,script}`, `tests/oracle/traces/*.trace`, `tests/oracle/README.md`.

- [ ] Record each scenario in the spec's Part 10 table. Use `u.giveobj(obj.new("..."))` for items and the existing debug flags. If C cannot stage a scenario in wizard mode, say so in the report and the README, and record nothing for it.
- [ ] Each trace has its header and `end-` keys, as the README describes.
- [ ] `cargo test -p nethacked-sim --locked` still passes (the existing replays).
- **Report handoff:** the list of traces with what each covers, for the slices that replay them (S3, S4, S5, K2, K3).

### Task A0: Commands and keymap (Opus, lane `agent`, after X0)

**Files:** `crates/nethacked-agent/src/{command,keymap,commands,arms}.rs`, new files as needed, `crates/nethacked-agent/tests/`. Add only minimal match arms in `crates/nethacked-tui` and `crates/nethacked-wasm`.

**Interfaces produced:**
- `Command` variants: `TakeOffAll`, `Swap`, `TwoWeapon`, `Throw`, `Enhance`, `SeeAll`, `SeeWeapon`, `SeeArmor`, `SeeRings`, `SeeAmulet`, `SeeTools`.
- `PromptKind` and `Reply` as needed for the ring-hand question (C: "Which ring-finger, Right or Left? [rl]") and multi-select menus.
- `Wear` and `PutOn` are separate commands; so are `TakeOff` and `Remove`.

- [ ] Card the commands: `doddoremarm`, `doswapweapon`, `dotwoweapon`, `dothrow`, `enhance_weapon_skill`, `doprwep`, `doprarm`, `doprring`, `dopramulet`, `doprtool`, `doprinuse`.
- [ ] Map C's keys from the generated commands table: `A`, `x`, `X`, `t`, `M-e` and `#enhance`, and `*`, `)`, `[`, `=`, `"`, `(`.
- [ ] `w -` sends `WieldHands`; `Q -` sends `QuiverEmpty`. Until the engine slices land, each new command returns the engine's refusal, as X0 made it.
- [ ] Tests (`crates/nethacked-agent/tests/m3_commands.rs`): each key resolves to its command, `w -` and `Q -` reach their actions, and the ring-hand prompt round-trips a reply.
- [ ] Goldens must not move.

### Task S2: Worn state, AC and MC (Opus, lane `sim`, after S1)

**Files:** create `crates/nethacked-sim/src/worn.rs`; modify `actions/equipment.rs`, `command_frame.rs` and `ad_effects.rs` (magic cancellation), and `world.rs` (fields and migration, ending no longer than it started).

**Interfaces produced:**
- `Worn` with C's slots (`uarm`, `uarmc`, `uarmh`, `uarms`, `uarmg`, `uarmf`, `uarmu`, `uamul`, `uleft`, `uright`, `ublindf`, `uwep`, `uswapwep`, `uquiver`) and `twoweap: bool`.
- `setworn(item: Option<ItemId>, mask: WornMask)` and `setnotworn(item)`, as `worn.c` does, keeping `HeroProps.extrinsic` from `ItemDef.oprop`.
- `find_ac()` and `magic_negation()` as C.

- [ ] Card and sheet: `setworn`, `setnotworn`, `find_ac`, `magic_negation` (mhitu.c), `wearslot`.
- [ ] Migrate `EquipmentState`, `wielded_item` and `Hero.quivered_item` into `Worn`. Old saves load; test this by deleting keys.
- [ ] AC: C's terms, including rings of protection (spe), the amulet of guarding (+2) and `HProtection & INTRINSIC` (`u.ublessed`). `uspellprot` is a field kept at 0 until spells set it; note it on the gaps line.
- [ ] MC: worn `Protection` gives +1 and the amulet of guarding +2, as C does.
- [ ] Tests (`crates/nethacked-sim/tests/worn_tests.rs`):
  - `cloak_of_mr_gives_antimagic`: a Wizard's starting cloak makes `antimagic()` true.
  - `ring_of_protection_ac`: a +2 ring of protection lowers AC by 2.
  - `guarding_ac_and_mc`: the amulet of guarding gives AC -2 and MC +2.
  - `old_save_worn_state`: a v0.5.1 save's suit, amulet, wielded weapon and quiver land in their slots.
  - Replay `ring-protection-ac`.
- [ ] Goldens: may move (the Wizard's MR). Report the causes.
- **Report handoff:** `Worn` and `setworn` for K2 and S3.

### Task S3: Wear and take off armor (Opus, lane `sim`, after S2)

**Files:** `crates/nethacked-sim/src/wear.rs` and `src/wear/` (new), `i18n/src/equipment.rs`.

- [ ] Card `dowear`, `dotakeoff` and `doddoremarm`. Sheet `canwearobj`, `accessory_or_armor_on`, `armor_or_accessory_off`, `select_off`, `armoroff`, `stop_donning`, `Armor_on`/`_off`, `Boots_on`/`_off`, `Cloak_on`/`_off`, `Helmet_on`/`_off`, `Gloves_on`/`_off`, `Shield_on`/`_off`, `Shirt_on`/`_off`, `dragon_armor_handling` and `adj_abon`.
- [ ] Every armor slot can be worn and taken off with C's slot rules (cloak over suit, shield and two-hander, gloves and a welded weapon, boots and wounded legs: the legs part is a gap if the engine has no wounded legs), delays and texts.
- [ ] `A` takes off a list in C's order.
- [ ] A cursed item is refused with C's text and no time passes.
- [ ] Remove the old suit-only path; the dressing delay becomes C's `afternmv` model.
- [ ] Each armor's on and off effects: speed boots, levitation boots (through S1's `float_up` stub), fumble boots, elven boots, the cloaks of invisibility, displacement, magic resistance and protection, the helms of brilliance and telepathy, the helm of opposite alignment, the gauntlets of power, dexterity and fumbling, the shield of reflection, and dragon scales.
- [ ] Tests (`crates/nethacked-sim/tests/wear_tests.rs`):
  - `body_armor_under_cloak_refused`: Review Focus 1.
  - `plate_mail_delay`: delay 5, the hero is busy and the done message appears on the fifth turn.
  - `cursed_helmet_stays`: C's text and no time passes.
  - `gauntlets_of_power_str_25`.
  - `speed_boots_fast`.
  - `takeoff_all_order`.
  - Replay `wear-plate` and `wear-cursed`.
- [ ] Goldens: may move. Report the causes.

### Task S4: Rings, amulets and eyewear (Opus, lane `sim`, after S3)

**Files:** `crates/nethacked-sim/src/wear/` (accessories), `i18n/src/equipment.rs`.

- [ ] Card `doputon` and `doremring`. Sheet:
  - `Ring_on`, `Ring_off`, `Ring_gone`, `Ring_off_or_gone`, `Amulet_on`, `Amulet_off`, `Blindf_on`, `Blindf_off`;
  - `float_up`, `float_down` (the hero's part);
  - `learnring`;
  - `choke` and the strangulation countdown in `nh_timeout`;
  - `change_sex` for the amulet of change.
- [ ] Put on and remove all 28 rings and 13 amulets, with C's texts.
  - The ring-hand question works.
  - Two rings and one amulet at most.
  - A cursed ring stays on.
  - Each ring's and amulet's property is set or cleared through `setworn`.
  - The charged rings (adornment, gain strength and constitution, increase accuracy and damage, protection) change what C changes.
- [ ] Strangulation counts down from 6 and kills with C's killer and text.
- [ ] Eyewear: blindfold, towel, lenses.
- [ ] A ring or amulet whose effect needs a later system names its milestone on the gaps line: polymorph (M7), stealth and conflict in monster AI (M5), magical breathing underwater (M6).
- [ ] Tests (`crates/nethacked-sim/tests/accessory_tests.rs`):
  - `third_ring_refused`;
  - `cursed_ring_stays`;
  - `levitation_ring_floats_and_lands`;
  - `strangulation_kills_on_sixth_turn`;
  - `amulet_of_change_changes_sex_and_is_used_up`;
  - `gain_strength_ring_adds_spe`;
  - `every_ring_and_amulet_puts_on` (loops over the catalog and asserts no Refused for an uncursed one).
  - Replay `ring-levitation` and `amulet-strangulation`.
- [ ] Goldens: may move. Report the causes.

### Task K1: Weapon skills (Opus, lane `weapons`, after X0)

**Files:** `crates/nethacked-sim/src/skills/` (new), `crates/nethacked-core/src/skills.rs`, the skill types in `crates/nethacked-types/src/lib.rs`, the melee skill part of `crates/nethacked-sim/src/combat.rs`, `i18n/src/weapons.rs`.

- [ ] Card `enhance_weapon_skill`. Sheet `skill_init`, `use_skill`, `can_advance`, `could_advance`, `peaked_skill`, `skill_advance`, `weapon_type`, `weapon_hit_bonus`, `weapon_dam_bonus`, `slots_required` and `add_weapon_skill`/`lose_weapon_skill`.
- [ ] C's skill list replaces `SkillClass`. Role maximums and starting skills come from X0's tables, and each starting weapon's skill starts at Basic as C does.
- [ ] Old saves map the 7 old classes to C's skills.
- [ ] Practice through `use_skill` at C's melee call sites (in `hmon`). `#enhance` runs C's checks and advances a skill. `ActionAst::Enhance` replaces the terminal's direct call.
- [ ] Melee reads the weapon's skill from `item_skill`, not from the name.
- [ ] Tests (`crates/nethacked-sim/tests/skills_tests.rs`):
  - `valkyrie_long_sword_basic_and_max_expert`;
  - `practice_reaches_can_advance` (20 successful hits with a dagger at Unskilled for a role whose maximum allows it, per C's `practice_needed_to_advance`);
  - `enhance_spends_slots`;
  - `restricted_skill_never_advances`;
  - `old_save_skills_map`.
  - Replay `enhance` when O2 has it (merge `lane/oracle` first).
- [ ] Goldens: may move (melee to-hit and damage). Report the causes.
- **Report handoff:** skill API names for K2, K3 and A2.

### Task K2: Wielding (Opus, lane `weapons`, after S2; merge `lane/sim` first)

**Files:** `crates/nethacked-sim/src/wield.rs` and its directory, the two-weapon part of `combat.rs`, `i18n/src/weapons.rs`.

- [ ] Card `dowield`, `doswapweapon`, `dowieldquiver` and `dotwoweapon`. Sheet `ready_weapon`, `wield_ok`, `welded`, `weldmsg`, `doquiver_core`, `can_twoweapon`, `untwoweapon`, `set_twoweap`, `uwepgone`, `uswapwepgone`, `uqwepgone`, `touch_petrifies` (the wield case) and the two-weapon part of `hmon`/`attack` (uhitm.c).
- [ ] Wield anything C allows, with C's checks and texts:
  - a worn item;
  - a two-hander with a shield;
  - a cockatrice corpse bare-handed (stoning as C);
  - welding.
- [ ] `w -`, `x` (with C's swap and its time) and `Q`/`Q -` work. `X` toggles two-weapon combat with C's checks, and melee makes the second attack as C does.
- [ ] Remove `handle_wield` and the quiver checks the old code had.
- [ ] Tests (`crates/nethacked-sim/tests/wield_tests.rs`):
  - `cursed_two_hander_welds` (Review Focus 2);
  - `swap_takes_a_turn_and_swaps`;
  - `two_hander_with_shield_refused`;
  - `twoweapon_needs_skill_and_two_one_handers`;
  - `cockatrice_corpse_bare_handed_stones`;
  - `wield_hands_and_empty_quiver`.
  - Replay `wield-cursed` and `swap-and-twoweapon`.
- [ ] Goldens: may move. Report the causes.

### Task A1: Wear, put on, take off all, see-worn (Opus, lane `agent`, after S4; merge `lane/sim` first)

- [ ] Sheet `wear_ok`, `puton_ok`, `takeoff_ok`, `remove_ok`, `select_off`, `doprinuse` and the `dopr*` functions.
- [ ] Each command's item prompt offers what C's callback offers, with C's prompt text and its `[... or ?*]` letters.
- [ ] The ring-hand question.
- [ ] `A` shows C's menu.
- [ ] The see-worn commands print C's lines.
- [ ] Tests (`crates/nethacked-agent/tests/wear_commands.rs`):
  - the prompts and offered letters for a Valkyrie with a spare ring;
  - `A` with three items;
  - `[` with nothing worn ("You are not wearing any armor." from the TSV).

### Task T1 and W1: Frontends, wear and put on (Sonnet, lanes `terminal` and `browser`, after A1; merge `lane/agent` first)

- [ ] Draw the new prompts and menus through the existing prompt and menu code. Add no game text.
- [ ] Run a Valkyrie in a pty (terminal) or a browser (Playwright, screenshots only under `.playwright-mcp/`, deleted afterwards) through: `W` a spare item, `T` it, `P` a ring with the hand question, `R` it, `[`, `=`.
- [ ] Report the lines seen.

### Task S5: Property effects (Opus, lane `sim`, after S4)

**Files:** the turn loop (`moveloop.rs`, `turns.rs`), `regen` code, new `crates/nethacked-sim/src/props/effects.rs`, `i18n/src/equipment.rs`.

- [ ] Sheet:
  - `regen_hp` and `u_regen_pw` (Regeneration, Energy_regeneration, the sleep bonus);
  - `gethungry`'s accessory terms (Hunger, Slow digestion, Conflict, Regeneration, the ring and amulet charge);
  - `moveloop_core` (searching `dosearch0`, teleportitis `tele` with teleport control's question, warning `display_warning` where the screen allows);
  - `sleep_dialogue` and the Sleepy timeout;
  - `adjattrib` (sustain ability);
  - the paralysis and slowing sites with `Free_action`;
  - sleep resistance in `fall_asleep` callers;
  - see invisible and invisibility in what the engine draws;
  - telepathy when blind.
- [ ] Level teleport, polymorph and the monster-side readers go on the gaps line with M5, M6 or M7.
- [ ] Tests (`crates/nethacked-sim/tests/prop_effects_tests.rs`):
  - `regeneration_heals_each_turn`;
  - `slow_digestion_stops_hunger`;
  - `hunger_ring_doubles`;
  - `free_action_resists_paralysis`;
  - `sustain_ability_blocks_loss`;
  - `teleportitis_with_control_asks`;
  - `searching_finds_hidden_door`.
  - Replay `ring-regeneration-rest`.
- [ ] Goldens: may move. Report the causes.

### Task S6: Encumbrance (Opus, lane `sim`, after S5)

- [ ] Sheet `near_capacity`, `calc_capacity`, `lift_object`, `lift_object`'s prompts, the stairs check in `doup`/`dodown` (`near_capacity() > SLT_ENCUMBER`), and the levitation checks on stairs and pickup.
- [ ] Partial-stack pickup with C's count question is in scope only if C's `lift_object` asks it here. Otherwise it goes on the gaps line (M4, stacks).
- [ ] Tests:
  - `stressed_cannot_climb`;
  - `pickup_asks_when_it_would_burden`;
  - `levitating_cannot_go_down_or_pick_up`.
- [ ] Goldens: may move. Report the causes.

### Task K3: Throwing and firing (Opus, lane `weapons`, after K2)

**Files:** `crates/nethacked-sim/src/throw.rs` and its directory, `i18n/src/weapons.rs`. Remove the fixed values in `actions/ranged.rs` `handle_fire`.

- [ ] Card `dothrow`, `dofire` and `throwit`. Sheet:
  - `throw_ok`, `ok_to_throw`, `throw_obj` (multishot, with the role, race and skill bonuses);
  - `throwit`, `throwing_weapon`, `thitmonst`, `tmiss`, `hmon` (the missile parts);
  - `breaktest`, `breakmsg`, `breakobj` (the objects the engine has);
  - `boomhit`, `toss_up`, `hurtle` (if the engine needs it; else a gap);
  - `throw_gold`, `splitobj`;
  - `bhit`, if the engine has no fitting path.
- [ ] `t` with a count, `f` with and without a quiver (C 5.0 `dofire`'s fill-the-quiver behaviour), launchers and ammunition, range from weight and strength, landing, breakage of potions and glass where the engine has the object, the boomerang's path, and throwing up and down.
  - Mjollnir's return and artifact missiles are M7.
- [ ] `use_skill` at C's throwing call sites.
- [ ] Tests (`crates/nethacked-sim/tests/throw_tests.rs`):
  - `daggers_multishot_split_the_stack` (Review Focus 4);
  - `count_larger_than_stack`;
  - `throw_wielded_asks`;
  - `arrows_need_a_bow`;
  - `boomerang_returns`;
  - `throw_up_falls_on_head`.
  - Replay `throw-daggers`, `fire-arrows` and `throw-up`; check every new draw against `tests/oracle/dice/` where it is covered.
- [ ] Goldens: may move (arena fire). Report the causes.

### Task A2: `#enhance`, throw and fire prompts, dumplog skills (Opus, lane `agent`, after K3; merge `lane/weapons` first)

- [ ] Sheet `enhance_weapon_skill` (its menu and texts), `throw_ok`, `doquiver_core`'s prompts and `dump_weapon_skill` (or the dumplog's skills section in `end.c`).
- [ ] `#enhance` shows C's menu and advances through `ActionAst::Enhance`.
- [ ] `t` asks for the item and count, then the direction. `f` with an empty quiver follows C.
- [ ] The dumplog gains C's skills section. Move the Dumplog row's "skills" part from M7 to done.
- [ ] Tests (`crates/nethacked-agent/tests/weapons_commands.rs`):
  - the enhance menu for a Valkyrie after practice;
  - `t` with a count;
  - the dumplog skills section.

### Task T2 and W2: Frontends, weapons (Sonnet, lanes `terminal` and `browser`, after A2; merge `lane/agent` first)

- [ ] Terminal: remove `show_enhance_modal` and its direct world call; `#enhance` uses the engine's menu.
- [ ] Both: run a Valkyrie through `x`, `X`, `t` with daggers, `f` with an empty quiver, `#enhance`, and a ring of levitation's float up and down. Report the lines seen.

### Task Cw: Wave chore (Haiku, main checkout, after each wave's merges)

As in M2: update the parity rows from the wave's `rows:` lines, regenerate `parity-summary.py`, keep evidence columns to code names, and commit `docs: parity rows after wave <n>`.

### Task R: Review, repair, pull request (orchestrator)

1. Run a find-then-refute Workflow on Fable over `git diff main...feat/m3`, in four areas:
   - properties and worn state;
   - wear and accessories;
   - weapons;
   - commands and frontends.
   Each finder gets the logic map and the TSV. Each finding is checked by a refuter that reruns its input. Save the result to `~/.cache/nethacked-m3/reports/R.json`.
2. Give each lane one repair agent with its confirmed findings.
3. Merge, run the whole local check, run Cw, push.
4. Open the PR into `main` as the owner. Its body lists:
   - the exit rows;
   - the moved parts with their milestones;
   - every golden change with its cause;
   - the review's results.
   Merge it when CI is green.

### Task V: Release v0.6.0 (orchestrator)

1. Bump all 12 crates to 0.6.0 and run `cargo update -w`. Update the roadmap's Done table and the status board. Open the release PR and merge it when CI is green.
2. Create the annotated tag, then `gh release create --verify-tag` with notes in the v0.5.1 style.
3. Run `scripts/build-cf.sh` and a local Playwright smoke test of `deploy/cloudflare/dist`: pick a role, `W`, `P`, `t`, `#enhance`, `#quit`.
4. Run `cd deploy/cloudflare && npx wrangler deploy` and check the live `nethacked-build` meta.
5. Post a hub progress note, then remove the worktrees and `lane/*` branches.
