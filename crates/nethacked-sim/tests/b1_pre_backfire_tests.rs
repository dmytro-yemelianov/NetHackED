//! P11a-B1-PRE-API1: the successful cursed wand backfire (zap.c:2604-2614,
//! 2647-2652) on the legacy zap route, composed over the EQ03 losehp seam, the
//! reused whole-disposal machinery (no dust) and the HE02 exercise. Public
//! fixtures F-B1PRE-01..11 and F-B1PRE-15. F-B1PRE-12/16 live in-crate in
//! `actions/wand_legacy.rs`, F-B1PRE-13 in the item-effects oracle tests and
//! F-B1PRE-14 in `world.rs`.
//!
//! Every fixture is outside any shop at turn <= 50 (maybe_wail not modelled).
//! "Wait-twin": the pre-action world with the action's expected effects
//! applied by hand, then `Wait` (one `hero_act(NORMAL_SPEED)`); the zap world
//! must equal it whole-state (event log aside) and RNG-exact.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::{CharacterConfig, ItemKindId as I, MonsterSpeciesId};
use nethacked_sim::actions::wand::ports::WandDraw;
use nethacked_sim::progress::{A_CON, A_STR};
use nethacked_sim::world::{BillCreditor, BillTerms, BillValuation};
use nethacked_sim::{ActionAst, GameEvent, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, Locale, PolymorphForm, Tile};
use rand::{Rng, RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERO: Coord = Coord::new_unchecked(20, 10);
const REFUSAL: &str = "You cannot zap that wand: its accounting is inconsistent.";

/// Unpolymorphed hero at 50/50 HP, Str/Con 16 (capacity 850), AEXE 0, turn
/// 1, nothing carried, no monsters, plain room, outside any shop.
fn world() -> SimulationWorld {
    let mut w = one_hero::with(33, CharacterConfig::default());
    let pid = w.player_id;
    w.locale = Locale::En;
    w.arena.actors.retain(|id, _| id == pid);
    w.arena.items.clear();
    w.unpaid_items.clear();
    w.billing = Default::default();
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.recompute_hero_ac();
    w.object_timers = Default::default();
    w.set_uwep(None);
    w.set_uquiver(None);
    w.hero.mount = None;
    // Pre-existing: SkillTree.skills is a HashMap (process-random save order).
    w.hero.skills.skills.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[pid].coord = HERO;
    set_hp(&mut w, 50, 50);
    w.scheduler.turn = 1;
    w.scheduler.hero_energy = 12;
    w.scheduler.hero_speed = 12;
    w.progress.attr_base[A_STR] = 16;
    w.progress.attr_base[A_CON] = 16;
    w.progress.attr_exercise = [0; 6];
    // C attrib.c AVAL: at the cap a zap's exercise(A_WIS) draws nothing; a
    // known wand has nothing left to teach
    w.progress.attr_exercise[nethacked_sim::Attr::Wis.index()] = 50;
    w.makeknown(I::WAN_FIRE);
    w
}

/// Unpolymorphed hero whose player actor (the HP authority) is at `hp/max`.
fn set_hp(w: &mut SimulationWorld, hp: i32, max_hp: i32) {
    let pid = w.player_id;
    w.hero.polymorph = None;
    w.hero.base_hp = hp;
    w.hero.base_max_hp = max_hp;
    w.arena.actors[pid].hp = hp as u32;
    w.arena.actors[pid].max_hp = max_hp as u32;
}

/// Polymorphed into a goblin (eyed form); the player actor mirrors the form.
fn set_polymorphed(w: &mut SimulationWorld, form: (i32, i32), base: (i32, i32)) {
    let pid = w.player_id;
    w.hero.base_hp = base.0;
    w.hero.base_max_hp = base.1;
    w.hero.polymorph = Some(PolymorphForm {
        monster_id: usize::from(MonsterSpeciesId::GOBLIN.0),
        hp: form.0,
        max_hp: form.1,
        duration: 100,
    });
    w.arena.actors[pid].hp = form.0 as u32;
    w.arena.actors[pid].max_hp = form.1 as u32;
}

fn carry(w: &mut SimulationWorld, kind: I, buc: Buc) -> ItemId {
    let item = w
        .ruleset
        .create_item_record_by_id(kind, ItemLocation::CarriedBy(w.player_id), buc)
        .unwrap();
    w.arena.spawn_item(item)
}

/// Canonical wand of fire with `q` units and `spe` charges.
fn wand(w: &mut SimulationWorld, buc: Buc, spe: i8, q: u32) -> ItemId {
    let id = carry(w, I::WAN_FIRE, buc);
    w.arena.items[id].enchantment = spe;
    w.arena.items[id].quantity = q;
    w.arena.items[id].weight = 7 * q;
    id
}

/// The last reported tier is the start tier (no stale encumbrance report).
fn pin_tier(w: &mut SimulationWorld) -> EncumbranceTier {
    let tier = w.hero_encumbrance();
    w.progress.last_reported_encumbrance = tier;
    tier
}

fn zap() -> ActionAst {
    ActionAst::ZapWand {
        dir: Direction::East,
        energy: 6,
    }
}

fn log(text: &str) -> GameEvent {
    GameEvent::LogMessage { text: text.into() }
}

fn explosion(q: u32) -> GameEvent {
    // The q>1 plural keeps C's fixed verb: Rust-only, no C oracle.
    log(if q == 1 {
        "The wand of fire suddenly explodes!"
    } else {
        "The wands of fire suddenly explodes!"
    })
}

/// Action-owned draws from `rng`: the gate, `dice` faces, then the exercise roll.
fn script(rng: &ChaCha8Rng, dice: usize) -> (u32, Vec<u32>, u32) {
    let mut rng = rng.clone();
    let gate = WandDraw::Below(100).sample(&mut rng);
    let faces = (0..dice)
        .map(|_| WandDraw::SignedDie(6).sample(&mut rng))
        .collect();
    let roll = rng.random_range(0..2u32);
    (gate, faces, roll)
}

/// First seed from `from` whose action-owned draws satisfy `accept` (bounded
/// search; precedent tests/he02_zap_exercise_tests.rs:65-71).
fn seeded_from(from: u64, dice: usize, accept: impl Fn(u32, &[u32], u32) -> bool) -> ChaCha8Rng {
    (from..from + 2_000_000)
        .map(ChaCha8Rng::seed_from_u64)
        .find(|rng| {
            let (gate, faces, roll) = script(rng, dice);
            accept(gate, &faces, roll)
        })
        .expect("bounded seed search")
}

fn seeded(dice: usize, accept: impl Fn(u32, &[u32], u32) -> bool) -> ChaCha8Rng {
    seeded_from(0, dice, accept)
}

/// Recorded literals: the first matches of the bounded search from seed 0
/// for gate 0 and faces [1, 2, 6] (raw 9), with exercise roll 0 / 1.
const FACES_1_2_6_ROLL0: u64 = 43_693;
const FACES_1_2_6_ROLL1: u64 = 165_475;

/// `rng` advanced by the gate, `dice` faces and (optionally) the exercise roll.
fn advanced(rng: &ChaCha8Rng, dice: usize, exercise: bool) -> ChaCha8Rng {
    let mut rng = rng.clone();
    WandDraw::Below(100).sample(&mut rng);
    for _ in 0..dice {
        WandDraw::SignedDie(6).sample(&mut rng);
    }
    if exercise {
        let _ = rng.random_range(0..2u32);
    }
    rng
}

/// Sum of the scripted faces (C `d(n, 6)`).
fn raw(rng: &ChaCha8Rng, dice: usize) -> i32 {
    script(rng, dice).1.iter().sum::<u32>() as i32
}

/// Whole serialized state with the session event log normalised.
fn state(w: &SimulationWorld) -> serde_json::Value {
    let mut value = serde_json::to_value(w).unwrap();
    value
        .as_object_mut()
        .unwrap()
        .insert("event_log".into(), serde_json::Value::Array(vec![]));
    value
}

/// Applies `edit` to a clone of `pre`, then waits one action.
fn wait_twin(
    pre: &SimulationWorld,
    edit: impl FnOnce(&mut SimulationWorld),
) -> (SimulationWorld, Vec<GameEvent>) {
    let mut twin = pre.clone();
    edit(&mut twin);
    let events = twin.step_player_action(ActionAst::Wait);
    (twin, events)
}

fn assert_twin(
    world: &SimulationWorld,
    events: &[GameEvent],
    prefix: &[GameEvent],
    twin: &(SimulationWorld, Vec<GameEvent>),
) {
    assert_eq!(events, [prefix, twin.1.as_slice()].concat().as_slice());
    assert_eq!(world.rng, twin.0.rng);
    assert_eq!(state(world), state(&twin.0));
}

fn no_beam_or_dust(events: &[GameEvent]) {
    assert!(!events.iter().any(|e| matches!(
        e,
        GameEvent::BeamPropagated { .. } | GameEvent::AttackLanded { .. }
    )));
    assert!(!events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("dust")
    )));
}

fn f01_case(roll: u32) {
    let mut w = world();
    let pid = w.player_id;
    let id = wand(&mut w, Buc::Cursed, 2, 1);
    let tier = pin_tier(&mut w);
    // Extra movement: one action's time is spent without a turn tick, so the
    // seam HP is observed exactly (no natural regeneration).
    w.scheduler.hero_energy = 24;
    // [100, 6, 6, 6, 2]: gate 0, faces 1+2+6 = 9, exercise roll `roll`.
    let from = [FACES_1_2_6_ROLL0, FACES_1_2_6_ROLL1][roll as usize];
    w.rng = seeded_from(from, 3, |gate, faces, r| {
        gate == 0 && faces == [1, 2, 6] && r == roll
    });
    assert_eq!(w.rng, ChaCha8Rng::seed_from_u64(from), "recorded literal");
    let pre = w.clone();

    let events = w.step_player_action(zap());

    // No beam, dust, exercise or encumbrance line (and no turn tick).
    assert_eq!(events, vec![explosion(1)]);
    no_beam_or_dust(&events);
    assert_eq!(w.arena.actors[pid].hp, 41);
    assert_eq!(w.hero.base_hp, 41);
    assert!(!w.arena.actors[pid].is_dead);
    assert!(w.arena.items.get(id).is_none());
    assert_eq!(w.progress.attr_exercise[A_STR], -(roll as i8));
    assert_eq!(w.hero_encumbrance(), tier);
    assert_eq!(w.progress.last_reported_encumbrance, tier);
    assert_eq!(w.scheduler.hero_energy, 12, "one NORMAL_SPEED action");
    let twin = wait_twin(&pre, |t| {
        t.arena.items.remove(id);
        set_hp(t, 41, 50);
        t.progress.attr_exercise[A_STR] = -(roll as i8);
        t.rng = advanced(&pre.rng, 3, true);
    });
    assert_twin(&w, &events, &[explosion(1)], &twin);

    // Save/load round trip and the next RNG bytes.
    let json = w.to_save_json().unwrap();
    let loaded = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert_eq!(loaded.to_save_json().unwrap(), json);
    assert_eq!(loaded.rng.clone().next_u64(), w.rng.clone().next_u64());
}

/// C really_done (end.c): a death on the first move (moves <= 1).
const GO: &str = "Do not pass Go.  Do not collect 200 zorkmids.";

#[test]
fn f_b1_pre_01_positive2_backfire_roll0() {
    f01_case(0);
}

#[test]
fn f_b1_pre_01_positive2_backfire_roll1() {
    f01_case(1);
}

#[test]
fn f_b1_pre_02_positive1_rolls_two_dice() {
    let mut w = world();
    let pid = w.player_id;
    let id = wand(&mut w, Buc::Cursed, 1, 1);
    pin_tier(&mut w);
    // [100, 6, 6, 2]; a full turn tick follows the action.
    w.rng = seeded(2, |gate, _, _| gate == 0);
    let (_, _, roll) = script(&w.rng, 2);
    let hp = 50 - raw(&w.rng, 2);
    let pre = w.clone();

    let events = w.step_player_action(zap());

    assert_eq!(events[0], explosion(1));
    no_beam_or_dust(&events);
    assert!(w.arena.items.get(id).is_none());
    assert_eq!(w.hero.base_hp, hp);
    assert!(!w.arena.actors[pid].is_dead);
    let twin = wait_twin(&pre, |t| {
        t.arena.items.remove(id);
        set_hp(t, hp, 50);
        t.progress.attr_exercise[A_STR] = -(roll as i8);
        // post_spe + 2 = 2 dice.
        t.rng = advanced(&pre.rng, 2, true);
    });
    assert_twin(&w, &events, &[explosion(1)], &twin);
}

#[test]
fn f_b1_pre_03_half_physical_survives_where_control_dies() {
    // [100, 6, 6, 6, 2] with faces 1, 2, 6: raw 9.
    let rng = seeded_from(FACES_1_2_6_ROLL0, 3, |gate, faces, _| {
        gate == 0 && faces == [1, 2, 6]
    });
    assert_eq!(rng, ChaCha8Rng::seed_from_u64(FACES_1_2_6_ROLL0));
    let (_, _, roll) = script(&rng, 3);

    // Orb of Fate carried, HP 6/50: n = (9 + 1) / 2 = 5 -> HP 1, Survived.
    let mut w = world();
    let pid = w.player_id;
    let orb = carry(&mut w, I::ART_ORB_OF_FATE, Buc::Uncursed);
    let id = wand(&mut w, Buc::Cursed, 2, 1);
    set_hp(&mut w, 6, 50);
    pin_tier(&mut w);
    w.scheduler.hero_energy = 24;
    w.rng = rng.clone();
    let pre = w.clone();
    let events = w.step_player_action(zap());
    assert_eq!(w.arena.actors[pid].hp, 1);
    assert_eq!(w.hero.base_hp, 1);
    assert!(!w.arena.actors[pid].is_dead);
    assert!(w.arena.items.get(id).is_none());
    assert!(w.arena.items.get(orb).is_some());
    assert!(w.scheduler.turn <= 50);
    let twin = wait_twin(&pre, |t| {
        t.arena.items.remove(id);
        set_hp(t, 1, 50);
        t.progress.attr_exercise[A_STR] = -(roll as i8);
        t.rng = advanced(&rng, 3, true);
    });
    assert_twin(&w, &events, &[explosion(1)], &twin);

    // Control without the Orb: the full 9 kills.
    let mut w = world();
    let pid = w.player_id;
    let id = wand(&mut w, Buc::Cursed, 2, 1);
    set_hp(&mut w, 6, 50);
    pin_tier(&mut w);
    w.rng = rng.clone();
    let events = w.step_player_action(zap());
    assert_eq!(events, vec![explosion(1), log("You die..."), log(GO)]);
    assert_eq!(w.arena.actors[pid].hp, 0);
    assert!(w.arena.actors[pid].is_dead);
    assert!(w.arena.items.get(id).is_some());
    assert_eq!(w.rng, advanced(&rng, 3, false));
}

#[test]
fn f_b1_pre_04_fatal_backfire_stops_before_retirement_exercise_and_time() {
    let mut w = world();
    let pid = w.player_id;
    let id = wand(&mut w, Buc::Cursed, 1, 1);
    set_hp(&mut w, 2, 50);
    pin_tier(&mut w);
    // [100, 6, 6]: d(2, 6) >= 2 always kills at HP 2.
    w.rng = seeded(2, |gate, _, _| gate == 0);
    let pre = w.clone();

    let events = w.step_player_action(zap());

    assert_eq!(events, vec![explosion(1), log("You die..."), log(GO)]);
    assert_eq!(w.arena.actors[pid].hp, 0);
    assert!(w.arena.actors[pid].is_dead);
    // B1's retirement did not run: the charged record is still carried
    // (Rust state before any death processing; C end.c:1157 is held H8).
    let mut charged = pre.arena.items[id].clone();
    charged.enchantment = 0;
    assert_eq!(w.arena.items.get(id), Some(&charged));
    assert_eq!(w.billing, pre.billing);
    assert_eq!(w.worn(), pre.worn());
    assert_eq!(w.object_timers, pre.object_timers);
    // No rn2(2), no AEXE change, no time.
    assert_eq!(w.progress, pre.progress);
    assert_eq!(
        serde_json::to_value(w.scheduler).unwrap(),
        serde_json::to_value(pre.scheduler).unwrap()
    );
    assert_eq!(w.rng, advanced(&pre.rng, 2, false));
}

#[test]
fn f_b1_pre_05_polymorphed_absorbs_and_skips_exercise() {
    let mut w = world();
    let id = wand(&mut w, Buc::Cursed, 1, 1);
    set_polymorphed(&mut w, (30, 30), (20, 20));
    let tier = pin_tier(&mut w);
    // [100, 6, 6]; same tier with and without the wand.
    w.rng = seeded(2, |gate, _, _| gate == 0);
    let form_hp = 30 - raw(&w.rng, 2);
    let pre = w.clone();

    let events = w.step_player_action(zap());

    assert_eq!(events[0], explosion(1));
    assert!(w.arena.items.get(id).is_none());
    assert_eq!(w.progress.attr_exercise, pre.progress.attr_exercise);
    assert_eq!(w.progress.last_reported_encumbrance, tier);
    let twin = wait_twin(&pre, |t| {
        t.arena.items.remove(id);
        assert_eq!(t.hero_encumbrance(), tier, "same tier without the wand");
        set_polymorphed(t, (form_hp, 30), (20, 20));
        t.rng = advanced(&pre.rng, 2, false);
    });
    assert_twin(&w, &events, &[explosion(1)], &twin);
}

#[test]
fn f_b1_pre_06_rehumanize_under_s5_guard_rereads_live_form() {
    let mut w = world();
    let pid = w.player_id;
    // Full EQ03 S5 guard (F-EQ03-09): only the wand carried (no artifact,
    // amulet, silver or corpse), nothing worn or wielded, not riding, eyed
    // form, not blind, no pit/pool/moat/lava or trap, no genocide.
    let id = wand(&mut w, Buc::Cursed, 1, 1);
    w.hero.afflictions.transient.blinded = 0;
    assert!(!w.blind());
    set_polymorphed(&mut w, (1, 10), (20, 20));
    assert_eq!(w.arena.items_carried_by(pid), vec![id]);
    assert!(w.worn().armor().next().is_none() && w.uwep().is_none());
    assert!(w.hero.mount.is_none());
    assert!(!matches!(
        w.level.get_tile(HERO),
        Tile::Pit { .. } | Tile::Pool { .. } | Tile::Moat | Tile::Lava
    ));
    assert!(!w.level.traps.contains_key(&HERO));
    assert!(w.genocide_registry.genocided_species.is_empty());
    assert!(w.genocide_registry.genocided_classes.is_empty());
    let tier = pin_tier(&mut w);
    // [100, 6, 6, 2]: the revert re-reads the live form, so exercise draws.
    w.rng = seeded(2, |gate, _, _| gate == 0);
    let (_, _, roll) = script(&w.rng, 2);
    let pre = w.clone();

    let events = w.step_player_action(zap());

    // HE07-owned known mismatch vs C polyman("You return to %s form!").
    let revert = log(nethacked_i18n::Messages::revert_form(Locale::En));
    assert_eq!(events[..2], [explosion(1), revert.clone()]);
    assert!(w.hero.polymorph.is_none());
    assert_eq!(w.hero.base_hp, 20);
    assert!(w.arena.items.get(id).is_none());
    assert_eq!(w.progress.attr_exercise[A_STR], -(roll as i8));
    assert_eq!(w.progress.last_reported_encumbrance, tier);
    let twin = wait_twin(&pre, |t| {
        t.arena.items.remove(id);
        set_hp(t, 20, 20);
        t.progress.attr_exercise[A_STR] = -(roll as i8);
        t.rng = advanced(&pre.rng, 2, true);
    });
    assert_twin(&w, &events, &[explosion(1), revert], &twin);
}

#[test]
fn f_b1_pre_07_saturated_exercise_skips_draw_but_reaches_callback() {
    // (AEXE, roll): +-50 saturated (no rn2(2)); -49 draws (-50 or -49).
    for (aexe, roll) in [(-50i8, None), (50, None), (-49, Some(0u32)), (-49, Some(1))] {
        let mut w = world();
        let id = wand(&mut w, Buc::Cursed, 1, 1);
        w.progress.attr_exercise[A_STR] = aexe;
        let tier = pin_tier(&mut w);
        w.rng = seeded(2, |gate, _, r| {
            gate == 0 && roll.is_none_or(|roll| r == roll)
        });
        let hp = 50 - raw(&w.rng, 2);
        let after = aexe - i8::from(roll == Some(1));
        let pre = w.clone();

        let events = w.step_player_action(zap());

        assert_eq!(w.progress.attr_exercise[A_STR], after, "AEXE {aexe}");
        assert_eq!(w.progress.last_reported_encumbrance, tier);
        let twin = wait_twin(&pre, |t| {
            t.arena.items.remove(id);
            set_hp(t, hp, 50);
            t.progress.attr_exercise[A_STR] = after;
            t.rng = advanced(&pre.rng, 2, roll.is_some());
        });
        // No exercise or encumbrance line: the tier is unchanged.
        assert_twin(&w, &events, &[explosion(1)], &twin);
    }

    // Saturated with a tier change caused by the retirement: still no draw,
    // and the encumbrance callback is observably reached.
    for aexe in [-50i8, 50] {
        let mut w = world();
        let load = carry(&mut w, I::DAGGER, Buc::Uncursed);
        w.arena.items[load].weight = w.hero_weight_capacity();
        let id = wand(&mut w, Buc::Cursed, 1, 1);
        w.progress.attr_exercise[A_STR] = aexe;
        assert_eq!(pin_tier(&mut w), EncumbranceTier::Burdened);
        w.rng = seeded(2, |gate, _, _| gate == 0);
        let hp = 50 - raw(&w.rng, 2);
        let pre = w.clone();

        let events = w.step_player_action(zap());

        let unencumbered = log("Your movements are now unencumbered.");
        assert_eq!(w.progress.attr_exercise[A_STR], aexe);
        let twin = wait_twin(&pre, |t| {
            t.arena.items.remove(id);
            set_hp(t, hp, 50);
            t.progress.last_reported_encumbrance = EncumbranceTier::Unencumbered;
            t.rng = advanced(&pre.rng, 2, false);
        });
        assert_twin(&w, &events, &[explosion(1), unencumbered], &twin);
    }
}

#[test]
fn f_b1_pre_08_retirement_precedes_the_encumbrance_report() {
    let mut w = world();
    let cap = w.hero_weight_capacity();
    assert_eq!(cap, 850);
    // set_load-style weights: Burdened with the wand, Unencumbered without.
    let load = carry(&mut w, I::DAGGER, Buc::Uncursed);
    w.arena.items[load].weight = cap;
    let id = wand(&mut w, Buc::Cursed, 1, 1);
    assert_eq!(pin_tier(&mut w), EncumbranceTier::Burdened);
    // [100, 6, 6, 2].
    w.rng = seeded(2, |gate, _, _| gate == 0);
    let (_, _, roll) = script(&w.rng, 2);
    let hp = 50 - raw(&w.rng, 2);
    let pre = w.clone();

    let events = w.step_player_action(zap());

    let unencumbered = log("Your movements are now unencumbered.");
    assert_eq!(events[..2], [explosion(1), unencumbered.clone()]);
    assert_eq!(
        w.progress.last_reported_encumbrance,
        EncumbranceTier::Unencumbered
    );
    let twin = wait_twin(&pre, |t| {
        t.arena.items.remove(id);
        set_hp(t, hp, 50);
        t.progress.attr_exercise[A_STR] = -(roll as i8);
        t.progress.last_reported_encumbrance = EncumbranceTier::Unencumbered;
        t.rng = advanced(&pre.rng, 2, true);
    });
    assert_twin(&w, &events, &[explosion(1), unencumbered], &twin);
}

/// Receipt precedent: tests/wand_lifetime_tests.rs:50-61.
fn terms(w: &SimulationWorld, q: u32) -> BillTerms {
    BillTerms {
        billed_quantity: Some(q),
        unit_price: Some(40),
        legacy_base_cost: 30,
        creditor: Some(BillCreditor {
            branch: w.current_branch,
            depth: w.depth,
            shopkeeper: w.player_id,
        }),
    }
}

#[test]
fn f_b1_pre_09_whole_retirement_without_dust() {
    // Labels: billed rows are Rust lifecycle-law evidence only (outside any
    // shop; the in-shop check_unpaid prefix is held H9); q3 rows and their
    // plural are Rust-only (no C oracle).
    for q in [1u32, 3] {
        for billed in [false, true] {
            let mut w = world();
            let id = wand(&mut w, Buc::Cursed, 2, q);
            let receipt = terms(&w, q);
            if billed {
                w.unpaid_items.push((id, 30));
                w.record_bill_terms(id, receipt.clone()).unwrap();
            }
            w.set_uwep(Some(id));
            w.set_uquiver(Some(id));
            w.start_object_timer(ObjectTimerTarget::Active(id), ObjectTimerKind::RotCorpse, 9)
                .unwrap();
            pin_tier(&mut w);
            w.rng = seeded(3, |gate, _, _| gate == 0);
            let mut snapshot = w.arena.items[id].clone();
            snapshot.enchantment = 1;
            snapshot.location = ItemLocation::Limbo;
            let before = w.outstanding_bills();

            let events = w.step_player_action(zap());

            let case = format!("q{q} billed {billed}");
            assert_eq!(events[0], explosion(q), "{case}");
            no_beam_or_dust(&events);
            // The whole generation is gone, never q3 -> q2.
            assert!(w.arena.items.get(id).is_none(), "{case}");
            assert_eq!(w.uwep(), None, "{case}");
            assert_eq!(w.uquiver(), None, "{case}");
            assert!(
                w.object_timers
                    .entries()
                    .iter()
                    .all(|timer| timer.target != ObjectTimerTarget::Active(id)),
                "{case}"
            );
            assert!(!w.is_unpaid(id), "{case}");
            assert!(w.billing.live_terms.is_empty(), "{case}");
            if billed {
                assert_eq!(w.billing.consumed.len(), 1, "{case}");
                let record = &w.billing.consumed[0];
                assert_eq!(record.origin, id);
                assert_eq!(record.object, snapshot);
                assert_eq!(record.object.quantity, q);
                assert_eq!(record.terms, receipt);
                // Liability unchanged: same valuation, now a used-up bill.
                let after = w.outstanding_bills();
                assert_eq!((before.len(), after.len()), (1, 1));
                assert!(!before[0].useup && after[0].useup && after[0].outstanding);
                assert_eq!(after[0].valuation, before[0].valuation);
                assert_eq!(
                    after[0].valuation,
                    BillValuation::Known {
                        total: 40 * u64::from(q)
                    }
                );
            } else {
                assert!(w.billing.consumed.is_empty(), "{case}");
                assert!(w.outstanding_bills().is_empty(), "{case}");
            }
        }
    }
}

#[test]
fn f_b1_pre_10_cursed_non_backfire_equals_uncursed_after_one_gate_draw() {
    let mut cursed = world();
    let id = wand(&mut cursed, Buc::Cursed, 2, 1);
    pin_tier(&mut cursed);
    // [100]: gate roll != 0.
    cursed.rng = seeded(0, |gate, _, _| gate != 0);
    let mut uncursed = cursed.clone();
    uncursed.arena.items[id].buc = Buc::Uncursed;
    WandDraw::Below(100).sample(&mut uncursed.rng);

    let events = cursed.step_player_action(zap());
    assert_eq!(events, uncursed.step_player_action(zap()));
    assert!(matches!(events[0], GameEvent::BeamPropagated { .. }));
    assert_eq!(cursed.arena.items[id].enchantment, 1);
    uncursed.arena.items[id].buc = Buc::Cursed;
    assert_eq!(cursed.rng, uncursed.rng);
    assert_eq!(state(&cursed), state(&uncursed));
}

#[test]
fn f_b1_pre_11_uncursed_and_blessed_are_unchanged() {
    let mut runs = Vec::new();
    for buc in [Buc::Uncursed, Buc::Blessed] {
        let mut w = world();
        let id = wand(&mut w, buc, 2, 1);
        pin_tier(&mut w);
        w.rng = seeded(0, |gate, _, _| gate == 0);
        let pre = w.clone();
        let events = w.step_player_action(zap());
        // No action-owned draw: the beam, then exactly a Wait's continuation.
        let twin = wait_twin(&pre, |t| t.arena.items[id].enchantment = 1);
        assert_twin(&w, &events, &events[..1], &twin);
        assert!(matches!(events[0], GameEvent::BeamPropagated { .. }));
        w.arena.items[id].buc = Buc::Uncursed;
        runs.push((events, state(&w), w.rng.clone()));
    }
    assert_eq!(runs[0], runs[1]);
}

/// A cursed wand at `spe` whose accounting fails: an unknown-name
/// definition-less wand (InvalidDefinition) or a duplicate unpaid tuple
/// (DuplicateLedger).
fn inconsistent(buc: Buc, spe: i8, duplicate: bool) -> (SimulationWorld, ItemId) {
    let mut w = world();
    let id = wand(&mut w, buc, spe, 1);
    if duplicate {
        w.unpaid_items.push((id, 30));
        w.unpaid_items.push((id, 30));
    } else {
        w.arena.items[id].definition = None;
        w.arena.items[id].name = "wand of unknown provenance".into();
        assert!(w.ruleset.item("wand of unknown provenance").is_none());
    }
    pin_tier(&mut w);
    // A seed that would backfire if the gate were reached.
    w.rng = seeded(0, |gate, _, _| gate == 0);
    (w, id)
}

#[test]
fn f_b1_pre_15_inconsistent_accounting_refuses_before_the_charge() {
    // P11a-C1-IN1 widened S0: a cursed zero-charge wand can backfire after a
    // wrest, so it is preflighted too (before the Below(121) draw).
    for spe in [2, 0] {
        for duplicate in [false, true] {
            let (mut w, id) = inconsistent(Buc::Cursed, spe, duplicate);
            let pre = w.clone();
            let events = w.step_player_action(zap());
            assert_eq!(
                events,
                vec![log(REFUSAL)],
                "spe {spe} duplicate {duplicate}"
            );
            assert_eq!(w.arena.items[id].enchantment, spe);
            assert_eq!(w.rng, pre.rng);
            // Scheduler, items, billing, HP and everything else unchanged.
            assert_eq!(state(&w), state(&pre));
        }
    }
}

#[test]
fn f_b1_pre_15_controls_zap_as_today() {
    for duplicate in [false, true] {
        // Uncursed with the same record: no preflight; the charge is spent.
        let (mut w, id) = inconsistent(Buc::Uncursed, 2, duplicate);
        let pre = w.clone();
        let events = w.step_player_action(zap());
        assert!(matches!(events[0], GameEvent::BeamPropagated { .. }));
        let twin = wait_twin(&pre, |t| t.arena.items[id].enchantment = 1);
        assert_twin(&w, &events, &events[..1], &twin);

        // Cursed spe -1: not tested by S0 (no backfire after a failed
        // charge); "Nothing happens." + TIME, then the dust finalizer refuses
        // the inconsistent wand, which stays. Cursed spe 0 is refused by the
        // widened S0 (f_b1_pre_15_inconsistent_accounting_refuses_before_the_charge).
        let (mut w, id) = inconsistent(Buc::Cursed, -1, duplicate);
        let pre = w.clone();
        let events = w.step_player_action(zap());
        let prefix = [
            log("Nothing happens."),
            log("The wand cannot be retired: its accounting is inconsistent."),
        ];
        assert_eq!(events[..2], prefix, "duplicate {duplicate}");
        assert_eq!(w.arena.items[id].enchantment, -1);
        let twin = wait_twin(&pre, |_| {});
        assert_twin(&w, &events, &prefix, &twin);
    }
}

// ---------------------------------------------------------------------------
// P11a-C1-IN1 F09 (H1) / F10-zero: a cursed zero-charge wand on the legacy
// route wrests (zap.c:2516-2520), then reaches the backfire roll (zap.c:2647)
// because the widened S0 preflighted it. The wrest, gate and die draws come
// from an independent `random_range` oracle, never the production sampler.
// ---------------------------------------------------------------------------

const WREST: &str = "You wrest one last charge from the worn-out wand.";

/// Action-owned draws for a zero-charge cursed wand: the wrest `rn2(121)`,
/// the gate `rn2(100)`, `dice` faces `d(n, 6)` and the exercise `rn2(2)`.
fn zero_script(rng: &ChaCha8Rng, dice: usize) -> (u32, u32, Vec<i32>, u32) {
    let mut rng = rng.clone();
    let wrest = rng.random_range(0..121u32);
    let gate = rng.random_range(0..100u32);
    let faces = (0..dice).map(|_| rng.random_range(1..=6i32)).collect();
    let roll = rng.random_range(0..2u32);
    (wrest, gate, faces, roll)
}

/// First seed from `from` whose zero-charge draws satisfy `accept`.
fn zero_seed(from: u64, dice: usize, accept: impl Fn(u32, u32, &[i32], u32) -> bool) -> u64 {
    (from..from + 5_000_000)
        .find(|&seed| {
            let (wrest, gate, faces, roll) = zero_script(&ChaCha8Rng::seed_from_u64(seed), dice);
            accept(wrest, gate, &faces, roll)
        })
        .expect("bounded seed search")
}

fn zero_seeded(
    from: u64,
    dice: usize,
    accept: impl Fn(u32, u32, &[i32], u32) -> bool,
) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(zero_seed(from, dice, accept))
}

/// `rng` advanced by the wrest, then (optionally) the gate, `dice` faces and
/// the exercise roll.
fn zero_advanced(rng: &ChaCha8Rng, gate: bool, dice: usize, exercise: bool) -> ChaCha8Rng {
    let mut rng = rng.clone();
    let _ = rng.random_range(0..121u32);
    if gate {
        let _ = rng.random_range(0..100u32);
    }
    for _ in 0..dice {
        let _ = rng.random_range(1..=6i32);
    }
    if exercise {
        let _ = rng.random_range(0..2u32);
    }
    rng
}

/// Recorded literals: the first matches of the bounded search from seed 0
/// for wrest 0, gate 0 and face 6, with exercise roll 0 / 1.
const WREST_GATE_FACE6: [u64; 2] = [98_634, 171_618];

#[test]
fn f09_zero_cursed_wrest_then_backfire_rolls_one_die_on_the_post_wrest_charge() {
    for roll in [0u32, 1] {
        let mut w = world();
        let pid = w.player_id;
        let id = wand(&mut w, Buc::Cursed, 0, 1);
        let tier = pin_tier(&mut w);
        // [121, 100, 6, 2]: wrest 0, gate 0, d(-1 + 2, 6) face 6, exercise.
        let from = WREST_GATE_FACE6[roll as usize];
        let seed = zero_seed(from, 1, |wrest, gate, faces, r| {
            wrest == 0 && gate == 0 && faces == [6] && r == roll
        });
        assert_eq!(seed, from, "recorded literal for exercise roll {roll}");
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let pre = w.clone();

        let events = w.step_player_action(zap());

        let prefix = [log(WREST), explosion(1)];
        assert_eq!(events[..2], prefix);
        // No direction, effect or dust; the whole item is retired once.
        no_beam_or_dust(&events);
        assert!(w.arena.items.get(id).is_none());
        // Raw 6 (no half physical damage): 50 -> 44.
        assert_eq!(w.hero.base_hp, 44);
        assert_eq!(w.arena.actors[pid].hp, 44);
        assert!(!w.arena.actors[pid].is_dead);
        assert_eq!(w.progress.attr_exercise[A_STR], -(roll as i8));
        assert_eq!(w.progress.last_reported_encumbrance, tier);
        let twin = wait_twin(&pre, |t| {
            t.arena.items.remove(id);
            set_hp(t, 44, 50);
            t.progress.attr_exercise[A_STR] = -(roll as i8);
            t.rng = zero_advanced(&pre.rng, true, 1, true);
        });
        assert_twin(&w, &events, &prefix, &twin);
    }
}

#[test]
fn f09_zero_cursed_fatal_backfire_stops_before_retirement_exercise_and_time() {
    let mut w = world();
    let pid = w.player_id;
    let id = wand(&mut w, Buc::Cursed, 0, 1);
    set_hp(&mut w, 6, 50);
    pin_tier(&mut w);
    w.rng = zero_seeded(WREST_GATE_FACE6[0], 1, |wrest, gate, faces, _| {
        wrest == 0 && gate == 0 && faces == [6]
    });
    let pre = w.clone();

    let events = w.step_player_action(zap());

    assert_eq!(
        events,
        vec![log(WREST), explosion(1), log("You die..."), log(GO)]
    );
    assert!(w.arena.actors[pid].is_dead);
    // The wrested (-1) record is still carried: no retirement or dust.
    let mut wrested = pre.arena.items[id].clone();
    wrested.enchantment = -1;
    assert_eq!(w.arena.items.get(id), Some(&wrested));
    assert_eq!(w.billing, pre.billing);
    assert_eq!(w.progress, pre.progress);
    assert_eq!(
        serde_json::to_value(w.scheduler).unwrap(),
        serde_json::to_value(pre.scheduler).unwrap()
    );
    assert_eq!(w.rng, zero_advanced(&pre.rng, true, 1, false));
}

#[test]
fn f10_zero_cursed_wrest_without_backfire_beams_then_turns_to_dust_once() {
    let mut w = world();
    let id = wand(&mut w, Buc::Cursed, 0, 1);
    pin_tier(&mut w);
    // [121, 100]: wrest 0, gate != 0; the beam is separately owned.
    w.rng = zero_seeded(0, 0, |wrest, gate, _, _| wrest == 0 && gate != 0);
    let pre = w.clone();

    let events = w.step_player_action(zap());

    assert_eq!(events[0], log(WREST));
    assert!(matches!(events[1], GameEvent::BeamPropagated { .. }));
    assert_eq!(events[2], log("The wand of fire turns to dust."));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("dust")))
            .count(),
        1
    );
    assert!(w.arena.items.get(id).is_none());
    let twin = wait_twin(&pre, |t| {
        t.arena.items.remove(id);
        t.rng = zero_advanced(&pre.rng, true, 0, false);
    });
    assert_twin(&w, &events, &events[..3], &twin);
}
