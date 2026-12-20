//! HE02-zap-exercise: C `exercise(A_STR, FALSE)` (attrib.c:486-517) with its
//! `encumber_msg()` callback (pickup.c:1978-2019) for the wand-backfire call
//! site (zap.c:2649). Fixtures F-HE02-01..07, 09, 10; F-HE02-08 (post-backfire
//! ordering) is held to the B1 stage. The Famine half of F-HE02-10 (C
//! `mhitm_ad_famn`'s `exercise(A_CON, FALSE)`) lives in-crate in
//! `k1_closeout_tests.rs` (`hero_ad_effect` is crate-private).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::inventory::EncumbranceTier::{self, *};
use nethacked_data::{ItemKindId, MonsterSpeciesId};
use nethacked_sim::progress::{A_CON, A_DEX, A_STR, A_WIS};
use nethacked_sim::world::StrExerciseOutcome;
use nethacked_sim::{Buc, GameEvent, SimulationWorld};
use nethacked_types::{Locale, PolymorphForm};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// Capacity with Str 16 / Con 16: `25 * (16 + 16) + 50` (hack.c weight_cap).
const CAP: u32 = 850;

/// Unpolymorphed hero under `Locale::En` carrying exactly one item of weight
/// 0, so the tier starts (and was last reported) unencumbered.
fn world() -> (SimulationWorld, ItemId) {
    let mut world = one_hero::new(2649);
    world.locale = Locale::En;
    world.hero.polymorph = None;
    world.arena.items.clear();
    world.setworn(None, nethacked_sim::ALL_WORN);
    world.set_dressing(None);
    world.recompute_hero_ac();
    world.set_uwep(None);
    world.progress.attr_base[A_STR] = 16;
    world.progress.attr_base[A_CON] = 16;
    assert_eq!(world.hero_weight_capacity(), CAP);
    let item = world
        .ruleset
        .create_item_record_by_id(
            ItemKindId::DAGGER,
            ItemLocation::CarriedBy(world.player_id),
            Buc::Uncursed,
        )
        .unwrap();
    let load = world.arena.spawn_item(item);
    set_load(&mut world, load, Unencumbered);
    assert_eq!(world.progress.attr_exercise, [0; 6]);
    assert_eq!(world.progress.last_reported_encumbrance, Unencumbered);
    (world, load)
}

/// Sets the single carried item's weight so `hero_encumbrance()` is `tier`
/// (hack.c calc_capacity: `(wt - cap) * 2 / cap + 1`, capped at 5).
fn set_load(world: &mut SimulationWorld, load: ItemId, tier: EncumbranceTier) {
    let weight = match tier {
        Unencumbered => 0,
        Burdened => CAP + 1,
        Stressed => CAP + CAP / 2 + 1,
        Strained => CAP + CAP + 1,
        Overtaxed => CAP + 3 * CAP / 2 + 1,
        Overloaded => CAP + 2 * CAP + 1,
    };
    world.arena.items[load].weight = weight;
    assert_eq!(world.hero_encumbrance(), tier);
}

/// An RNG whose first `rn2(2)` (`random_range(0..2u32)`) yields `roll`.
fn rng_with_first_rn2(roll: u32) -> ChaCha8Rng {
    (0u64..)
        .map(ChaCha8Rng::seed_from_u64)
        .find(|rng| rng.clone().random_range(0..2u32) == roll)
        .unwrap()
}

/// The world's RNG advanced by exactly one `rn2(2)`.
fn after_one_rn2(world: &SimulationWorld) -> ChaCha8Rng {
    let mut rng = world.rng.clone();
    let _ = rng.random_range(0..2u32);
    rng
}

fn exercise(world: &mut SimulationWorld) -> (StrExerciseOutcome, Vec<GameEvent>) {
    let mut events = Vec::new();
    let outcome = world.exercise_str_abuse(&mut events);
    (outcome, events)
}

fn log(text: &str) -> GameEvent {
    GameEvent::LogMessage { text: text.into() }
}

fn polymorph(world: &mut SimulationWorld) {
    world.hero.polymorph = Some(PolymorphForm {
        monster_id: usize::from(MonsterSpeciesId::GOBLIN.0),
        hp: 10,
        max_hp: 10,
        duration: 100,
    });
}

/// One draw path: `AEXE(STR)` from `before` with a forced `roll`, unchanged
/// tier. Asserts one draw, the AEXE result, untouched Str and no message.
fn drawn_case(before: i8, roll: u32, after: i8) {
    let (mut world, _) = world();
    world.progress.attr_exercise[A_STR] = before;
    world.rng = rng_with_first_rn2(roll);
    let expected_rng = after_one_rn2(&world);
    let attrs = (world.progress.attr_base, world.progress.attr_max);
    let (outcome, events) = exercise(&mut world);
    assert_eq!(outcome, StrExerciseOutcome::Drawn { roll });
    assert_eq!(world.hero_exercise_counter(A_STR), after);
    assert_eq!(world.rng, expected_rng, "exactly one rn2(2)");
    assert_eq!(
        (world.progress.attr_base, world.progress.attr_max),
        attrs,
        "FALSE arm never changes Str"
    );
    assert_eq!(events, vec![], "no exercise message");
    let mut others = world.progress.attr_exercise;
    others[A_STR] = 0;
    assert_eq!(others, [0; 6], "STR-only");
}

/// Saturated path: no draw, no AEXE change.
fn saturated_case(aexe: i8) -> (SimulationWorld, Vec<GameEvent>) {
    let (mut world, load) = world();
    world.progress.attr_exercise[A_STR] = aexe;
    set_load(&mut world, load, Burdened);
    let rng = world.rng.clone();
    let (outcome, events) = exercise(&mut world);
    assert_eq!(outcome, StrExerciseOutcome::Saturated);
    assert_eq!(world.hero_exercise_counter(A_STR), aexe);
    assert_eq!(world.rng, rng, "no draw when saturated");
    (world, events)
}

#[test]
fn f_he02_01_roll_zero_keeps_aexe() {
    drawn_case(0, 0, 0);
}

#[test]
fn f_he02_02_roll_one_decrements_aexe() {
    drawn_case(0, 1, -1);
}

#[test]
fn f_he02_03_polymorphed_no_draw_no_state_no_callback() {
    let (mut world, load) = world();
    polymorph(&mut world);
    world.progress.attr_exercise[A_STR] = -3;
    // The tier changed since the last report: an unpolymorphed call would
    // report it; the polymorphed return precedes the callback.
    set_load(&mut world, load, Stressed);
    let rng = world.rng.clone();
    let progress = world.progress.clone();
    let (outcome, events) = exercise(&mut world);
    assert_eq!(outcome, StrExerciseOutcome::Polymorphed);
    assert_eq!(world.rng, rng, "no draw");
    assert_eq!(world.progress, progress, "no AEXE or last-reported change");
    assert_eq!(world.progress.last_reported_encumbrance, Unencumbered);
    assert_eq!(events, vec![], "no encumbrance callback");
}

#[test]
fn f_he02_04_positive_boundary_49_draws() {
    drawn_case(49, 1, 48);
    drawn_case(49, 0, 49);
}

#[test]
fn f_he02_05_saturation_50_skips_draw_but_reaches_callback() {
    let (world, events) = saturated_case(50);
    assert_eq!(
        events,
        vec![log(
            "Your movements are slowed slightly because of your load."
        )]
    );
    assert_eq!(world.progress.last_reported_encumbrance, Burdened);
}

#[test]
fn f_he02_06_negative_boundary() {
    drawn_case(-49, 1, -50);
    drawn_case(-49, 0, -49);
    let (mut sat, events) = saturated_case(-50);
    assert_eq!(sat.progress.last_reported_encumbrance, Burdened);
    assert_eq!(events.len(), 1);
    // Saturation holds on repeated calls from -50.
    let rng = sat.rng.clone();
    let (outcome, events) = exercise(&mut sat);
    assert_eq!(outcome, StrExerciseOutcome::Saturated);
    assert_eq!(sat.hero_exercise_counter(A_STR), -50);
    assert_eq!(sat.rng, rng);
    assert_eq!(events, vec![], "tier unchanged since the last report");
}

#[test]
fn f_he02_07_message_iff_tier_changed_both_directions() {
    let (mut world, load) = world();
    let steps: [(EncumbranceTier, Option<&str>); 16] = [
        (Unencumbered, None),
        (
            Burdened,
            Some("Your movements are slowed slightly because of your load."),
        ),
        (Burdened, None),
        (
            Stressed,
            Some("You rebalance your load.  Movement is difficult."),
        ),
        (
            Strained,
            Some("You stagger under your heavy load.  Movement is very hard."),
        ),
        (
            Overtaxed,
            Some("You can barely move a handspan with this load!"),
        ),
        (
            Overloaded,
            Some("You can't even move a handspan with this load!"),
        ),
        (Overloaded, None),
        // C has no decreasing-switch case for 4: tier updates silently.
        (Overtaxed, None),
        (
            Strained,
            Some("You stagger under your load.  Movement is still very hard."),
        ),
        (
            Stressed,
            Some("You rebalance your load.  Movement is still difficult."),
        ),
        (
            Burdened,
            Some("Your movements are only slowed slightly by your load."),
        ),
        (Unencumbered, Some("Your movements are now unencumbered.")),
        // Jumps report the new tier's text.
        (
            Strained,
            Some("You stagger under your heavy load.  Movement is very hard."),
        ),
        (Unencumbered, Some("Your movements are now unencumbered.")),
        (
            Overloaded,
            Some("You can't even move a handspan with this load!"),
        ),
    ];
    for (tier, text) in steps {
        set_load(&mut world, load, tier);
        let (outcome, events) = exercise(&mut world);
        assert!(matches!(outcome, StrExerciseOutcome::Drawn { .. }));
        assert_eq!(
            events,
            text.map(log).into_iter().collect::<Vec<_>>(),
            "{tier:?}"
        );
        assert_eq!(world.progress.last_reported_encumbrance, tier);
    }
    // Overloaded -> Overtaxed after a report: silent; then Overtaxed -> Unencumbered.
    set_load(&mut world, load, Overtaxed);
    assert_eq!(exercise(&mut world).1, vec![]);
    set_load(&mut world, load, Unencumbered);
    assert_eq!(
        exercise(&mut world).1,
        vec![log("Your movements are now unencumbered.")]
    );
}

#[test]
fn f_he02_09_save_load_persists_aexe_and_last_reported_tier() {
    let (mut world, load) = world();
    // Pre-existing: `SkillTree.skills` is a HashMap whose save order varies
    // per process; cleared so the byte-equal
    // round trip below is deterministic.
    world.hero.skills.skills.clear();
    set_load(&mut world, load, Stressed);
    let _ = exercise(&mut world);
    world.progress.attr_exercise = [-37, 0, 4, -2, 0, 0];
    let json = world.to_save_json().unwrap();
    let loaded =
        SimulationWorld::from_save_json(&json, world.ruleset.clone(), &world.ruleset_ref).unwrap();
    assert_eq!(loaded.progress.attr_exercise, [-37, 0, 4, -2, 0, 0]);
    assert_eq!(loaded.hero_exercise_counter(A_STR), -37);
    assert_eq!(loaded.hero_exercise_counter(A_WIS), 4);
    assert_eq!(loaded.hero_exercise_counter(A_DEX), -2);
    assert_eq!(loaded.progress.last_reported_encumbrance, Stressed);
    assert_eq!(loaded.to_save_json().unwrap(), json);

    // The owner partition transfer carries both fields with HeroProgress.

    // A reloaded unchanged tier reports nothing.
    let mut reloaded = loaded;
    assert_eq!(exercise(&mut reloaded).1, vec![]);

    // Old saves (fields absent) load as AEXE 0 and unencumbered.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let progress = value["progress"].as_object_mut().unwrap();
    assert!(progress.remove("attr_exercise").is_some());
    assert!(progress.remove("last_reported_encumbrance").is_some());
    let legacy = serde_json::to_string(&value).unwrap();
    let mut old =
        SimulationWorld::from_save_json(&legacy, world.ruleset.clone(), &world.ruleset_ref)
            .unwrap();
    assert_eq!(old.progress.attr_exercise, [0; 6]);
    assert_eq!(old.progress.last_reported_encumbrance, Unencumbered);
    assert_eq!(old.progress.attr_base, world.progress.attr_base);
    // The first post-load call reports the carried tier against oldcap 0.
    // Known-mismatch pin: pins the sim's stripped-key load (oldcap 0); C
    // re-syncs on restore (allmain.c:91); a sync child changes this assertion.
    assert_eq!(
        exercise(&mut old).1,
        vec![log("You rebalance your load.  Movement is difficult.")]
    );
}

#[test]
fn f_he02_10_seam_emits_no_exercise_message() {
    for aexe in [0, -1, 49, -49, 50, -50] {
        for roll in [0, 1] {
            let (mut world, _) = world();
            world.progress.attr_exercise[A_STR] = aexe;
            world.rng = rng_with_first_rn2(roll);
            let (_, events) = exercise(&mut world);
            assert_eq!(events, vec![], "AEXE {aexe} roll {roll}");
            assert!(!events.contains(&log("You feel weaker!")));
        }
    }
    let (mut world, load) = world();
    set_load(&mut world, load, Burdened);
    let (_, events) = exercise(&mut world);
    assert!(!events.contains(&log("You feel weaker!")));
    assert_eq!(events.len(), 1, "only the encumbrance report");
}
