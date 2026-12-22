//! M5b S4 (GR10-2): the hero's helpless reason as C's `dynamic_multi_reason`
//! writes it (uhitm.c), read by steal.c `unresponsive` and end.c
//! `done_in_by`.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::end::{EndHow, Killer};
use nethacked_sim::helpless::MultiReason;
use nethacked_sim::SimulationWorld;
use nethacked_types::{AttackType, DamageType};

use crate::elements_tests::draw;
use crate::theft_tests::{attacker, carry, heroine, lines, thief, wait};

/// A heroine that a gelatinous cube's touch (uhitm.c mhitm_ad_plys) has
/// paralysed, with the cube still next to her.
fn paralysed() -> (SimulationWorld, ActorId) {
    let mut w = heroine();
    let pid = w.player_id;
    (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (500, 500);
    let cube = attacker(
        &mut w,
        M::GELATINOUS_CUBE,
        AttackType::Touch,
        DamageType::Paralyze,
    );
    let mut said = Vec::new();
    // a stream where the touch leaves her helpless past the step: C's
    // rndencode draw (allmain.c:72) moved the old one
    w.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(4);
    for _ in 0..50 {
        said.extend(wait(&mut w));
        if w.multi_reason().is_some() {
            break;
        }
    }
    assert!(said
        .iter()
        .any(|l| l == "You are frozen by the gelatinous cube!"));
    (w, cube)
}

/// uhitm.c:3459: "paralyzed by a gelatinous cube", whatever the hero sees,
/// with the cube's `m_id`; a save keeps it.
#[test]
fn a_paralysing_touch_names_the_monster() {
    let (w, _) = paralysed();
    assert_eq!(w.multi_reason(), Some("paralyzed by a gelatinous cube"));
    let json = w.to_save_json().unwrap();
    let back = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert_eq!(back.moveloop.multi_reason, w.moveloop.multi_reason);
}

/// steal.c:517-524: a paralysed hero is `unresponsive`, so the nymph is not
/// charming her out of her armor: with `rn2(10)` she gives up (`cant_take`),
/// with 0 she takes it off herself (`worn_item_removal`).
#[test]
fn a_nymph_takes_armor_off_a_paralysed_hero_herself() {
    for (roll, taken) in [(3, false), (0, true)] {
        let (mut w, cube) = paralysed();
        w.mondead(cube, &mut Vec::new());
        let suit = carry(&mut w, K::PLATE_MAIL, true);
        let nymph = thief(&mut w, M::WOOD_NYMPH, DamageType::StealItem);
        w.level.no_teleport = true;
        // steal.c:430 the pick (the suit weighs 5), steal.c:521
        w.attach_open_tape(vec![draw("rn2", &[5], 0), draw("rn2", &[10], roll)]);
        let mut events = Vec::new();
        w.steal(nymph, None, &mut events);
        assert_eq!(w.tape_left(), 0);
        let said = lines(&events);
        assert!(!said.iter().any(|l| l.contains("charms you")), "{said:?}");
        assert_eq!(w.multi_reason(), Some("paralyzed by a gelatinous cube"));
        let (gives_up, takes_off) = ("but gives up.", "The wood nymph takes off your ");
        let line = if taken { takes_off } else { gives_up };
        assert!(said.iter().any(|l| l.contains(line)), "{said:?}");
        let held = w.arena.items[suit].location == ItemLocation::CarriedBy(nymph);
        assert_eq!(held, taken);
    }
}

/// end.c done_in_by: the killer who paralysed the hero cuts the reason at
/// its first space ("killed by a gelatinous cube, while paralyzed"); another
/// killer leaves it whole (", while paralyzed by a gelatinous cube").
#[test]
fn the_death_says_who_paralysed_the_hero() {
    let (mut w, _) = paralysed();
    w.arena.actors[w.player_id].hp = 1;
    wait(&mut w);
    assert!(w.game_end().is_some());
    assert_eq!(w.multi_reason(), Some("paralyzed"));

    let (mut w, cube) = paralysed();
    w.mondead(cube, &mut Vec::new());
    attacker(&mut w, M::JACKAL, AttackType::Bite, DamageType::Phys);
    w.arena.actors[w.player_id].hp = 1;
    wait(&mut w);
    assert!(w.game_end().is_some());
    assert_eq!(w.multi_reason(), Some("paralyzed by a gelatinous cube"));
}

/// hack.c nomul (hack.c:4161-4173): the `nomul(-3)` of the stoning's third
/// line finds the hero more helpless and returns at once, so the cube's
/// paralysis keeps its turns. Only `nomul(0)` clears the reason; timeout.c
/// sets "getting stoned" itself, which end.c fixup_death takes away for a
/// death by stoning, with the helplessness: no reason is left at her death.
#[test]
fn stoning_leaves_a_longer_paralysis_its_turns_and_its_death_no_reason() {
    let (mut w, cube) = paralysed();
    w.mondead(cube, &mut Vec::new());
    w.hero.afflictions.transient.helpless = 20;
    w.make_stoned(5, None, 0, None, &mut Vec::new());
    let mut said = Vec::new();
    while !said.iter().any(|l| l == "Your limbs have turned to stone.") {
        said.extend(wait(&mut w));
    }
    assert!(w.hero.afflictions.transient.helpless > 3, "{said:?}");
    assert_eq!(w.multi_reason(), Some("getting stoned"));
    while w.game_end().is_none() {
        wait(&mut w);
    }
    assert_eq!(w.hero.afflictions.transient.helpless, 0);
    assert_eq!(w.moveloop.multi_reason, None);
}

/// dothrow.c hurtle: the hero who flies back is helpless "moving through
/// the air"; a save keeps it.
#[test]
fn a_hurtled_hero_is_moving_through_the_air() {
    let mut w = heroine();
    w.hurtle(1, 0, 2, true, &mut Vec::new());
    assert_eq!(w.multi_reason(), Some("moving through the air"));
    let json = w.to_save_json().unwrap();
    let back = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert_eq!(back.multi_reason(), Some("moving through the air"));
}

/// end.c fixup_death: a death by starving while fainted says "fainted",
/// and keeps the helplessness; another death keeps the reason whole.
#[test]
fn a_starving_death_while_fainted_says_fainted() {
    for (how, why) in [
        (EndHow::Starving, "fainted"),
        (EndHow::Died, "fainted from lack of food"),
    ] {
        let mut w = heroine();
        w.hero.afflictions.transient.helpless = 5;
        w.moveloop.multi_reason = Some(MultiReason::FaintedFromHunger);
        w.end_game(how, Killer::by("starvation"));
        assert_eq!(w.multi_reason(), Some(why));
    }
}
