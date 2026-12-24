//! Released5.0 source-only expectations: attrib.c1245-1265,
//! hack.c2616-2635/4295-4395, pickup.c1583-1609, mkobj.c1947-1955.
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::inventory::EncumbranceTier::*;
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId, Prop, Ruleset};
use nethacked_sim::{ActionAst, Coord, Direction, GameEvent, SimulationWorld, Tile};
use nethacked_types::Buc;
use rand::RngCore;
use std::sync::Arc;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/turn.rs"]
mod turn;

/// The model `rng` advanced by the quiet hero turns `w` ran since `t0`.
fn after_turns(
    rng: &rand_chacha::ChaCha8Rng,
    w: &SimulationWorld,
    t0: u64,
) -> rand_chacha::ChaCha8Rng {
    let mut rng = rng.clone();
    turn::hero_turns(&mut rng, w, t0, w.scheduler.turn - t0);
    rng
}

const HERE: Coord = Coord::new_unchecked(10, 10);
const EAST: Coord = Coord::new_unchecked(11, 10);

fn assert_same_state(world: &SimulationWorld, wait: &SimulationWorld, refusal: &str) {
    let refusal_event = GameEvent::LogMessage {
        text: refusal.into(),
    };
    assert_eq!(
        world
            .event_log
            .iter()
            .filter(|event| **event == refusal_event)
            .count(),
        1
    );
    let remaining_events: std::collections::VecDeque<_> = world
        .event_log
        .iter()
        .filter(|event| **event != refusal_event)
        .cloned()
        .collect();
    assert_eq!(remaining_events, wait.event_log);
    let actual = serde_json::to_value(world).unwrap();
    let mut expected = serde_json::to_value(wait).unwrap();
    // The refused action contributes precisely its verified message above;
    // all other serialized state must match the normal-action Wait control.
    expected["event_log"] = actual["event_log"].clone();
    for (key, value) in actual.as_object().unwrap() {
        assert!(value == &expected[key], "state field differs: {key}");
    }
}

fn world() -> SimulationWorld {
    let mut world = one_hero::new(413);
    world.arena.actors.retain(|id, _| id == world.player_id);
    world.arena.items.clear();
    world.set_uwep(None);
    world.arena.actors.get_mut(world.player_id).unwrap().coord = HERE;
    world.level.set_tile(HERE, Tile::Room);
    world.level.set_tile(EAST, Tile::Room);
    world.progress.attr_base[0] = 100;
    world.progress.attr_base[4] = 10;
    turn::quiet(&mut world);
    world
}

/// `action`, and yes to C `lift_object`'s question about a heavier load.
fn lift(w: &mut SimulationWorld, action: ActionAst) -> Vec<GameEvent> {
    let mut events = w.step_player_action(action);
    if w.pending_question().is_some() {
        events.extend(w.step_player_action(ActionAst::Answer(Reply::Yes)));
    }
    events
}

fn owned_item(world: &mut SimulationWorld, weight: u32, location: ItemLocation) -> ItemId {
    let mut rules = (*Ruleset::vanilla()).clone();
    let def = rules
        .items
        .iter_mut()
        .find(|d| d.id == Some(ItemKindId::DAGGER))
        .unwrap();
    def.weight = weight;
    rules.reindex();
    world.ruleset = Arc::new(rules);
    let item = world
        .ruleset
        .create_item_record_by_id(ItemKindId::DAGGER, location, Buc::Uncursed)
        .unwrap();
    assert_eq!(item.weight, weight);
    world.arena.spawn_item(item)
}

#[test]
fn public_capacity_uses_encoded_strength_constitution_and_levitation() {
    let mut world = world();
    for (strength, con, expected) in [
        (49, 10, 775),
        (50, 10, 800),
        (99, 10, 800),
        (100, 10, 825),
        (121, 10, 825),
        (122, 10, 850),
        (125, 25, 1000),
        (3, 3, 200),
        (3, 0, 200),
    ] {
        world.progress.attr_base[0] = strength;
        world.progress.attr_base[4] = con;
        assert_eq!(world.hero_weight_capacity(), expected);
    }
    world.set_intrinsic(Prop::Levitation, FROMOUTSIDE);
    assert_eq!(world.hero_weight_capacity(), 1000);
}

#[test]
fn public_owned_pickup_drop_and_exact_lifting_boundary() {
    for (weight, accepted, tier) in [
        (825, true, Unencumbered),
        (826, true, Burdened),
        (1238, true, Stressed),
        (1650, true, Strained),
        (2063, true, Overtaxed),
        (2474, true, Overtaxed),
        (2475, false, Unencumbered),
        (u32::MAX, false, Unencumbered),
    ] {
        let mut world = world();
        let item = owned_item(&mut world, weight, ItemLocation::Floor(HERE));
        let expected_rng = world.rng.clone();
        let t0 = world.scheduler.turn;
        let mut wait: SimulationWorld =
            serde_json::from_value(serde_json::to_value(&world).unwrap()).unwrap();
        wait.step_player_action(ActionAst::Wait);
        let turn = world.scheduler.turn;
        let events = lift(&mut world, ActionAst::PickUp);
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, GameEvent::ItemPickedUp { .. })),
            accepted
        );
        assert_eq!(
            world.hero_carried_weight(),
            if accepted { weight } else { 0 }
        );
        assert_eq!(world.hero_encumbrance(), tier);
        if !accepted {
            wait.observe_object(item); // the refusal names it
            assert_eq!(world.scheduler.turn, wait.scheduler.turn);
            assert_eq!(world.scheduler.hero_energy, wait.scheduler.hero_energy);
            assert_same_state(
                &world,
                &wait,
                "There is a +0 dagger here, but it is too heavy for you to lift.",
            );
        }
        if accepted {
            assert_eq!(
                world.rng.next_u64(),
                after_turns(&expected_rng, &world, t0).next_u64()
            );
            assert!(world.scheduler.turn > turn);
            world.step_player_action(ActionAst::Drop(0));
            assert_eq!(world.hero_carried_weight(), 0);
        } else {
            assert!(world.scheduler.turn > turn);
            assert_eq!(world.rng.next_u64(), wait.rng.next_u64());
        }
        assert_eq!(
            world.arena.items.get(item).unwrap().location,
            ItemLocation::Floor(HERE)
        );
    }
}

#[test]
fn overloaded_public_movement_blocks_and_drop_restores_movement_without_rng() {
    let mut world = world();
    let hero = world.player_id;
    owned_item(&mut world, 2475, ItemLocation::CarriedBy(hero));
    let mut wait: SimulationWorld =
        serde_json::from_value(serde_json::to_value(&world).unwrap()).unwrap();
    wait.step_player_action(ActionAst::Wait);
    let events = world.step_player_action(ActionAst::Move(Direction::East));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage{text} if text == "You collapse under your load.")
    ));
    assert!(!events.iter().any(|e| matches!(
        e,
        GameEvent::ActorMoved { .. }
            | GameEvent::AttackLanded { .. }
            | GameEvent::AttackMissed { .. }
    )));
    assert_eq!(world.arena.actors.get(hero).unwrap().coord, HERE);
    assert_eq!(world.scheduler.turn, wait.scheduler.turn);
    assert_eq!(world.scheduler.hero_energy, wait.scheduler.hero_energy);
    assert_eq!(world.rng.next_u64(), wait.rng.next_u64());
    world.progress.attr_base[0] = 125;
    assert_eq!(world.hero_encumbrance(), Overtaxed);
    world.step_player_action(ActionAst::Move(Direction::East));
    assert_eq!(world.arena.actors.get(hero).unwrap().coord, EAST);
    world.step_player_action(ActionAst::Drop(0));
    assert_eq!(world.hero_encumbrance(), Unencumbered);
}

#[test]
fn container_actions_recompute_nested_bag_weights_and_save_roundtrip() {
    for (buc, expected) in [(Buc::Blessed, 22), (Buc::Uncursed, 28), (Buc::Cursed, 67)] {
        let mut world = world();
        let hero = world.player_id;
        let bag = world.arena.spawn_item(
            world
                .ruleset
                .create_item_record_by_id(
                    ItemKindId::BAG_OF_HOLDING,
                    ItemLocation::CarriedBy(hero),
                    buc,
                )
                .unwrap(),
        );
        let sack = world.arena.spawn_item(
            world
                .ruleset
                .create_item_record_by_id(
                    ItemKindId::SACK,
                    ItemLocation::CarriedBy(hero),
                    Buc::Uncursed,
                )
                .unwrap(),
        );
        owned_item(&mut world, 11, ItemLocation::InContainer(sack));
        assert_eq!(world.hero_carried_weight(), 41);
        let carried = world.arena.items_carried_by(hero);
        world.step_player_action(ActionAst::PutInContainer {
            item_index: carried.iter().position(|id| *id == sack).unwrap(),
            container_index: carried.iter().position(|id| *id == bag).unwrap(),
        });
        assert_eq!(world.hero_carried_weight(), expected);
        let mut restored: SimulationWorld =
            serde_json::from_str(&serde_json::to_string(&world).unwrap()).unwrap();
        assert_eq!(restored.hero_carried_weight(), expected);
        assert_eq!(restored.hero_encumbrance(), world.hero_encumbrance());
        assert_eq!(restored.rng.next_u64(), world.rng.next_u64());
        world.step_player_action(ActionAst::TakeFromContainer {
            container_index: 0,
            item_index: 0,
        });
        assert_eq!(world.hero_carried_weight(), 41);
        assert_eq!(
            world.arena.items.get(bag).unwrap().location,
            ItemLocation::CarriedBy(hero)
        );
    }
}

#[test]
fn container_removal_refusal_projects_weight_and_restores_parent() {
    let mut world = world();
    let hero = world.player_id;
    let bag = world.arena.spawn_item(
        world
            .ruleset
            .create_item_record_by_id(
                ItemKindId::BAG_OF_HOLDING,
                ItemLocation::CarriedBy(hero),
                Buc::Blessed,
            )
            .unwrap(),
    );
    let item = owned_item(&mut world, 2460, ItemLocation::InContainer(bag));
    assert_eq!(world.hero_carried_weight(), 630);
    let mut wait: SimulationWorld =
        serde_json::from_value(serde_json::to_value(&world).unwrap()).unwrap();
    wait.step_player_action(ActionAst::Wait);
    world.step_player_action(ActionAst::TakeFromContainer {
        container_index: 0,
        item_index: 0,
    });
    wait.observe_object(item); // the refusal names both
    wait.observe_object(bag);
    assert_eq!(
        world.arena.items.get(item).unwrap().location,
        ItemLocation::InContainer(bag)
    );
    assert_eq!(world.hero_carried_weight(), 630);
    assert_eq!(world.scheduler.turn, wait.scheduler.turn);
    assert_eq!(world.scheduler.hero_energy, wait.scheduler.hero_energy);
    assert_same_state(
        &world,
        &wait,
        "There is a +0 dagger in the bag, but you cannot carry any more.",
    );
    assert_eq!(world.rng.next_u64(), wait.rng.next_u64());
    world.progress.attr_base[4] = 11;
    let take = ActionAst::TakeFromContainer {
        container_index: 0,
        item_index: 0,
    };
    lift(&mut world, take);
    assert_eq!(world.hero_carried_weight(), 2475);
    assert_eq!(
        world.arena.items.get(item).unwrap().location,
        ItemLocation::CarriedBy(hero)
    );
}

#[test]
fn recursive_contents_and_root_overflow_saturate() {
    let mut world = world();
    let hero = world.player_id;
    let sack = world.arena.spawn_item(
        world
            .ruleset
            .create_item_record_by_id(
                ItemKindId::SACK,
                ItemLocation::CarriedBy(hero),
                Buc::Uncursed,
            )
            .unwrap(),
    );
    owned_item(&mut world, u32::MAX, ItemLocation::InContainer(sack));
    owned_item(&mut world, 1, ItemLocation::InContainer(sack));
    owned_item(&mut world, 1, ItemLocation::CarriedBy(hero));
    assert_eq!(world.hero_carried_weight(), u32::MAX);
    assert_eq!(world.hero_encumbrance(), Overloaded);
}

#[test]
fn custom_owned_pack_weight_blocks_pickup_after_display_rename() {
    let mut world = world();
    let mut rules = (*Ruleset::vanilla()).clone();
    let mut def = rules.item_by_id(ItemKindId::DAGGER).unwrap().clone();
    def.id = None;
    def.name = "Pack ballast".into();
    def.weight = 2475;
    rules.items.push(def);
    rules.reindex();
    world.ruleset = Arc::new(rules);
    let mut record = world
        .ruleset
        .create_item_record("Pack ballast", ItemLocation::Floor(HERE), Buc::Uncursed)
        .unwrap();
    assert_eq!(record.weight, 2475);
    record.name = "dagger".into();
    let item = world.arena.spawn_item(record);
    world.step_player_action(ActionAst::PickUp);
    assert_eq!(
        world.arena.items.get(item).unwrap().location,
        ItemLocation::Floor(HERE)
    );
    assert_eq!(world.hero_carried_weight(), 0);
}

#[test]
fn overloaded_move_cannot_bypass_through_bump_or_pet_displacement() {
    for tame in [false, true] {
        let mut world = world();
        let hero = world.player_id;
        owned_item(&mut world, 2475, ItemLocation::CarriedBy(hero));
        let target = world.spawn_monster_by_name("giant ant", EAST).unwrap();
        let actor = world.arena.actors.get_mut(target).unwrap();
        actor.is_tame = tame;
        actor.speed = 0;
        let hp = actor.hp;
        world.step_player_action(ActionAst::Move(Direction::East));
        assert_eq!(world.arena.actors.get(hero).unwrap().coord, HERE);
        assert_eq!(world.arena.actors.get(target).unwrap().coord, EAST);
        assert_eq!(world.arena.actors.get(target).unwrap().hp, hp);
    }
}

#[test]
fn overloaded_impaired_move_matches_wait_without_direction_rng() {
    for (confused, stunned) in [(100, 0), (0, 100), (100, 100)] {
        let mut world = world();
        let hero = world.player_id;
        owned_item(&mut world, 2475, ItemLocation::CarriedBy(hero));
        world.hero.afflictions.transient.confused = confused;
        world.hero.afflictions.transient.stunned = stunned;
        let mut wait: SimulationWorld =
            serde_json::from_value(serde_json::to_value(&world).unwrap()).unwrap();
        wait.step_player_action(ActionAst::Wait);
        let events = world.step_player_action(ActionAst::Move(Direction::East));
        assert!(events.iter().any(|event| matches!(event, GameEvent::LogMessage {text} if text == "You collapse under your load.")));
        // C carrying_too_much's nomul(0) (hack.c:2631) stops what the hero does
        assert!(world.moveloop.interrupted);
        wait.moveloop.interrupted = true;
        wait.plight.udx = 1; // C set_move_cmd, before domove_core stops her
        assert_eq!(world.arena.actors.get(hero).unwrap().coord, HERE);
        assert_eq!(world.scheduler.turn, wait.scheduler.turn);
        assert_eq!(world.scheduler.hero_energy, wait.scheduler.hero_energy);
        assert_same_state(&world, &wait, "You collapse under your load.");
        assert_eq!(world.rng.next_u64(), wait.rng.next_u64());
    }
}

fn said(events: &[GameEvent]) -> Vec<String> {
    let lines = events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    });
    lines.collect()
}

/// C do_attack (uhitm.c:531): an overtaxed hero who fights is refused, and
/// the monster keeps its hit points; strained at one hit point, the fight's
/// exertion makes her pass out (hack.c overexertion).
#[test]
fn a_hero_too_loaded_to_fight_does_not_strike() {
    for (weight, refused) in [(2063, true), (1650, false)] {
        let mut world = world();
        let hero = world.player_id;
        owned_item(&mut world, weight, ItemLocation::CarriedBy(hero));
        let ant = world.spawn_monster_by_name("giant ant", EAST).unwrap();
        world.arena.actors[ant].speed = 0;
        let hp = world.arena.actors[ant].hp;
        world.arena.actors[hero].hp = 1;
        world.arena.actors[hero].max_hp = 1;
        while world.scheduler.turn % 3 == 0 {
            world.step_player_action(ActionAst::Wait);
        }
        let t0 = world.scheduler.turn;
        let lines = said(&world.step_player_action(ActionAst::MeleeAttack(EAST)));
        let loaded = "You cannot fight while so heavily loaded.";
        assert_eq!(lines.iter().any(|l| l == loaded), refused, "{lines:?}");
        let fainted = lines.iter().any(|l| l == "You pass out from exertion!");
        assert_eq!(fainted, !refused, "{lines:?}");
        if refused {
            assert_eq!(world.arena.actors[ant].hp, hp);
        }
        assert!(world.scheduler.turn > t0);
    }
}

/// C spelleffects_check (spell.c:1279): too loaded, her concentration
/// falters; the turn is spent and no energy.
#[test]
fn a_hero_too_loaded_to_cast_falters() {
    let mut world = world();
    let hero = world.player_id;
    owned_item(&mut world, 2063, ItemLocation::CarriedBy(hero));
    world.spells.spl_book = vec![nethacked_sim::spell::Spell {
        sp_id: nethacked_data::ItemKindId::SPE_FORCE_BOLT,
        sp_lev: 1,
        sp_know: 20_000,
    }];
    (world.player_pw, world.player_max_pw) = (50, 50);
    let t0 = world.scheduler.turn;
    let cast = ActionAst::Cast {
        spell_index: 0,
        dir: Direction::East,
    };
    let lines = said(&world.step_player_action(cast));
    let falters = "Your concentration falters while carrying so much stuff.";
    assert_eq!(
        lines.first().map(String::as_str),
        Some(falters),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("You cast")),
        "{lines:?}"
    );
    assert_eq!(world.player_pw, 50);
    assert!(world.scheduler.turn > t0);
}
