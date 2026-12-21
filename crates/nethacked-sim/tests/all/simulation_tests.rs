//! Integration test suite for NetHackED simulation engine.

use nethacked_arena::{ActorRecord, ItemLocation, ItemRecord};
use nethacked_core::engraving::EngravingMedium;
use nethacked_core::{Reply, WaterType};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{
    create_item_record, create_monster_record, CharacterConfig, Gender, ItemKindId,
    MonsterSpeciesId, Prop, RaceId, RoleId, WornMask,
};
use nethacked_dungeon::RoomType;
use nethacked_sim::{
    ActionAst, Alignment, Buc, Coord, Direction, DoorState, GameEvent, Intrinsics, ItemClass,
    SimulationWorld, SpellKind, Tile,
};
use rand::{Rng, SeedableRng};

#[test]
fn test_simulation_world_init() {
    let world = SimulationWorld::new_with_seed(100);
    let player = world.arena.actors.get(world.player_id).unwrap();
    assert_eq!(player.hp, 16); // C u_init newhp(): Valkyrie 14 + human 2
    assert!(player.is_player);
}

#[test]
fn test_simulation_step_wait() {
    let mut world = SimulationWorld::new_with_seed(100);
    let events = world.step_menu_requested(ActionAst::Wait);
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::TurnAdvanced { .. })));
    assert_eq!(world.scheduler.turn, 2);
}

#[test]
fn test_deterministic_replay() {
    let mut sim1 = SimulationWorld::new_with_seed(555);
    let mut sim2 = SimulationWorld::new_with_seed(555);

    let actions = vec![
        ActionAst::Wait,
        ActionAst::Move(Direction::East),
        ActionAst::Wait,
        ActionAst::Move(Direction::South),
    ];

    let mut events1 = Vec::new();
    let mut events2 = Vec::new();

    for act in &actions {
        events1.extend(sim1.step_player_action(act.clone()));
        events2.extend(sim2.step_player_action(act.clone()));
    }

    assert_eq!(events1, events2);
    assert_eq!(sim1.scheduler.turn, sim2.scheduler.turn);
    assert_eq!(
        sim1.arena.actors.get(sim1.player_id).unwrap().coord,
        sim2.arena.actors.get(sim2.player_id).unwrap().coord
    );
}

/// C test_move refuses a step into a wall silently (without `mention_walls`) and in no time.
#[test]
fn test_movement_into_wall_is_silent() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let wall_coord = Coord::new(p_coord.x + 1, p_coord.y).unwrap();
    sim.level
        .set_tile(wall_coord, Tile::Wall { horizontal: true });

    let turn = sim.scheduler.turn;
    let events = sim.step_player_action(ActionAst::Move(Direction::East));
    assert!(!events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { .. })));
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().coord, p_coord);
    assert_eq!(sim.scheduler.turn, turn);
}

#[test]
fn test_door_open_close_kick_lifecycle() {
    // no pet: it would stand in the doorway of this seed
    let mut sim = SimulationWorld::new_with_character(
        1,
        nethacked_data::CharacterConfig {
            pettype: nethacked_data::PetType::None,
            ..Default::default()
        },
    );
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let door_coord = Coord::new(p_coord.x + 1, p_coord.y).unwrap();

    // 1. Setup closed door
    sim.level.set_tile(
        door_coord,
        Tile::Door {
            state: DoorState::Closed,
            trapped: false,
        },
    );

    // 2. Open door action
    let events = sim.step_player_action(ActionAst::OpenDoor(door_coord));
    assert!(events.iter().any(|e| matches!(e, GameEvent::DoorToggled { coord, new_state: DoorState::Open } if *coord == door_coord)));
    assert_eq!(
        sim.level.get_tile(door_coord),
        &Tile::Door {
            state: DoorState::Open,
            trapped: false
        }
    );

    // 3. Close door action
    let events_close = sim.step_player_action(ActionAst::CloseDoor(door_coord));
    assert!(events_close.iter().any(|e| matches!(e, GameEvent::DoorToggled { coord, new_state: DoorState::Closed } if *coord == door_coord)));
    assert_eq!(
        sim.level.get_tile(door_coord),
        &Tile::Door {
            state: DoorState::Closed,
            trapped: false
        }
    );

    // 4. Kick door action -> Broken
    let events_kick = sim.step_player_action(ActionAst::Kick(door_coord));
    assert!(events_kick.iter().any(|e| matches!(e, GameEvent::DoorToggled { coord, new_state: DoorState::Broken } if *coord == door_coord)));
    assert_eq!(
        sim.level.get_tile(door_coord),
        &Tile::Door {
            state: DoorState::Broken,
            trapped: false
        }
    );
}

#[test]
fn test_melee_attack_action() {
    let mut sim = SimulationWorld::new_with_seed(0);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let mon_coord = Coord::new(p_coord.x + 1, p_coord.y).unwrap();

    let goblin = ActorRecord {
        sex: None,
        species: None,
        name: "Orc".into(),
        coord: mon_coord,
        hp: 5,
        max_hp: 5,
        // C to-hit: tmp = 1 + AC 23 + lvl 1 + unskilled long sword -4 = 21 > any d20.
        ac: 23,
        level: 1,
        speed: 10,
        movement: 0,
        alignment: Alignment::Chaotic,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    };
    let mon_id = sim.arena.spawn_actor(goblin);

    let events = sim.step_player_action(ActionAst::MeleeAttack(mon_coord));
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::AttackLanded { target, .. } if *target == mon_id)));
    // `movemon` ends with dmonsfree (mon.c:1340): the dead are gone
    assert!(sim
        .arena
        .actors
        .get(mon_id)
        .is_none_or(|m| m.hp < 5 || m.is_dead));
}

#[test]
fn test_simulation_world_serde_roundtrip() {
    let sim = SimulationWorld::new_with_seed(777);
    let json = serde_json::to_string(&sim).expect("Serialization failed");
    let restored: SimulationWorld = serde_json::from_str(&json).expect("Deserialization failed");

    assert_eq!(sim.player_id, restored.player_id);
    assert_eq!(sim.level.rooms.len(), restored.level.rooms.len());
    assert_eq!(sim.scheduler.turn, restored.scheduler.turn);
}

#[test]
fn test_zap_wand_beam_propagation_and_damage() {
    let mut sim = SimulationWorld::new_with_seed(101);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    for dx in 1..=4 {
        let c = Coord::new(p_coord.x + dx, p_coord.y).unwrap();
        sim.level.set_tile(c, Tile::Room);
    }

    let target_coord = Coord::new(p_coord.x + 2, p_coord.y).unwrap();
    let mon = ActorRecord {
        sex: None,
        species: None,
        name: "Goblin Archer".into(),
        coord: target_coord,
        hp: 10,
        max_hp: 10,
        ac: 8,
        level: 1,
        speed: 10,
        movement: 0,
        alignment: Alignment::Chaotic,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    };
    let mon_id = sim.arena.spawn_actor(mon);
    // Zapping now requires a carried wand.
    sim.arena.spawn_item(create_item_record(
        ItemKindId::WAN_STRIKING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));

    let events = sim.step_player_action(ActionAst::ZapWand {
        dir: Direction::East,
        energy: 5,
    });

    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::BeamPropagated { .. })));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::AttackLanded { target, lethal: true, .. } if *target == mon_id)
    ));
    // `movemon` ends with dmonsfree (mon.c:1340): the dead are gone
    assert!(sim.arena.actors.get(mon_id).is_none_or(|m| m.is_dead));
}

#[test]
fn test_wands_of_digging_and_teleportation_do_not_damage() {
    // C zap.c:3459 (zap_dig) never hurts monsters; teleportation relocates them.
    for kind in [ItemKindId::WAN_DIGGING, ItemKindId::WAN_TELEPORTATION] {
        let mut sim = SimulationWorld::new_with_seed(101);
        let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
        for dx in 1..=4 {
            let c = Coord::new(p_coord.x + dx, p_coord.y).unwrap();
            sim.level.set_tile(c, Tile::Room);
        }

        let target_coord = Coord::new(p_coord.x + 2, p_coord.y).unwrap();
        let mon = ActorRecord {
            sex: None,
            species: None,
            name: "Goblin Archer".into(),
            coord: target_coord,
            hp: 10,
            max_hp: 10,
            ac: 8,
            level: 1,
            speed: 10,
            movement: 0,
            alignment: Alignment::Chaotic,
            intrinsics: Intrinsics::default(),
            is_player: false,
            is_dead: false,
            is_tame: false,
            tameness: 0,
            is_unique: false,
            abilities: Vec::new(),
            is_peaceful: false,
            mspec_used: 0,
            malign: 0,
            is_fleeing: false,
            is_cancelled: false,
            mon: Default::default(),
        };
        let mon_id = sim.arena.spawn_actor(mon);
        // Zapping now requires a carried wand.
        sim.arena.spawn_item(create_item_record(
            kind,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Uncursed,
        ));

        let events = sim.step_player_action(ActionAst::ZapWand {
            dir: Direction::East,
            energy: 5,
        });

        assert!(events
            .iter()
            .any(|e| matches!(e, GameEvent::BeamPropagated { .. })));
        assert!(!events
            .iter()
            .any(|e| matches!(e, GameEvent::AttackLanded { .. })));
        let mon_after = sim.arena.actors.get(mon_id).unwrap();
        assert!(!mon_after.is_dead);
        assert_eq!(mon_after.hp, 10);
    }
}

#[test]
fn test_pickup_and_drop_lifecycle() {
    let mut sim = SimulationWorld::new_with_seed(102);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    let gem_id = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "emerald".into(),
        class: ItemClass::Gem,
        weight: 1,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::Floor(p_coord),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let events_pickup = sim.step_player_action(ActionAst::PickUp);
    assert!(events_pickup
        .iter()
        .any(|e| matches!(e, GameEvent::ItemPickedUp { item, .. } if *item == gem_id)));
    assert_eq!(
        sim.arena.items.get(gem_id).unwrap().location,
        ItemLocation::CarriedBy(sim.player_id)
    );

    let carried = sim.arena.items_carried_by(sim.player_id);
    let gem_idx = carried.iter().position(|&id| id == gem_id).unwrap();
    let events_drop = sim.step_player_action(ActionAst::Drop(gem_idx));
    assert!(events_drop
        .iter()
        .any(|e| matches!(e, GameEvent::ItemDropped { item, .. } if *item == gem_id)));
    assert_eq!(
        sim.arena.items.get(gem_id).unwrap().location,
        ItemLocation::Floor(p_coord)
    );
}

#[test]
fn test_wield_weapon() {
    let mut sim = SimulationWorld::new_with_seed(103);
    let sword_id = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "long sword".into(),
        class: ItemClass::Weapon,
        weight: 30,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == sword_id).unwrap();
    let events = sim.step_player_action(ActionAst::Wield(idx));
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::ItemWielded { item, .. } if *item == sword_id)));
    assert_eq!(sim.uwep(), Some(sword_id));
}

#[test]
fn test_descend_and_ascend_stairs() {
    let mut sim = SimulationWorld::new_with_seed(104);
    let down_stairs = sim.level.stairs_down;

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = down_stairs;
    }

    let events_down = sim.step_player_action(ActionAst::Descend);
    assert!(events_down.iter().any(|e| matches!(
        e,
        GameEvent::LevelChanged {
            from_depth: 1,
            to_depth: 2
        }
    )));
    assert_eq!(sim.depth, 2);

    let events_up = sim.step_player_action(ActionAst::Ascend);
    assert!(events_up.iter().any(|e| matches!(
        e,
        GameEvent::LevelChanged {
            from_depth: 2,
            to_depth: 1
        }
    )));
    assert_eq!(sim.depth, 1);
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().coord,
        down_stairs
    );
}

#[test]
fn test_container_put_and_take() {
    let mut sim = SimulationWorld::new_with_seed(1);
    let sack = sim.arena.spawn_item(create_item_record(
        ItemKindId::SACK,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let dagger = sim.arena.spawn_item(create_item_record(
        ItemKindId::DAGGER,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let sack_idx = carried.iter().position(|&id| id == sack).unwrap();
    let dagger_idx = carried.iter().position(|&id| id == dagger).unwrap();

    let events = sim.step_player_action(ActionAst::PutInContainer {
        item_index: dagger_idx,
        container_index: sack_idx,
    });
    assert!(events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text == "You put a +0 dagger into the bag.")));
    assert_eq!(
        sim.arena.items.get(dagger).unwrap().location,
        ItemLocation::InContainer(sack)
    );

    let carried_after = sim.invent();
    let sack_idx_after = carried_after.iter().position(|&id| id == sack).unwrap();
    let events_take = sim.step_player_action(ActionAst::TakeFromContainer {
        container_index: sack_idx_after,
        item_index: 0,
    });
    // it joins the Valkyrie's own dagger (C out_container -> addinv)
    assert!(events_take.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text == "b - a +0 dagger (alternate weapon; not wielded) (2 in total).")
    ));
    let carried = sim.invent().into_iter().map(|id| &sim.arena.items[id]);
    let daggers = carried.filter(|item| item.name == "dagger");
    assert_eq!(daggers.map(|item| item.quantity).sum::<u32>(), 2);
}

#[test]
fn test_container_boh_in_boh_explosion() {
    let mut sim = SimulationWorld::new_with_seed(106);
    let boh1 = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let boh2 = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx1 = carried.iter().position(|&id| id == boh1).unwrap();
    let idx2 = carried.iter().position(|&id| id == boh2).unwrap();

    let initial_hp = sim.arena.actors.get(sim.player_id).unwrap().hp;
    let events = sim.step_player_action(ActionAst::PutInContainer {
        item_index: idx1,
        container_index: idx2,
    });

    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("blasted by a magical explosion"))));
    assert!(sim.arena.items.get(boh1).is_none());
    assert!(sim.arena.items.get(boh2).is_none());
    assert!(sim.arena.actors.get(sim.player_id).unwrap().hp < initial_hp);
}

/// Puts `item` (by id) into `container` (by id) via the action handler.
fn put_in(
    sim: &mut SimulationWorld,
    item: nethacked_arena::ItemId,
    container: nethacked_arena::ItemId,
) -> Vec<GameEvent> {
    let carried = sim.arena.items_carried_by(sim.player_id);
    let i = carried.iter().position(|&id| id == item).unwrap();
    let c = carried.iter().position(|&id| id == container).unwrap();
    sim.step_player_action(ActionAst::PutInContainer {
        item_index: i,
        container_index: c,
    })
}

fn carried_wand(
    sim: &mut SimulationWorld,
    kind: ItemKindId,
    charges: i8,
) -> nethacked_arena::ItemId {
    let mut rec = create_item_record(kind, ItemLocation::CarriedBy(sim.player_id), Buc::Uncursed);
    rec.enchantment = charges;
    sim.arena.spawn_item(rec)
}

#[test]
fn test_boh_explodes_on_charged_cancellation_not_empty() {
    let mut sim = SimulationWorld::new_with_seed(107);
    let boh = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let empty = carried_wand(&mut sim, ItemKindId::WAN_CANCELLATION, 0);
    let events = put_in(&mut sim, empty, boh);
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("You put"))));
    let charged = carried_wand(&mut sim, ItemKindId::WAN_CANCELLATION, 2);
    let events = put_in(&mut sim, charged, boh);
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("blasted by a magical explosion"))));
    assert!(sim.arena.items.get(boh).is_none());
}

#[test]
fn test_boh_explodes_on_sack_containing_boh() {
    let mut sim = SimulationWorld::new_with_seed(108);
    let outer = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let sack = sim.arena.spawn_item(create_item_record(
        ItemKindId::SACK,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let inner = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::InContainer(sack),
        Buc::Uncursed,
    ));
    let _ = inner;
    // Sack holding a BoH at depth 1: rn2(2) <= 1 always explodes.
    let events = put_in(&mut sim, sack, outer);
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("blasted by a magical explosion"))));
    assert!(sim.arena.items.get(outer).is_none());
}

#[test]
fn test_boh_into_plain_sack_is_safe() {
    let mut sim = SimulationWorld::new_with_seed(109);
    let boh = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let sack = sim.arena.spawn_item(create_item_record(
        ItemKindId::SACK,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let events = put_in(&mut sim, boh, sack);
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("You put"))));
    assert!(sim.arena.items.get(boh).is_some());
}

#[test]
fn test_boh_explosion_scatters_inserted_boh_contents_per_item() {
    // pickup.c:2667: the inserted BoH's contents get the per-item 1/13 treatment
    // (most survive on the floor) instead of being destroyed wholesale.
    let mut sim = SimulationWorld::new_with_seed(110);
    let outer = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let inner = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let daggers: Vec<_> = (0..20)
        .map(|_| {
            sim.arena.spawn_item(create_item_record(
                ItemKindId::DAGGER,
                ItemLocation::InContainer(inner),
                Buc::Uncursed,
            ))
        })
        .collect();
    let events = put_in(&mut sim, inner, outer);
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("blasted by a magical explosion"))));
    let survivors = daggers
        .iter()
        .filter(|&&d| {
            matches!(
                sim.arena.items.get(d).map(|r| r.location.clone()),
                Some(ItemLocation::Floor(_))
            )
        })
        .count();
    assert!(
        survivors >= 10,
        "most inner contents scatter, got {survivors}"
    );
    assert!(sim.arena.items.get(inner).is_none());
}

#[test]
fn test_boh_explodes_on_charged_bag_of_tricks() {
    let mut sim = SimulationWorld::new_with_seed(111);
    let boh = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let mut rec = create_item_record(
        ItemKindId::BAG_OF_TRICKS,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    );
    rec.enchantment = 0;
    let empty = sim.arena.spawn_item(rec.clone());
    let events = put_in(&mut sim, empty, boh);
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("You put"))));
    rec.enchantment = 3;
    let charged = sim.arena.spawn_item(rec);
    let events = put_in(&mut sim, charged, boh);
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("blasted by a magical explosion"))));
}

#[test]
fn test_boh_explosion_leaves_no_orphaned_contents() {
    let mut sim = SimulationWorld::new_with_seed(112);
    let boh = sim.arena.spawn_item(create_item_record(
        ItemKindId::BAG_OF_HOLDING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let sack = sim.arena.spawn_item(create_item_record(
        ItemKindId::SACK,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let mut rec = create_item_record(
        ItemKindId::WAN_CANCELLATION,
        ItemLocation::InContainer(sack),
        Buc::Uncursed,
    );
    rec.enchantment = 4;
    let wand = sim.arena.spawn_item(rec);
    let events = put_in(&mut sim, sack, boh);
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("blasted by a magical explosion"))));
    assert!(sim.arena.items.get(sack).is_none());
    assert!(sim.arena.items.get(wand).is_none());
    for (_, rec) in sim.arena.items.iter() {
        if let ItemLocation::InContainer(c) = rec.location {
            assert!(
                sim.arena.items.get(c).is_some(),
                "orphaned item {}",
                rec.name
            );
        }
    }
}

#[test]
fn test_water_dipping() {
    use nethacked_types::WaterType;
    let mut sim = SimulationWorld::new_with_seed(107);
    let weapon = sim.arena.spawn_item(create_item_record(
        ItemKindId::LONG_SWORD,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Cursed,
    ));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == weapon).unwrap();

    let events = sim.step_player_action(ActionAst::Dip {
        item_index: idx,
        into_water: WaterType::Holy,
    });
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text == "Your long sword glows with a light blue aura.")
    ));
    assert_eq!(sim.arena.items.get(weapon).unwrap().buc, Buc::Blessed);
}

#[test]
fn test_quaff_healing() {
    let mut sim = SimulationWorld::new_with_seed(108);
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.hp = 5;
    }

    let potion = sim.arena.spawn_item(create_item_record(
        ItemKindId::POT_HEALING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == potion).unwrap();

    let events = sim.step_player_action(ActionAst::Quaff(idx));
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("much better"))));
    assert!(sim.arena.actors.get(sim.player_id).unwrap().hp > 5);
    assert!(sim.arena.items.get(potion).is_none());
}

#[test]
fn test_monster_dijkstra_hunting() {
    let mut sim = SimulationWorld::new_with_seed(109);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    let mut m_coord = None;
    for dx in [2, -2, 3, -3] {
        let nx = p_coord.x as isize + dx;
        if nx >= 0 {
            if let Some(c) = Coord::new(nx as usize, p_coord.y) {
                if sim.level.is_passable(c) && sim.actor_at(c).is_none() {
                    m_coord = Some(c);
                    break;
                }
            }
        }
    }
    let m_coord = m_coord.unwrap_or(sim.level.rooms[0].center());
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let goblin_id = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::GOBLIN,
        m_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));

    let init_dist = sim
        .arena
        .actors
        .get(goblin_id)
        .unwrap()
        .coord
        .chebyshev_distance(p_coord);
    if init_dist > 1 {
        sim.step_menu_requested(ActionAst::Wait);

        let new_dist = sim
            .arena
            .actors
            .get(goblin_id)
            .unwrap()
            .coord
            .chebyshev_distance(p_coord);
        assert!(new_dist <= init_dist, "Monster should advance towards player along Dijkstra gradient: init {init_dist}, new {new_dist}");
    }
}

#[test]
fn test_floor_engraving_and_smudge() {
    // no pet: a monster that is not asleep wipes the dust under it each
    // turn (C monmove.c:734 dochug), and this seed's pet steps on the square
    // the hero leaves
    let mut sim = SimulationWorld::new_with_character(
        110,
        CharacterConfig {
            pettype: nethacked_data::PetType::None,
            ..Default::default()
        },
    );
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    let events = sim.step_player_action(ActionAst::Engrave {
        text: "Elbereth".into(),
        medium: EngravingMedium::Dust(1),
    });
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::EngravingAdded { text, .. } if text == "Elbereth")));
    assert!(sim.level.get_engraving(p_coord).is_some());

    let mut target_dir = None;
    for d in Direction::all_compass() {
        if let Some(nc) = p_coord.step(d) {
            if sim.level.is_passable(nc) && sim.actor_at(nc).is_none() {
                target_dir = Some(d);
                break;
            }
        }
    }
    let dir = target_dir.expect("Must find passable direction to step");
    let events = sim.step_player_action(ActionAst::Move(dir));

    // C maybe_smudge_engr: the step wears the dust it left by rnd(5)
    // (`wipe_engr_at`); the engine wears Dust(1) by whole steps, gone after two
    let worn = sim.level.get_engraving(p_coord).map(|e| e.medium);
    assert!(
        matches!(worn, None | Some(EngravingMedium::Dust(0))),
        "{worn:?}"
    );
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::EngravingDegraded { coord, .. } if *coord == p_coord)));
}

#[test]
fn test_elbereth_repels_monsters() {
    let mut sim = SimulationWorld::new_with_seed(111);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    sim.step_player_action(ActionAst::Engrave {
        text: "Elbereth".into(),
        medium: EngravingMedium::Burned,
    });

    let mut m_coord = None;
    for d in Direction::all_compass() {
        if let Some(c) = p_coord.step(d) {
            if sim.level.is_passable(c) && sim.actor_at(c).is_none() {
                m_coord = Some(c);
                break;
            }
        }
    }
    let adj_coord = m_coord.expect("Must find adjacent tile");
    let goblin_id = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::GOBLIN,
        adj_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));

    let initial_player_hp = sim.arena.actors.get(sim.player_id).unwrap().hp;
    sim.arena.actors[goblin_id].movement = 12;
    let events = sim.step_menu_requested(ActionAst::Wait);

    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().hp,
        initial_player_hp
    );
    // C distfleeck: the scared goblin flees and does not strike (T2)
    assert!(sim.arena.actors[goblin_id].is_fleeing, "{events:?}");
    let goblin_coord_after = sim.arena.actors.get(goblin_id).unwrap().coord;
    assert!(goblin_coord_after.chebyshev_distance(p_coord) >= 1);
}

#[test]
fn test_shop_and_shopkeeper_mechanics() {
    let mut sim = SimulationWorld::new_with_seed(42);
    assert!(
        !sim.unpaid_items.is_empty(),
        "World should have shop with unpaid items"
    );

    let sk_opt = sim
        .arena
        .actors
        .iter()
        .find(|(_, a)| a.name == "shopkeeper");
    assert!(sk_opt.is_some());
    let (sk_id, sk) = sk_opt.unwrap();
    assert_eq!(sk.alignment, Alignment::Neutral);

    let (unpaid_id, _base) = sim.unpaid_items[0];
    let item_coord = match sim.arena.items.get(unpaid_id).unwrap().location {
        ItemLocation::Floor(c) => c,
        _ => panic!("Item should be on floor"),
    };

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = item_coord;
    }
    let pickup_events = sim.step_player_action(ActionAst::PickUp);
    assert!(pickup_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("That will be"))));
    assert!(sim.is_unpaid(unpaid_id));

    sim.player_gold = 500;
    let initial_gold = sim.player_gold;
    let cost = sim.get_unpaid_cost(unpaid_id).unwrap();
    let pay_events = sim.step_player_action(ActionAst::Pay);
    assert!(pay_events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("You pay the shopkeeper"))
    ));
    assert!(!sim.is_unpaid(unpaid_id));
    assert_eq!(sim.player_gold, initial_gold - cost);

    if !sim.unpaid_items.is_empty() {
        let (item2_id, _) = sim.unpaid_items[0];
        let item2_coord = match sim.arena.items.get(item2_id).unwrap().location {
            ItemLocation::Floor(c) => c,
            _ => panic!("Second item should be on floor"),
        };
        if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
            p.coord = item2_coord;
        }
        sim.step_player_action(ActionAst::PickUp);
        assert!(sim.is_unpaid(item2_id));

        let shop_room = *sim
            .level
            .rooms
            .iter()
            .find(|r| r.room_type == RoomType::Shop)
            .unwrap();
        let shop_edge = Coord::new(shop_room.x1 + 1, shop_room.y1 + 1).unwrap();
        let outside_step = Coord::new(shop_room.x1, shop_room.y1 + 1).unwrap();
        sim.level.set_tile(outside_step, Tile::Corr);
        if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
            p.coord = shop_edge;
        }
        let move_events = sim.step_player_action(ActionAst::Move(Direction::West));
        assert!(move_events
            .iter()
            .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("Stop, thief!"))));
        let sk_after = sim.arena.actors.get(sk_id).unwrap();
        assert!(!sk_after.is_peaceful);
        assert_eq!(sk_after.alignment, Alignment::Neutral);
    }
}

#[test]
fn test_altar_prayer_and_sacrifice() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    sim.level.set_tile(
        p_coord,
        Tile::Altar {
            align: Alignment::Neutral,
        },
    );

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.hp = 5;
        p.alignment = Alignment::Neutral;
    }

    let pray_events = sim.step_player_action(ActionAst::Pray);
    assert!(pray_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("fully healed"))));
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().hp,
        sim.arena.actors.get(sim.player_id).unwrap().max_hp
    );

    sim.level.set_tile(
        p_coord,
        Tile::Altar {
            align: Alignment::Chaotic,
        },
    );
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.alignment = Alignment::Lawful;
    }

    let carried = sim.arena.items_carried_by(sim.player_id);
    assert!(!carried.is_empty());
    let sac_events = sim.step_player_action(ActionAst::Sacrifice(0));
    assert!(sac_events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("converts to Lawful"))
    ));
    assert_eq!(
        sim.level.get_tile(p_coord),
        &Tile::Altar {
            align: Alignment::Lawful
        }
    );
}

#[test]
fn test_multi_floor_persistence_with_items_and_amulet() {
    let mut sim = SimulationWorld::new_with_seed(777);
    let stairs_down_l1 = sim.level.stairs_down;

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = stairs_down_l1;
    }

    sim.step_player_action(ActionAst::Descend);
    assert_eq!(sim.depth, 2);

    let ruby = sim.arena.spawn_item(create_item_record(
        ItemKindId::SHORT_SWORD,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    ));
    let carried = sim.invent();
    let ruby_idx = carried.iter().position(|&id| id == ruby).unwrap();
    sim.step_player_action(ActionAst::Drop(ruby_idx));

    sim.step_player_action(ActionAst::Ascend);
    assert_eq!(sim.depth, 1);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    assert!(!sim.arena.items_at_floor(p_coord).contains(&ruby));

    sim.step_player_action(ActionAst::Descend);
    assert_eq!(sim.depth, 2);
    let l2_p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let floor_items = sim.arena.items_at_floor(l2_p_coord);
    // the goblin's orcish dagger lies there too: thrown at her on arrival,
    // it drops where it hit (mthrowu.c:789 drop_throw)
    let name = |&id: &nethacked_arena::ItemId| sim.arena.items.get(id).unwrap().name.clone();
    assert!(floor_items.iter().map(name).any(|n| n == "short sword"));

    for d in 3..=5 {
        let stairs_down = sim.level.stairs_down;
        if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
            p.coord = stairs_down;
        }
        sim.step_player_action(ActionAst::Descend);
        assert_eq!(sim.depth, d);
    }
    assert_eq!(sim.depth, 5);
    let has_amulet = sim
        .arena
        .items
        .values()
        .any(|it| it.name == "Amulet of Yendor");
    assert!(has_amulet);
}

#[test]
fn test_nutrition_decay_and_eating() {
    let mut sim = SimulationWorld::new_with_seed(1);
    assert_eq!(sim.player_nutrition, 900);

    for _ in 0..10 {
        sim.step_menu_requested(ActionAst::Wait);
    }
    assert!(sim.player_nutrition < 900);

    let carried = sim.arena.items_carried_by(sim.player_id);
    let ration_idx = carried
        .iter()
        .position(|&id| {
            sim.arena
                .items
                .get(id)
                .map(|it| it.name.contains("ration"))
                .unwrap_or(false)
        })
        .unwrap();

    let nut_before = sim.player_nutrition;
    let eat_events = sim.step_player_action(ActionAst::Eat(ration_idx));
    // C lesshungry: past 1500 nutrition the meal ends "finally".
    assert!(eat_events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text == "You're finally finished.")
    ));
    assert!(sim.player_nutrition > nut_before);

    let corpse = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "giant ant corpse".into(),
        class: ItemClass::Food,
        weight: 50,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: Some(nethacked_arena::CorpseSpecies::Vanilla("GIANT_ANT".into())),
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
    let carried2 = sim.invent();
    let corpse_idx = carried2.iter().position(|&id| id == corpse).unwrap();
    let eat_corpse_events = sim.step_player_action(ActionAst::Eat(corpse_idx));
    assert!(eat_corpse_events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("Poison Resistance"))
    ));
    assert!(sim.poison_resistance());
}

#[test]
fn test_magic_spellcasting_and_mana() {
    let config = CharacterConfig {
        name: "Merlin".into(),
        role: RoleId::Wizard,
        race: RaceId::Elf,
        gender: Gender::Male,
        alignment: Alignment::Chaotic,
        pettype: nethacked_data::PetType::None, // the seed's rolls without a pet
    };
    let mut sim = SimulationWorld::new_with_character(999, config);
    // C u_init newpw(): Wizard 4 + rnd(3), elf 2. Two casts follow.
    assert!((7..=9).contains(&sim.player_pw), "{}", sim.player_pw);
    (sim.player_pw, sim.player_max_pw) = (25, 25);
    assert_eq!(sim.known_spells[0].0, SpellKind::ForceBolt);

    let cast_events = sim.step_player_action(ActionAst::Cast {
        spell_index: 0,
        dir: Direction::East,
    });
    assert!(cast_events
        .iter()
        .any(|e| matches!(e, GameEvent::BeamPropagated { .. })));
    assert_eq!(sim.player_pw, 20);

    let spellbook = sim.arena.spawn_item(create_item_record(
        ItemKindId::SPE_HEALING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let carried = sim.arena.items_carried_by(sim.player_id);
    let book_idx = carried.iter().position(|&id| id == spellbook).unwrap();
    let read_events = sim.step_player_action(ActionAst::Read(book_idx));
    assert!(read_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.ends_with("to your repertoire, as 'b'."))));
    assert!(sim
        .known_spells
        .iter()
        .any(|(s, _)| *s == SpellKind::CureLightWounds));

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.hp = 5;
    }
    let heal_idx = sim
        .known_spells
        .iter()
        .position(|(s, _)| *s == SpellKind::CureLightWounds)
        .unwrap();
    let heal_events = sim.step_player_action(ActionAst::Cast {
        spell_index: heal_idx,
        dir: Direction::None,
    });
    assert!(heal_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("wounds close"))));
    // Healed up to the elf Wizard's C starting maximum, 10 + 1.
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().hp, 11);
    assert_eq!(sim.player_pw, 15);
}

#[test]
fn test_boulder_push_floor() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let b_coord = Coord::new_unchecked(11, 10);
    let dest_coord = Coord::new_unchecked(12, 10);

    sim.level.set_tile(p_coord, Tile::Room);
    sim.level.set_tile(b_coord, Tile::Room);
    sim.level.set_tile(dest_coord, Tile::Room);

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let boulder_id = sim.arena.spawn_item(create_item_record(
        ItemKindId::BOULDER,
        ItemLocation::Floor(b_coord),
        Buc::Uncursed,
    ));

    let events = sim.step_player_action(ActionAst::Move(Direction::East));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("You push the boulder"))
    ));
    assert_eq!(
        sim.arena.items.get(boulder_id).unwrap().location,
        ItemLocation::Floor(dest_coord)
    );
}

#[test]
fn test_boulder_push_pit_fill() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let b_coord = Coord::new_unchecked(11, 10);
    let pit_coord = Coord::new_unchecked(12, 10);

    sim.level.set_tile(p_coord, Tile::Room);
    sim.level.set_tile(b_coord, Tile::Room);
    sim.level.set_tile(pit_coord, Tile::Pit { filled: false });

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let boulder_id = sim.arena.spawn_item(create_item_record(
        ItemKindId::BOULDER,
        ItemLocation::Floor(b_coord),
        Buc::Uncursed,
    ));

    let events = sim.step_player_action(ActionAst::Move(Direction::East));
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("fills it"))));
    assert_eq!(sim.level.get_tile(pit_coord), &Tile::Pit { filled: true });
    assert!(
        sim.arena.items.get(boulder_id).is_none(),
        "Boulder must be consumed by filling pit"
    );
}

#[test]
fn test_boulder_push_blocked_by_wall() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let b_coord = Coord::new_unchecked(11, 10);
    let wall_coord = Coord::new_unchecked(12, 10);

    sim.level.set_tile(p_coord, Tile::Room);
    sim.level.set_tile(b_coord, Tile::Room);
    sim.level
        .set_tile(wall_coord, Tile::Wall { horizontal: false });

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let boulder_id = sim.arena.spawn_item(create_item_record(
        ItemKindId::BOULDER,
        ItemLocation::Floor(b_coord),
        Buc::Uncursed,
    ));

    let events = sim.step_player_action(ActionAst::Move(Direction::East));
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("won't budge"))));
    assert_eq!(
        sim.arena.items.get(boulder_id).unwrap().location,
        ItemLocation::Floor(b_coord)
    );
}

#[test]
fn test_branch_transition_sokoban() {
    use nethacked_types::BranchId;
    let mut sim = SimulationWorld::new_with_seed(42);

    // Place branch stairs to Sokoban
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    sim.level.set_tile(
        p_coord,
        Tile::BranchStairs {
            branch: BranchId::Sokoban,
            level: 1,
            up: false,
        },
    );

    let descend_events = sim.step_player_action(ActionAst::Descend);
    assert!(descend_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("Sokoban"))));
    assert_eq!(sim.current_branch, BranchId::Sokoban);
    assert_eq!(sim.depth, 1);

    // Check that Sokoban prize (Bag of Holding) and boulders exist
    let has_boh = sim
        .arena
        .items
        .values()
        .any(|it| it.name.contains("bag of holding"));
    assert!(has_boh, "Sokoban prize chamber must spawn Bag of Holding");

    let num_boulders = sim
        .arena
        .items
        .values()
        .filter(|it| it.name == "boulder")
        .count();
    assert!(
        num_boulders >= 4,
        "Sokoban level must spawn puzzle boulders"
    );

    // Ascend back to Dungeons of Doom
    let soko_p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    assert_eq!(
        sim.level.get_tile(soko_p_coord),
        &Tile::BranchStairs {
            branch: BranchId::DungeonsOfDoom,
            level: 4,
            up: true,
        }
    );

    let ascend_events = sim.step_player_action(ActionAst::Ascend);
    // C do.c goto_level: the passage is the only line of the stairs
    let climbed = GameEvent::LogMessage {
        text: "You climb up the stairs.".into(),
    };
    assert!(ascend_events.contains(&climbed));
    assert_eq!(sim.current_branch, BranchId::DungeonsOfDoom);
    assert_eq!(sim.depth, 4);
}

#[test]
fn test_companion_pet_displacement() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let pet_coord = Coord::new_unchecked(11, 10);

    sim.level.set_tile(p_coord, Tile::Room);
    sim.level.set_tile(pet_coord, Tile::Room);

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let pet_id = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::LITTLE_DOG,
        pet_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));
    assert!(sim.arena.actors.get(pet_id).unwrap().is_tame);

    let initial_player_hp = sim.arena.actors.get(sim.player_id).unwrap().hp;
    let initial_pet_hp = sim.arena.actors.get(pet_id).unwrap().hp;

    let events = sim.step_player_action(ActionAst::Move(Direction::East));

    // Must be displaced, not attacked
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text == "You swap places with your little dog.")
    ));
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().hp,
        initial_player_hp,
        "Displacement must be non-violent"
    );
    assert_eq!(
        sim.arena.actors.get(pet_id).unwrap().hp,
        initial_pet_hp,
        "Displacement must be non-violent"
    );

    // Coordinates swapped!
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().coord,
        pet_coord
    );
    assert_eq!(sim.arena.actors.get(pet_id).unwrap().coord, p_coord);
}

#[test]
fn test_companion_pet_attacks_hostile() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let pet_coord = Coord::new_unchecked(11, 10);
    let enemy_coord = Coord::new_unchecked(12, 10);

    sim.level.set_tile(p_coord, Tile::Room);
    sim.level.set_tile(pet_coord, Tile::Room);
    sim.level.set_tile(enemy_coord, Tile::Room);

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let _pet_id = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::LITTLE_DOG,
        pet_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));
    // a pet has its edog: dog_move moves no tame monster without one but a
    // minion (dogmove.c:1004-1006, "dog_move for non-pet?")
    sim.newedog(_pet_id);
    sim.initedog(_pet_id, true);
    let goblin_id = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::GOBLIN,
        enemy_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));

    // Deterministic setup: a pet's blow hits when find_mac(goblin) + m_lev
    // beats rnd(20) (mhitm.c:321, 441); find_mac reads the species' AC, 10
    // for a goblin, and its armor, not the record's `ac`: a dog of level 12
    // always hits.
    sim.arena.actors[_pet_id].level = 12;
    let goblin_initial_hp = sim.arena.actors.get(goblin_id).unwrap().hp;

    // Player waits, allowing monster turn to tick
    sim.arena.actors[_pet_id].movement = 12;
    let _events = sim.step_menu_requested(ActionAst::Wait);

    // Goblin should have taken combat damage from little dog; movemon ends
    // with dmonsfree (mon.c:1340), so a killed goblin is gone
    assert!(
        sim.arena
            .actors
            .get(goblin_id)
            .is_none_or(|g| g.hp < goblin_initial_hp || g.is_dead),
        "Pet must attack adjacent hostile monster"
    );
    // Player was not attacked by pet
    let p_after = sim.arena.actors.get(sim.player_id).unwrap();
    assert_eq!(p_after.hp, p_after.max_hp);
}

#[test]
fn test_companion_pet_buc_reluctance() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 15);
    let pet_coord = Coord::new_unchecked(10, 10);
    let cursed_tile = Coord::new_unchecked(10, 11);

    for y in 10..=15 {
        sim.level.set_tile(Coord::new_unchecked(10, y), Tile::Room);
    }

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let pet_id = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::LITTLE_DOG,
        pet_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));
    // a pet has its edog (dogmove.c:1004-1006)
    sim.newedog(pet_id);
    sim.initedog(pet_id, true);

    // Place cursed item directly in the path between pet and player
    let cursed_sword = sim.arena.spawn_item(create_item_record(
        ItemKindId::LONG_SWORD,
        ItemLocation::Floor(cursed_tile),
        Buc::Cursed,
    ));

    // The hero sees the corridor: it is lit
    let mut lit: Vec<Vec<bool>> = (0..nethacked_types::COLNO)
        .map(|x| {
            (0..nethacked_types::ROWNO)
                .map(|y| sim.level.lit_at(Coord::new_unchecked(x, y)))
                .collect()
        })
        .collect();
    for y in 10..=15 {
        lit[10][y] = true;
    }
    sim.level.lit = Some(lit);
    sim.vision_recalc();

    // Wait turn: pet desires to move towards player, but detects cursed item.
    // C dog_move eschews a cursed pile only while it has an uncursed square
    // to go to (dogmove.c:1237-1239, `uncursedcnt > 0`); in this corridor it
    // has none, so it steps onto the pile, reluctantly, and the hero who sees
    // it is told (dogmove.c:1298-1311). She has no memory of an object there
    // (the test puts the sword down unseen): "something".
    sim.rng = rand_chacha::ChaCha8Rng::seed_from_u64(3);
    sim.arena.actors[pet_id].movement = 12;
    let events = sim.step_menu_requested(ActionAst::Wait);
    let reluctant = |events: &[GameEvent]| {
        events.iter().any(|e| {
            matches!(e, GameEvent::LogMessage { text }
                if text == "Your little dog steps reluctantly onto something.")
        })
    };
    assert!(reluctant(&events), "{events:?}");
    assert_eq!(
        sim.arena.actors.get(pet_id).unwrap().coord,
        cursed_tile,
        "with no other way, the pet steps onto the cursed item"
    );

    // Cleanse/un-curse the item, and the pet starts again
    if let Some(it) = sim.arena.items.get_mut(cursed_sword) {
        it.buc = Buc::Uncursed;
    }
    sim.arena.actors[pet_id].coord = pet_coord;

    // Next turn: pet now willingly steps onto the uncursed item tile
    let events2 = sim.step_menu_requested(ActionAst::Wait);
    assert!(!reluctant(&events2), "{events2:?}");
    // M5a X2: the draws follow C's `fmon`, so this pet's speed credit buys it
    // two steps this turn: it crosses the tile instead of stopping on it.
    let at = sim.arena.actors.get(pet_id).unwrap().coord;
    assert!(
        at.x == cursed_tile.x && (cursed_tile.y..p_coord.y).contains(&at.y),
        "Pet must willingly step onto uncursed floor tile, not stay at {at:?}"
    );
}

#[test]
fn test_companion_pet_feeding_and_growth() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let hero = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let at = Coord::new_unchecked(hero.x + 1, hero.y);
    sim.level.set_tile(at, Tile::Room);
    let pet_id = sim.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::LITTLE_DOG,
        at,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));
    // a pet, as tamedog makes one: tame, peaceful, with its edog
    sim.newedog(pet_id);
    sim.initedog(pet_id, true);

    // Little dog starts at level 2; seeded 2d8 samples 13 HP.
    assert_eq!(sim.arena.actors.get(pet_id).unwrap().name, "little dog");
    assert_eq!(sim.arena.actors.get(pet_id).unwrap().max_hp, 13);

    // Food makes it tamer, never bigger: C dog_eat (dogmove.c) gives no level
    let tame = sim.arena.actors[pet_id].tameness;
    let events1 = sim.feed_companion_pet(pet_id, 100);
    let grows =
        |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text.contains("grows"));
    assert!(!events1.iter().any(grows), "{events1:?}");
    let pet = sim.arena.actors.get(pet_id).unwrap();
    assert_eq!((pet.name.as_str(), pet.level), ("little dog", 2));
    assert_eq!(pet.tameness, tame + 1);

    // A pet grows by grow_up: each wraith corpse it eats is a level (mon.c
    // m_consume_obj, makemon.c grow_up); at the dog's level 4 it grows into
    // a dog, at the large dog's 6 into a large dog (little_to_big)
    let mut said = Vec::new();
    for _ in 0..4 {
        let at = sim.arena.actors[pet_id].coord;
        let corpse = sim
            .ruleset
            .create_corpse_record("wraith", ItemLocation::Floor(at));
        let corpse = sim.arena.spawn_item(corpse.unwrap());
        let mut events = Vec::new();
        assert_eq!(sim.dog_eat(pet_id, corpse, at, false, true, &mut events), 1);
        said.extend(events);
    }
    let lines: Vec<_> = said
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        lines.contains(&"Your little dog grows up into a dog."),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"Your dog grows up into a large dog."),
        "{lines:?}"
    );
    let pet = sim.arena.actors.get(pet_id).unwrap();
    assert_eq!(pet.level, 6);
    let def = sim.ruleset.monster_for_actor(pet).and_then(|d| d.id);
    assert_eq!(def, Some(MonsterSpeciesId::LARGE_DOG));
}

#[test]
fn test_scroll_of_enchant_weapon() {
    // Blessed amount is rnd(3) at +0 (read.c:1667). Isolate the
    // known draw from level generation's HP sampling and other setup draws.
    use rand::{Rng, SeedableRng};
    let mut sim = SimulationWorld::new_with_seed(3);
    sim.rng = (0..32)
        .map(rand_chacha::ChaCha8Rng::seed_from_u64)
        .find(|rng| rng.clone().random_range(1..=3u32) == 2)
        .expect("a seeded fixture for rnd(3) = 2");

    let sword = sim.arena.spawn_item(create_item_record(
        ItemKindId::LONG_SWORD,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    sim.set_uwep(Some(sword));
    assert_eq!(sim.arena.items.get(sword).unwrap().enchantment, 0);

    let scroll = sim.arena.spawn_item(create_item_record(
        ItemKindId::SCR_ENCHANT_WEAPON,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    ));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let scroll_idx = carried.iter().position(|&id| id == scroll).unwrap();

    let events = sim.step_player_action(ActionAst::Read(scroll_idx));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.starts_with("Your long sword glow"))
    ));
    assert_eq!(sim.arena.items.get(sword).unwrap().enchantment, 2);
}

/// Takes off and destroys the starting kit's armor (a Valkyrie's small
/// shield), so the test's own armor is the only one.
fn strip_kit_armor(sim: &mut SimulationWorld) {
    for id in sim.arena.items_carried_by(sim.player_id) {
        if sim.arena.items[id].class == ItemClass::Armor {
            sim.arena.destroy_item(id);
        }
    }
    sim.setworn(None, nethacked_sim::WornMask::W_ARMOR);
    sim.recompute_hero_ac();
}

#[test]
fn test_scroll_of_enchant_armor() {
    // Uncursed +0 leather armor gains rnd(3) (read.c:1115).
    let mut sim = SimulationWorld::new_with_seed(5);
    strip_kit_armor(&mut sim);
    sim.arena.spawn_item(create_item_record(
        ItemKindId::LEATHER_ARMOR,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));

    let scroll = sim.arena.spawn_item(create_item_record(
        ItemKindId::SCR_ENCHANT_ARMOR,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let scroll_idx = carried.iter().position(|&id| id == scroll).unwrap();

    let events = sim.step_player_action(ActionAst::Read(scroll_idx));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("glows silver for a "))
    ));
    let enchanted_armor = sim
        .arena
        .items_carried_by(sim.player_id)
        .into_iter()
        .filter_map(|id| sim.arena.items.get(id))
        .find(|it| it.class == ItemClass::Armor)
        .unwrap();
    assert!((1..=3).contains(&enchanted_armor.enchantment));
}

#[test]
fn enchant_at_safe_limit_never_evaporates() {
    for seed in 0..20u64 {
        // Weapon +5 with an uncursed scroll: amount 1, no evaporation (wield.c:999).
        let mut sim = SimulationWorld::new_with_seed(seed);
        let sword = sim.arena.spawn_item(create_item_record(
            ItemKindId::LONG_SWORD,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Uncursed,
        ));
        sim.arena.items.get_mut(sword).unwrap().enchantment = 5;
        sim.set_uwep(Some(sword));
        let scroll = sim.arena.spawn_item(create_item_record(
            ItemKindId::SCR_ENCHANT_WEAPON,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Uncursed,
        ));
        let idx = sim
            .arena
            .items_carried_by(sim.player_id)
            .iter()
            .position(|&id| id == scroll)
            .unwrap();
        sim.step_player_action(ActionAst::Read(idx));
        assert_eq!(sim.arena.items.get(sword).unwrap().enchantment, 6);

        // Cursed leather armor +3 with an uncursed scroll: s = 0 + 1 (non-magic)
        // -> rnd(1) = 1, no evaporation (read.c:1179), armor becomes uncursed.
        let mut sim = SimulationWorld::new_with_seed(seed);
        strip_kit_armor(&mut sim);
        let mut armor_rec = create_item_record(
            ItemKindId::LEATHER_ARMOR,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Cursed,
        );
        armor_rec.enchantment = 3;
        let armor_id = sim.arena.spawn_item(armor_rec);
        let scroll = sim.arena.spawn_item(create_item_record(
            ItemKindId::SCR_ENCHANT_ARMOR,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Uncursed,
        ));
        let idx = sim
            .arena
            .items_carried_by(sim.player_id)
            .iter()
            .position(|&id| id == scroll)
            .unwrap();
        sim.step_player_action(ActionAst::Read(idx));
        let armor = sim.arena.items.get(armor_id).unwrap();
        assert_eq!(armor.enchantment, 4);
        assert_eq!(armor.buc, Buc::Uncursed);
    }
}

#[test]
fn test_alchemy_potion_mixing() {
    let mut sim = SimulationWorld::new_with_seed(42);

    let pot_heal = sim.arena.spawn_item(create_item_record(
        ItemKindId::POT_HEALING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let pot_speed = sim.arena.spawn_item(create_item_record(
        ItemKindId::POT_SPEED,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let heal_idx = carried.iter().position(|&id| id == pot_heal).unwrap();
    let speed_idx = carried.iter().position(|&id| id == pot_speed).unwrap();

    let events = sim.handle_dip_potion(speed_idx, heal_idx);
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.starts_with("The mixture looks "))
    ));
    assert_eq!(
        sim.arena.items.get(pot_heal).unwrap().name,
        "potion of extra healing"
    );
    assert!(
        sim.arena.items.get(pot_speed).is_none(),
        "Reagent potion must be consumed"
    );
}

#[test]
fn test_drawbridge_lowering_and_crossing() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let bridge_coord = p_coord.step(Direction::East).unwrap();

    // Set closed drawbridge to East
    sim.level
        .set_tile(bridge_coord, Tile::Drawbridge { open: false });

    // Step East -> lowers the drawbridge
    let events = sim.step_player_action(ActionAst::Move(Direction::East));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("lower the drawbridge"))
    ));
    assert_eq!(
        sim.level.get_tile(bridge_coord),
        &Tile::Drawbridge { open: true }
    );

    // Step East again -> crosses over the lowered drawbridge
    let events2 = sim.step_player_action(ActionAst::Move(Direction::East));
    assert!(events2
        .iter()
        .any(|e| matches!(e, GameEvent::ActorMoved { to, .. } if *to == bridge_coord)));
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().coord,
        bridge_coord
    );
}

#[test]
fn test_astral_plane_ascension_victory() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let player_align = sim.arena.actors.get(sim.player_id).unwrap().alignment;

    // Place co-aligned High Altar under player
    sim.level.set_tile(
        p_coord,
        Tile::HighAltar {
            align: player_align,
        },
    );

    // Spawn Amulet of Yendor in player inventory
    let amulet = sim.arena.spawn_item(create_item_record(
        ItemKindId::AMULET_OF_YENDOR,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    ));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let amulet_idx = carried.iter().position(|&id| id == amulet).unwrap();

    // Sacrifice Amulet on High Altar -> triggers Ascension & Victory!
    let events = sim.step_player_action(ActionAst::Sacrifice(amulet_idx));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("ascend to immortality"))
    ));
    assert!(events.iter().any(|e| matches!(e, GameEvent::Victory)));
}

#[test]
fn test_astral_plane_ascension_cross_aligned_rejected() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let cross_align = Alignment::Chaotic; // Player is Neutral

    // Place cross-aligned High Altar under player
    sim.level
        .set_tile(p_coord, Tile::HighAltar { align: cross_align });

    let amulet = sim.arena.spawn_item(create_item_record(
        ItemKindId::AMULET_OF_YENDOR,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    ));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let amulet_idx = carried.iter().position(|&id| id == amulet).unwrap();

    let hp_before = sim.arena.actors.get(sim.player_id).unwrap().hp;
    let events = sim.step_player_action(ActionAst::Sacrifice(amulet_idx));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("Offering rejected!"))
    ));
    assert!(!events.iter().any(|e| matches!(e, GameEvent::Victory)));
    assert!(sim.arena.actors.get(sim.player_id).unwrap().hp < hp_before);
}

#[test]
fn test_prayer_timeout_and_divine_smite() {
    let mut sim = SimulationWorld::new_with_seed(42);

    // Initial safe prayer
    let events1 = sim.step_player_action(ActionAst::Pray);
    assert!(!events1
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("pray too soon"))));
    assert_eq!(sim.divine_state.prayer_timeout, 299); // 300 - 1 turn step

    // Praying again immediately -> triggers smite!
    let hp_before = sim.arena.actors.get(sim.player_id).unwrap().hp;
    let events2 = sim.step_player_action(ActionAst::Pray);
    assert!(events2
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("pray too soon"))));
    assert!(sim.arena.actors.get(sim.player_id).unwrap().hp < hp_before);
}

#[test]
fn test_altar_sacrifice_and_divine_crowning() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let player_align = sim.arena.actors.get(sim.player_id).unwrap().alignment;

    sim.level.set_tile(
        p_coord,
        Tile::Altar {
            align: player_align,
        },
    );
    sim.divine_state.favor = 14;

    let corpse = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "goblin corpse".into(),
        class: ItemClass::Food,
        weight: 50,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let carried = sim.arena.items_carried_by(sim.player_id);
    let corpse_idx = carried.iter().position(|&id| id == corpse).unwrap();

    let events = sim.step_player_action(ActionAst::Sacrifice(corpse_idx));
    // C bestow_artifact: at_your_feet, dropy
    assert!(events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text == "A long sword named Excalibur appears at your feet!")));
    let floor = sim.arena.items_at_floor(p_coord);
    assert!(floor
        .iter()
        .any(|id| sim.arena.items[*id].name == "Excalibur"));
}

#[test]
fn test_altar_holy_water_consecration() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let player_align = sim.arena.actors.get(sim.player_id).unwrap().alignment;

    sim.level.set_tile(
        p_coord,
        Tile::Altar {
            align: player_align,
        },
    );
    sim.divine_state.favor = 8;

    let water = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "potion of water".into(),
        class: ItemClass::Potion,
        weight: 20,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let events = sim.step_player_action(ActionAst::Pray);
    assert!(events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("consecrates your water into Holy Water"))));
    assert_eq!(sim.arena.items.get(water).unwrap().buc, Buc::Blessed);
}

#[test]
fn test_wand_of_wishing_spawns_item() {
    let mut sim = SimulationWorld::new_with_seed(42);

    let wand_id = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "wand of wishing".into(),
        class: ItemClass::Wand,
        weight: 7,
        buc: Buc::Blessed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 3,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let events = sim.step_player_action(ActionAst::Wish(
        "blessed +2 silver dragon scale mail".into(),
    ));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("silver dragon scale mail"))
    ));

    // Verify charge depleted
    let wand = sim.arena.items.get(wand_id).unwrap();
    assert_eq!(wand.enchantment, 2);

    // Verify the hero holds it
    let mut pack = sim.invent().into_iter();
    let spawned = pack.find(|&id| sim.arena.items[id].name == "silver dragon scale mail");
    assert!(spawned.is_some());
    let item = sim.arena.items.get(spawned.unwrap()).unwrap();
    assert_eq!(item.buc, Buc::Blessed);
    assert_eq!(item.enchantment, 2);
}

#[test]
fn test_wand_of_striking_destroys_drawbridge() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let bridge_coord = Coord::new_unchecked(12, 10);

    sim.level.set_tile(p_coord, Tile::Room);
    sim.level.set_tile(Coord::new_unchecked(11, 10), Tile::Room);
    sim.level
        .set_tile(bridge_coord, Tile::Drawbridge { open: false });

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let _wand = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "wand of striking".into(),
        class: ItemClass::Wand,
        weight: 7,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 5,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let events = sim.step_player_action(ActionAst::ZapWand {
        dir: Direction::East,
        energy: 5,
    });
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("shatters the drawbridge"))
    ));
    assert_eq!(*sim.level.get_tile(bridge_coord), Tile::Moat);
}

#[test]
fn test_wand_of_cold_freezes_pool() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let pool_coord = Coord::new_unchecked(12, 10);

    sim.level.set_tile(p_coord, Tile::Room);
    sim.level.set_tile(Coord::new_unchecked(11, 10), Tile::Room);
    sim.level.set_tile(pool_coord, Tile::Pool { frozen: false });

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let _wand = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "wand of cold".into(),
        class: ItemClass::Wand,
        weight: 7,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 4,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let events = sim.step_player_action(ActionAst::ZapWand {
        dir: Direction::East,
        energy: 5,
    });
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("solid ice"))));
    assert_eq!(*sim.level.get_tile(pool_coord), Tile::Pool { frozen: true });
}

#[test]
fn test_scroll_of_charging_and_explosion() {
    let mut sim = SimulationWorld::new_with_seed(42);

    let wand = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "wand of striking".into(),
        class: ItemClass::Wand,
        weight: 7,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 2,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let scroll = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "scroll of charging".into(),
        class: ItemClass::Scroll,
        weight: 5,
        buc: Buc::Blessed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let carried = sim.arena.items_carried_by(sim.player_id);
    let s_idx = carried.iter().position(|&id| id == scroll).unwrap();

    // First recharge never explodes (read.c:737). Blessed directional wand:
    // spe = max(2 + 1, rn1(5, 4)) lies in 4..=8; the count is in `recharged`.
    let events = sim.step_player_action(ActionAst::Read(s_idx));
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains(" wand glows "))));
    let w_after = sim.arena.items.get(wand).unwrap();
    assert!((4..=8).contains(&w_after.enchantment));
    assert_eq!(w_after.recharged, 1);
    assert_eq!(w_after.erosion, 0);

    // A wand recharged 7 times always explodes (n^3 = 343 > any rn2(343)).
    if let Some(w) = sim.arena.items.get_mut(wand) {
        w.recharged = 7;
    }
    let scroll2 = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "scroll of charging".into(),
        class: ItemClass::Scroll,
        weight: 5,
        buc: Buc::Blessed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
    let carried2 = sim.arena.items_carried_by(sim.player_id);
    let s2_idx = carried2.iter().position(|&id| id == scroll2).unwrap();

    let explode_events = sim.step_player_action(ActionAst::Read(s2_idx));
    assert!(explode_events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.ends_with(" vibrates violently and explodes!"))));
    assert!(sim.arena.items.get(wand).is_none());
}

#[test]
fn test_wand_recharge_explosion_damage_is_d_n_k() {
    // read.c:763,2420-2445: dmg = d(max(2, spe + rnd(8)), 6) for a wand of striking.
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..60u64 {
        let mut sim = SimulationWorld::new_with_seed(seed);
        sim.arena.actors.get_mut(sim.player_id).unwrap().hp = 1000;
        let mut wand = create_item_record(
            ItemKindId::WAN_STRIKING,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Uncursed,
        );
        wand.enchantment = 2;
        wand.recharged = 7;
        let wid = sim.arena.spawn_item(wand);
        let scroll = sim.arena.spawn_item(ItemRecord {
            link: 0,
            definition: None,
            saved_monster_traits: None,
            artifact_id: None,
            name: "scroll of charging".into(),
            class: ItemClass::Scroll,
            weight: 5,
            buc: Buc::Blessed,
            is_container: false,
            is_bag_of_holding: false,
            enchantment: 0,
            erosion: 0,
            proofed: false,
            location: ItemLocation::CarriedBy(sim.player_id),
            corpse_no_revive: false,
            corpse_species: None,
            is_ice_box: false,
            corpse_race: None,
            corpse_age: 0,
            rot_threshold: 50,
            recharged: 0,
            quantity: 1,
            poisoned: false,
            locked: false,
            trapped: false,
            trap_known: false,
            obj: Default::default(),
        });
        let idx = sim
            .arena
            .items_carried_by(sim.player_id)
            .iter()
            .position(|&id| id == scroll)
            .unwrap();
        sim.step_player_action(ActionAst::Read(idx));
        assert!(sim.arena.items.get(wid).is_none());
        let lost = 1000 - sim.arena.actors.get(sim.player_id).unwrap().hp;
        // n in 3..=10 dice of d6.
        assert!((3..=60).contains(&lost), "lost {lost}");
        seen.insert(lost);
    }
    assert!(seen.len() > 5, "damage must vary, got {seen:?}");
}

#[test]
fn test_artifact_combat_bonus_and_vorpal_blade() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let mon_coord = Coord::new_unchecked(11, 10);

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let monster_id = sim.arena.spawn_actor(nethacked_arena::ActorRecord {
        sex: None,
        species: None,
        name: "vampire".into(),
        coord: mon_coord,
        hp: 50,
        max_hp: 50,
        // C to-hit: tmp = 1 + AC 14 + lvl 1 + Excalibur +5 = 21 > any d20.
        ac: 14,
        level: 8,
        speed: 12,
        movement: 0,
        alignment: Alignment::Chaotic,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });

    let excalibur = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: Some("ART_EXCALIBUR".into()),
        name: "Excalibur".into(),
        class: ItemClass::Weapon,
        weight: 30,
        buc: Buc::Blessed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 5,
        erosion: 0,
        proofed: true,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
    sim.set_uwep(Some(excalibur));
    // `find_mac` reads the vampire's own armor class: move the sum to AC 14 (F1)
    let own = sim.find_mac(monster_id);
    sim.progress.uhitinc += 14 - own;

    let events = sim.step_player_action(ActionAst::MeleeAttack(mon_coord));
    // Vampire is undead -> Excalibur deals +10 bonus damage!
    assert!(events.iter().any(|e| matches!(e, GameEvent::AttackLanded { attacker, target, damage, .. } if *attacker == sim.player_id && *target == monster_id && *damage >= 16)));
}

#[test]
fn test_ukrainian_i18n_simulation_logging() {
    let mut sim = SimulationWorld::new_with_seed(0);
    sim.set_locale(nethacked_types::Locale::Uk);
    assert_eq!(sim.get_locale(), nethacked_types::Locale::Uk);

    let p_coord = Coord::new_unchecked(10, 10);
    let mon_coord = Coord::new_unchecked(11, 10);
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    let _mon = sim.arena.spawn_actor(nethacked_arena::ActorRecord {
        sex: None,
        species: None,
        name: "гоблін".into(),
        coord: mon_coord,
        hp: 30,
        max_hp: 30,
        ac: 10,
        level: 1,
        speed: 12,
        movement: 0,
        alignment: Alignment::Chaotic,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });

    let combat_events = sim.step_player_action(ActionAst::MeleeAttack(mon_coord));
    assert!(combat_events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("влучає") || text.contains("промахується"))));

    // Test wishing in Ukrainian
    let _wand_id = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "wand of wishing".into(),
        class: ItemClass::Wand,
        weight: 7,
        buc: Buc::Blessed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 3,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let wish_events = sim.step_player_action(ActionAst::Wish(
        "blessed +2 silver dragon scale mail".into(),
    ));
    assert!(wish_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("загадати предмет"))));
}

#[test]
fn test_monster_dragon_breath_and_reflection() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let dragon_coord = Coord::new_unchecked(13, 10); // 3 tiles East
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }
    sim.hero_props.get_mut(Prop::Reflecting).extrinsic = WornMask::W_AMUL.bits(); // Player has reflection!

    // Ensure floor tiles are clear room tiles: a corridor, in which the
    // dragon that keeps its distance stays lined up (m_balks_at_approaching, T2)
    for x in 9..=17 {
        for y in 9..=11 {
            let tile = if y == 10 { Tile::Room } else { Tile::Stone };
            sim.level.set_tile(Coord::new_unchecked(x, y), tile);
        }
    }

    let dragon = nethacked_data::create_monster_record(
        nethacked_data::MonsterSpeciesId::RED_DRAGON,
        dragon_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    );
    let dragon_id = sim.arena.spawn_actor(dragon);
    let dragon_hp = sim.arena.actors.get(dragon_id).unwrap().hp;
    let hero_hp = sim.arena.actors.get(sim.player_id).unwrap().hp;

    // C breamm (mthrowu.c:1117) breathes on `rn2(3)` and zap_hit decides whether
    // the ray hits: wait (keeping the dragon 3 tiles away) until it is reflected.
    let mut reflected = false;
    for _ in 0..30 {
        sim.arena.actors.get_mut(dragon_id).unwrap().coord = dragon_coord;
        let events = sim.step_menu_requested(ActionAst::Wait);
        if events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text == "But it reflects from your medallion!")) {
            reflected = true;
            break;
        }
    }
    assert!(
        reflected,
        "the red dragon breathed and the hero reflected it"
    );

    // Reflection protects the hero; the bounced fire does not hurt the red
    // dragon (C MR_FIRE, monsters.h red dragon), and the dragon never melees at range.
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().hp, hero_hp);
    assert_eq!(sim.arena.actors.get(dragon_id).unwrap().hp, dragon_hp);
}

#[test]
fn test_monster_medusa_petrification_gaze() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let medusa_coord = Coord::new_unchecked(12, 10);
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }
    sim.hero_props.get_mut(Prop::Reflecting).extrinsic = WornMask::W_AMUL.bits(); // Reflection reflects gaze back!

    for x in 10..=12 {
        sim.level.set_tile(Coord::new_unchecked(x, 10), Tile::Room);
    }

    let medusa = nethacked_data::create_monster_record(
        nethacked_data::MonsterSpeciesId::MEDUSA,
        medusa_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    );
    let medusa_id = sim.arena.spawn_actor(medusa);

    sim.arena.actors[medusa_id].movement = 12;
    let events = sim.step_menu_requested(ActionAst::Wait);
    assert!(events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("gaze is reflected") || text.contains("погляд"))));

    // Medusa petrified herself and died: she is gone from the level
    let medusa_after = sim.arena.actors.get(medusa_id);
    assert!(medusa_after.is_none_or(|m| m.is_dead));
}

// C: monmove.c:894-905 dochug's castmu(mtmp, a, FALSE, FALSE) casts one
// undirected spell (mcastu.c:157-164); the master lich's are its wizard list's
// MCF_INDIRECT ones, and CURSE_ITEMS is not among them (mcastu.c:46). An
// undirected cast that summons is nasty's (wizard.c, Y1's stub); none curses.
#[test]
fn test_monster_lich_summon_and_curse() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = Coord::new_unchecked(10, 10);
    let lich_coord = Coord::new_unchecked(12, 10);
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = p_coord;
    }

    for x in 10..=12 {
        sim.level.set_tile(Coord::new_unchecked(x, 10), Tile::Room);
    }

    let potion = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "potion of healing".into(),
        class: ItemClass::Potion,
        weight: 20,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let lich = nethacked_data::create_monster_record(
        nethacked_data::MonsterSpeciesId::MASTER_LICH,
        lich_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    );
    let lich_id = sim.arena.spawn_actor(lich);
    let magc = sim
        .ruleset
        .monster_for_actor(&sim.arena.actors[lich_id])
        .unwrap()
        .attacks[1];
    assert_eq!(magc.at, nethacked_types::AttackType::Magic);
    let mut cast = 0;
    for _ in 0..40 {
        sim.arena.actors[lich_id].mspec_used = 0;
        let mut events = Vec::new();
        cast += sim.castmu(lich_id, &magc, false, false, &mut events).0;
        let said = |t: &str| {
            events
                .iter()
                .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains(t)))
        };
        assert!(!said("You feel as if you need some help."));
    }
    assert!(cast > 0, "the lich casts an undirected spell");
    assert_eq!(sim.arena.items.get(potion).unwrap().buc, Buc::Uncursed);
}

#[test]
fn test_bones_file_generation_and_ghost_encounter() {
    let mut sim1 = SimulationWorld::new_with_seed(42);
    sim1.depth = 3;
    let death_coord = Coord::new_unchecked(15, 12);
    if let Some(p) = sim1.arena.actors.get_mut(sim1.player_id) {
        p.name = "Conan".into();
        p.coord = death_coord;
        p.level = 5;
        p.max_hp = 45;
        p.hp = 0;
        p.is_dead = true;
    }

    let _sword = sim1.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "long sword".into(),
        class: ItemClass::Weapon,
        weight: 30,
        buc: Buc::Blessed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 2,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim1.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    // Save bones on death
    let bones = sim1
        .save_bones("hill orc")
        .expect("Bones should be valid on depth 3");
    assert_eq!(bones.hero_name, "Conan");
    assert_eq!(bones.depth, 3);
    assert_eq!(bones.death_coord, death_coord);
    assert!(!bones.items.is_empty());
    // Odds are covered by test_bones_curse_ratio_over_seeded_deaths. For any roll, the sword
    // (blessed originally) is either cursed or keeps its BUC, and the always-cursed items are cursed.
    assert!(bones
        .items
        .iter()
        .filter(|item| item.name == "long sword")
        .all(|item| matches!(item.buc, Buc::Cursed | Buc::Blessed)));
    assert!(bones
        .items
        .iter()
        .filter(|item| item.name == "Amulet of Yendor")
        .all(|item| item.buc == Buc::Cursed));
    assert!(bones.items.iter().any(|item| item.name == "long sword"));

    let sword_buc = bones
        .items
        .iter()
        .find(|item| item.name == "long sword")
        .unwrap()
        .buc;

    // New run enters depth 3
    let mut sim2 = SimulationWorld::new_with_seed(100);
    sim2.depth = 3;
    sim2.bones_storage.push(bones);

    // Clear floor around death coord
    sim2.level.set_tile(death_coord, Tile::Room);
    for n in death_coord.neighbors() {
        sim2.level.set_tile(n, Tile::Room);
    }

    let events = sim2.check_and_load_bones();
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("ghost of Conan"))));

    // Ghost actor spawned
    let ghost_id = sim2
        .actor_at(death_coord)
        .expect("Ghost should occupy death location");
    let ghost = sim2.arena.actors.get(ghost_id).unwrap();
    assert_eq!(ghost.name, "ghost of Conan");
    assert_eq!(ghost.mon.mgivenname.as_deref(), Some("Conan"));
    assert_eq!(ghost.hp, 45);

    // Items scattered on floor keep their bones BUC
    let floor_items = sim2.arena.items_at_floor(death_coord);
    let floor_items_neighbor: Vec<_> = death_coord
        .neighbors()
        .into_iter()
        .flat_map(|c| sim2.arena.items_at_floor(c))
        .collect();
    let all_bones_items: Vec<_> = floor_items
        .into_iter()
        .chain(floor_items_neighbor)
        .collect();
    assert!(all_bones_items.iter().any(|&it_id| sim2
        .arena
        .items
        .get(it_id)
        .map(|it| it.buc == sword_buc && it.name == "long sword")
        .unwrap_or(false)));

    // Bones consumed
    assert!(sim2.bones_storage.is_empty());
}

#[test]
fn test_potion_dilution_and_water_transformation() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let potion = sim.arena.spawn_item(create_item_record(
        ItemKindId::POT_EXTRA_HEALING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == potion).unwrap();

    // Dilute Extra Healing -> Healing
    let events1 = sim.step_player_action(ActionAst::Dip {
        item_index: idx,
        into_water: WaterType::Plain,
    });
    assert!(events1.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.ends_with(" potion dilutes."))
    ));
    assert_eq!(
        sim.arena.items.get(potion).unwrap().name,
        "potion of healing"
    );

    // Dilute Healing -> Water
    let events2 = sim.step_player_action(ActionAst::Dip {
        item_index: idx,
        into_water: WaterType::Plain,
    });
    assert!(events2
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.ends_with(" dilutes."))));
    assert_eq!(sim.arena.items.get(potion).unwrap().name, "potion of water");

    // Dip Water into Holy Water -> Holy Water (Blessed)
    let _events3 = sim.step_player_action(ActionAst::Dip {
        item_index: idx,
        into_water: WaterType::Holy,
    });
    // C's otyp stays POT_WATER
    assert_eq!(sim.arena.items.get(potion).unwrap().name, "potion of water");
    assert_eq!(sim.arena.items.get(potion).unwrap().buc, Buc::Blessed);
}

#[test]
fn test_magic_lamp_rub_djinni_and_wishing() {
    let mut sim = SimulationWorld::new_with_seed(2);
    sim.rng = rand_chacha::ChaCha8Rng::seed_from_u64(2); // a djinni who grants a wish
    let lamp = sim.arena.spawn_item(create_item_record(
        ItemKindId::MAGIC_LAMP,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    ));

    let carried = sim.invent();
    let idx = carried.iter().position(|&id| id == lamp).unwrap();

    // Rub blessed magic lamp until the djinni comes -> wish, transforms into oil lamp
    sim.arena.items[lamp].enchantment = 1;
    let says = |events: &[GameEvent], part: &str| {
        let has =
            |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text.contains(part));
        events.iter().any(has)
    };
    let mut events = Vec::new();
    while !says(&events, "djinni") {
        events = sim.step_player_action(ActionAst::Rub(idx));
    }
    assert!(says(&events, "one wish") && says(&events, "You may wish"));
    sim.step_player_action(ActionAst::Answer(Reply::Text("nothing".into())));
    assert_eq!(sim.arena.items.get(lamp).unwrap().name, "oil lamp");

    // Rub oil lamp -> just smoke
    let events_smoke = sim.step_player_action(ActionAst::Rub(idx));
    assert!(events_smoke
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("smoke"))));

    // Rub cursed magic lamps -> most of their djinn are hostile
    let mut events = Vec::new();
    while !says(&events, "You disturbed me, fool!") {
        let cursed_lamp = sim.arena.spawn_item(create_item_record(
            ItemKindId::MAGIC_LAMP,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Cursed,
        ));
        sim.arena.items[cursed_lamp].enchantment = 1;
        let carried = sim.invent();
        let idx = carried.iter().position(|&id| id == cursed_lamp).unwrap();
        while !says(&events, "djinni") {
            events = sim.step_player_action(ActionAst::Rub(idx));
        }
        if !says(&events, "You disturbed me, fool!") {
            sim.step_player_action(ActionAst::Answer(Reply::Text("nothing".into())));
            events.clear();
        }
    }
    let mut actors = sim.arena.actors.values();
    assert!(actors.any(|a| a.name == "djinni" && !a.is_peaceful));
}

#[test]
fn test_shopkeeper_price_identification() {
    let mut sim = SimulationWorld::new_with_seed(42);
    // Ensure shopkeeper exists
    let sk = nethacked_data::create_monster_record(
        nethacked_data::MonsterSpeciesId::GOBLIN,
        Coord::new_unchecked(5, 5),
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    );
    let mut sk = sk;
    sk.name = "shopkeeper".into();
    sim.arena.spawn_actor(sk);

    let sword = sim.arena.spawn_item(create_item_record(
        ItemKindId::LONG_SWORD,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == sword).unwrap();

    let events = sim.step_player_action(ActionAst::PriceCheck(idx));
    assert!(events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("shopkeeper appraises your long sword"))));
}

#[test]
fn test_shop_buy_price_c_get_cost() {
    // Default CHA 10 (x4/3, shk.c:2963); a level-1 Tourist adds the x4/3 tourist surcharge
    // (shk.c:2949); a dunce cap adds it only when worn (shk.c:2947 `uarmh`), not when carried.
    let mut sim = SimulationWorld::new_with_seed(42);
    let item = sim.arena.spawn_item(create_item_record(
        ItemKindId::LONG_SWORD,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Cursed,
    ));
    sim.unpaid_items.push((item, 300));
    assert_eq!(sim.get_unpaid_cost(item), Some(400)); // BUC does not matter
    let cap = sim.arena.spawn_item(create_item_record(
        ItemKindId::DUNCE_CAP,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    assert_eq!(sim.get_unpaid_cost(item), Some(400)); // carried, not worn
    sim.setworn(
        Some(cap),
        nethacked_sim::worn::armor_mask(nethacked_core::ac::ArmorSlot::Helmet),
    );
    assert_eq!(sim.get_unpaid_cost(item), Some(533)); // 300*16/9 = 533.3

    let config = CharacterConfig {
        role: RoleId::Tourist,
        ..CharacterConfig::default()
    };
    let mut tourist = SimulationWorld::new_with_character(42, config);
    let item = tourist.arena.spawn_item(create_item_record(
        ItemKindId::LONG_SWORD,
        ItemLocation::CarriedBy(tourist.player_id),
        Buc::Uncursed,
    ));
    tourist.unpaid_items.push((item, 300));
    assert_eq!(tourist.get_unpaid_cost(item), Some(533));
    tourist
        .arena
        .actors
        .get_mut(tourist.player_id)
        .unwrap()
        .level = 15;
    assert_eq!(tourist.get_unpaid_cost(item), Some(400));
}

#[test]
fn test_gnomish_mines_branch_transition() {
    use nethacked_types::BranchId;
    let mut sim = SimulationWorld::new_with_seed(101);

    // Place branch stairs down to Gnomish Mines at player location
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    sim.level.set_tile(
        p_coord,
        Tile::BranchStairs {
            branch: BranchId::GnomishMines,
            level: 1,
            up: false,
        },
    );

    let descend_events = sim.step_player_action(ActionAst::Descend);
    let descended = GameEvent::LogMessage {
        text: "You descend the stairs.".into(),
    };
    assert!(descend_events.contains(&descended));
    assert_eq!(sim.current_branch, BranchId::GnomishMines);
    assert_eq!(sim.depth, 1);

    // The next level down is told by its depth, as the status line has it
    let mut below = sim.clone();
    below.arena.actors[below.player_id].coord = below.level.stairs_down;
    let events = below.step_player_action(ActionAst::Descend);
    assert_eq!(below.depth, 2);
    assert!(below.shown_level() > 2 && events.contains(&descended));

    // Verify cavern monsters (Gnomes, Dwarves) were generated
    let has_miners = sim
        .arena
        .actors
        .values()
        .any(|a| a.name.contains("gnome") || a.name.contains("dwarf"));
    assert!(
        has_miners,
        "Gnomish Mines cavern must spawn gnomes or dwarves"
    );

    // Verify stairs up return to Dungeons of Doom depth 3
    let mines_p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    assert_eq!(
        sim.level.get_tile(mines_p_coord),
        &Tile::BranchStairs {
            branch: BranchId::DungeonsOfDoom,
            level: 3,
            up: true,
        }
    );

    let ascend_events = sim.step_player_action(ActionAst::Ascend);
    // C do.c goto_level: the passage is the only line of the stairs
    let climbed = GameEvent::LogMessage {
        text: "You climb up the stairs.".into(),
    };
    assert!(ascend_events.contains(&climbed));
    assert_eq!(sim.current_branch, BranchId::DungeonsOfDoom);
    assert_eq!(sim.depth, 3);
}

#[test]
fn test_minetown_temple_priest_donation_and_uncursing() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    // Place a priest adjacent to the player
    let priest_coord = Coord::new_unchecked(p_coord.x + 1, p_coord.y);
    let priest = nethacked_data::create_monster_record(
        MonsterSpeciesId::ALIGNED_CLERIC,
        priest_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    );
    sim.arena.spawn_actor(priest);

    // Give player a cursed weapon
    let cursed_sword = sim.arena.spawn_item(create_item_record(
        ItemKindId::LONG_SWORD,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Cursed,
    ));

    // Try donation without gold -> should fail
    sim.player_gold = 0;
    let fail_events = sim.step_player_action(ActionAst::Donate(400));
    assert!(fail_events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("not have enough gold"))
    ));

    // Give player ample gold (2000 zm)
    sim.player_gold = 2000;
    let initial_ac = sim.arena.actors.get(sim.player_id).unwrap().ac;
    assert_eq!(sim.divine_protection, 0);

    // Replay C priest.c:637-698 on a clone of the world RNG to know the exact outcome.
    let mut rng = sim.rng.clone();
    let level = sim.arena.actors.get(sim.player_id).unwrap().level;
    let suggested = level.max(1) * (150 + rng.random_range(0..101u32));
    let quan = (2000 / (suggested * 3)).max(1);
    let offer = suggested * quan * 2;
    let mut expected_prot = 0u32;
    for _ in 0..offer / (2 * suggested) {
        expected_prot = if expected_prot == 0 {
            2 + rng.random_range(0..3u32)
        } else if expected_prot < 9 {
            expected_prot + 1
        } else {
            unreachable!("at most 4 purchases from 0")
        };
    }

    // Donate the suggested protection amount -> protection and uncursing
    let donate_events = sim.step_player_action(ActionAst::Donate(0));
    assert!(donate_events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("divine AC protection"))
    ));
    assert!(donate_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("uncursed"))));

    assert_eq!(sim.divine_protection, expected_prot);
    assert!((2..=7).contains(&expected_prot));
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        initial_ac - expected_prot as i32
    );
    assert_eq!(
        sim.arena.items.get(cursed_sword).unwrap().buc,
        Buc::Uncursed
    );
    assert_eq!(sim.player_gold, 2000 - offer);
}

#[test]
fn test_priest_donation_below_protection_band() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let priest_coord = Coord::new_unchecked(p_coord.x + 1, p_coord.y);
    let priest = nethacked_data::create_monster_record(
        MonsterSpeciesId::ALIGNED_CLERIC,
        priest_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    );
    sim.arena.spawn_actor(priest);

    // 100 zm is below every suggested amount (>= 150): cheapskate, no protection.
    sim.player_gold = 2000;
    let favor_before = sim.divine_state.favor;
    let events = sim.step_player_action(ActionAst::Donate(100));
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("Cheapskate"))));
    assert_eq!(sim.divine_protection, 0);
    assert_eq!(sim.priest_cheapskate, 1);
    assert_eq!(sim.player_gold, 1900);
    assert_eq!(sim.divine_state.favor, favor_before); // no favor for a cheapskate offer
}

#[test]
fn test_mines_end_luckstone_preservation() {
    let mut sim = SimulationWorld::new_with_seed(42);

    // Spawn a luckstone in player's inventory
    let luckstone = sim.arena.spawn_item(create_item_record(
        ItemKindId::LUCKSTONE,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));

    // Case 1: Positive luck is preserved by uncursed luckstone
    sim.player_luck = 5;
    sim.tick_luck_decay();
    assert_eq!(
        sim.player_luck, 5,
        "Uncursed luckstone must prevent positive luck decay"
    );

    // Case 2: Uncursed stone freezes negative luck too
    sim.player_luck = -3;
    sim.tick_luck_decay();
    assert_eq!(
        sim.player_luck, -3,
        "Uncursed luckstone freezes negative luck (timeout.c:595-620)"
    );

    // Case 2b: blessed luckstone lets bad luck recover
    sim.arena.items.get_mut(luckstone).unwrap().buc = Buc::Blessed;
    sim.tick_luck_decay();
    assert_eq!(sim.player_luck, -2);
    sim.arena.items.get_mut(luckstone).unwrap().buc = Buc::Cursed;
    sim.player_luck = 3;
    sim.tick_luck_decay();
    assert_eq!(sim.player_luck, 2, "Cursed luckstone lets good luck decay");
    sim.arena.items.get_mut(luckstone).unwrap().buc = Buc::Uncursed;

    // Case 3: Without luckstone, positive luck naturally decays by 1 toward 0
    sim.arena.destroy_item(luckstone);
    sim.player_luck = 5;
    sim.tick_luck_decay();
    assert_eq!(
        sim.player_luck, 4,
        "Without luckstone, positive luck decays toward 0"
    );
}

#[test]
fn test_dynamic_lighting_oil_lamp_and_dark_room() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    // Mark whole level as dark to simulate a dark cavern
    sim.level.is_dark = true;

    // This hero's kit has an oil lamp, and the engine takes a light's
    // enchantment of 1, which every new lamp has in C, for a lit one
    for id in sim.arena.items_carried_by(sim.player_id) {
        if sim.arena.items[id].name == "oil lamp" {
            sim.arena.destroy_item(id);
        }
    }

    // Without a lit lamp, in a dark room:
    let (vis_before, _) = sim.compute_perception();
    // Only adjacent tiles (dist <= 1) are felt/seen in darkness
    for &c in &vis_before {
        assert!(
            p_coord.chebyshev_distance(c) <= 1,
            "In darkness without light, only melee distance is visible"
        );
    }

    // Spawn an oil lamp in player's inventory
    let lamp = sim.arena.spawn_item(create_item_record(
        ItemKindId::OIL_LAMP,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    // C mksobj: a new lamp has spe 1 and lamplit 0 (mkobj.c:989-1009)
    sim.arena.items.get_mut(lamp).unwrap().enchantment = 1;
    let carried = sim.arena.items_carried_by(sim.player_id);
    let lamp_idx = carried.iter().position(|&id| id == lamp).unwrap();
    assert_eq!(sim.compute_perception().0.len(), vis_before.len());

    // Apply (light) the lamp
    let light_events = sim.step_player_action(ActionAst::Apply(lamp_idx));
    assert!(light_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text == "Your lamp is now on.")));

    // With lit lamp, perception expands to luminescence radius (3)
    let (vis_lit, _) = sim.compute_perception();
    assert!(
        vis_lit.len() > vis_before.len(),
        "Lighting lamp must illuminate more tiles in dark room"
    );
    assert!(
        vis_lit.iter().any(|&c| p_coord.chebyshev_distance(c) >= 2),
        "Lit lamp must illuminate beyond melee reach"
    );

    // Apply (extinguish) the lamp
    let carried2 = sim.arena.items_carried_by(sim.player_id);
    let lamp_idx2 = carried2.iter().position(|&id| id == lamp).unwrap();
    let extinguish_events = sim.step_player_action(ActionAst::Apply(lamp_idx2));
    assert!(extinguish_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text == "Your lamp is now off.")));

    let (vis_after, _) = sim.compute_perception();
    assert_eq!(
        vis_after.len(),
        vis_before.len(),
        "Extinguished lamp reverts to melee darkness vision"
    );
}

#[test]
fn test_blindness_and_telepathy_perception() {
    let mut sim = SimulationWorld::new_with_seed(42);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    // Pick two visible, passable floor tiles in player's field of view
    let (vis_initial, _) = sim.compute_perception();
    let mut candidates: Vec<Coord> = vis_initial
        .into_iter()
        .filter(|&c| c != p_coord && sim.level.is_passable(c) && p_coord.chebyshev_distance(c) >= 2)
        .collect();
    candidates.sort_by_key(|c| (c.x, c.y));
    assert!(
        candidates.len() >= 2,
        "Must find at least 2 open floor tiles in FOV"
    );

    let gnome_coord = candidates[0];
    let skel_coord = candidates[1];

    // Spawn a Gnome (conscious mind) and a Skeleton (mindless undead construct)
    let gnome = sim.arena.spawn_actor(nethacked_data::create_monster_record(
        MonsterSpeciesId::GNOME,
        gnome_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));
    let skel = sim.arena.spawn_actor(nethacked_data::create_monster_record(
        MonsterSpeciesId::SKELETON,
        skel_coord,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ));

    // Case 1: Normal sight (not blind) -> both monsters visible
    let (vis_normal, detected_normal) = sim.compute_perception();
    assert!(vis_normal.contains(&gnome_coord));
    assert!(vis_normal.contains(&skel_coord));
    assert!(detected_normal.contains(&gnome));
    assert!(detected_normal.contains(&skel));

    // Case 2: Blind, but with telepathy -> Gnome detected via ESP, Skeleton undetectable
    sim.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
    sim.set_intrinsic(Prop::Telepat, FROMOUTSIDE);

    let (vis_blind, detected_blind) = sim.compute_perception();
    assert!(
        vis_blind.is_empty(),
        "Blindness must extinguish all tile sight"
    );
    assert!(
        detected_blind.contains(&gnome),
        "Telepathy must detect conscious mind (Gnome)"
    );
    assert!(
        !detected_blind.contains(&skel),
        "Telepathy cannot detect mindless construct (Skeleton)"
    );

    // Case 3: Blind, without telepathy -> neither monster detected
    sim.clear_intrinsic(Prop::Telepat, FROMOUTSIDE);
    let (_, detected_no_esp) = sim.compute_perception();
    assert!(
        !detected_no_esp.contains(&gnome),
        "Without telepathy and blind, cannot detect Gnome"
    );
    assert!(
        !detected_no_esp.contains(&skel),
        "Without telepathy and blind, cannot detect Skeleton"
    );
}

#[test]
fn test_invocation_ritual_and_moloch_sanctum_portal() {
    let mut sim = SimulationWorld::new_with_seed(42);
    sim.current_branch = nethacked_types::BranchId::Gehennom;
    sim.depth = 5;

    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let vs_coord = p_coord.step(Direction::East).unwrap();
    sim.vibrating_square = Some(vs_coord);

    // Spawn Bell, Candelabrum, 7 Candles, Book of the Dead
    let bell = sim.arena.spawn_item(create_item_record(
        ItemKindId::BELL_OF_OPENING,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    ));
    let cand = sim.arena.spawn_item(create_item_record(
        ItemKindId::CANDELABRUM_OF_INVOCATION,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    ));
    for _ in 0..7 {
        sim.arena.spawn_item(create_item_record(
            ItemKindId::WAX_CANDLE,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Uncursed,
        ));
    }
    let book = sim.arena.spawn_item(create_item_record(
        ItemKindId::SPE_BOOK_OF_THE_DEAD,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    ));

    // Attach 7 candles to candelabrum
    for _ in 0..7 {
        let carried = sim.arena.items_carried_by(sim.player_id);
        let candle_idx = carried
            .iter()
            .position(|&id| {
                sim.arena
                    .items
                    .get(id)
                    .map(|it| it.name.contains("candle"))
                    .unwrap_or(false)
            })
            .unwrap();
        sim.step_player_action(ActionAst::Apply(candle_idx));
    }
    assert_eq!(sim.candelabrum_state.candle_count, 7);

    // Step 1: Ring Bell
    let carried = sim.arena.items_carried_by(sim.player_id);
    let bell_idx = carried.iter().position(|&id| id == bell).unwrap();
    let events = sim.step_player_action(ActionAst::Apply(bell_idx));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text == "You ring the silver bell.")
    ));
    assert_eq!(
        sim.ritual_progress,
        nethacked_core::RitualProgress::BellResounding
    );

    // Step 2: Light Candelabrum
    let carried = sim.arena.items_carried_by(sim.player_id);
    let cand_idx = carried.iter().position(|&id| id == cand).unwrap();
    let events = sim.step_player_action(ActionAst::Apply(cand_idx));
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text == "The candelabrum's candles burn brightly!")));
    assert_eq!(
        sim.ritual_progress,
        nethacked_core::RitualProgress::CandlesBurning
    );

    // Step 3 off Vibrating Square: Reading Book fails to open portal
    let carried = sim.arena.items_carried_by(sim.player_id);
    let book_idx = carried.iter().position(|&id| id == book).unwrap();
    let events = sim.step_player_action(ActionAst::Read(book_idx));
    assert!(events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("not on the Vibrating Square"))));
    assert_eq!(
        sim.ritual_progress,
        nethacked_core::RitualProgress::CandlesBurning
    );

    // Move onto Vibrating Square
    sim.level.set_tile(vs_coord, Tile::Room);
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = vs_coord;
    }

    // Attempt descend before ritual completion fails
    let events_descend_fail = sim.step_player_action(ActionAst::Descend);
    assert!(events_descend_fail.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("Perform the Invocation Ritual"))));

    // Step 3 on Vibrating Square: Reading Book opens Sanctum!
    let carried = sim.arena.items_carried_by(sim.player_id);
    let book_idx = carried.iter().position(|&id| id == book).unwrap();
    let events = sim.step_player_action(ActionAst::Read(book_idx));
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("Moloch's Sanctum opens"))
    ));
    assert_eq!(
        sim.ritual_progress,
        nethacked_core::RitualProgress::SanctumOpened
    );

    // Descend through portal into Moloch's Sanctum (depth 6)
    let events_descend = sim.step_player_action(ActionAst::Descend);
    assert!(events_descend.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("step through the subterranean portal into Moloch's Sanctum"))));
    assert_eq!(sim.depth, 6);
}

#[test]
fn test_gehennom_mysterious_force_pushback() {
    let mut sim = SimulationWorld::new_with_seed(12345);
    sim.current_branch = nethacked_types::BranchId::Gehennom;
    sim.depth = 3;

    // Carrying real Amulet of Yendor
    sim.arena.spawn_item(create_item_record(
        ItemKindId::AMULET_OF_YENDOR,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    ));

    // Stand on stairs up
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    sim.level.set_tile(p_coord, Tile::Stairs { up: true });

    // Pure-function bounds: lawful push is 1..=3 levels down from the current level.
    for t in 0..100u32 {
        for a in 0..4u32 {
            for b in 0..3u32 {
                if let nethacked_core::MysteriousForceOutcome::PushDown(pushed) =
                    nethacked_core::mysterious_force(
                        1,
                        6,
                        0,
                        nethacked_core::Alignment::Lawful,
                        t,
                        a,
                        b,
                    )
                {
                    assert!(pushed > 1 && pushed <= 4);
                }
            }
        }
    }
}

#[test]
fn mysterious_force_world_trigger_increments_count_and_stays_out_of_sanctum() {
    use nethacked_sim::SANCTUM_DEPTH;
    let mut triggered = 0;
    for seed in 0..100u64 {
        let mut sim = SimulationWorld::new_with_seed(seed);
        sim.current_branch = nethacked_types::BranchId::Gehennom;
        sim.depth = 1 + (seed as usize % 2); // active band (dunlev < bottom - 3)
        sim.arena.spawn_item(create_item_record(
            ItemKindId::AMULET_OF_YENDOR,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Blessed,
        ));
        let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
        sim.level.set_tile(p_coord, Tile::Stairs { up: true });
        let before = sim.mysterious_force_count;
        let events = sim.step_player_action(ActionAst::Ascend);
        assert_ne!(sim.depth, SANCTUM_DEPTH);
        if events.iter().any(
            |e| matches!(e, GameEvent::LogMessage { text } if text.contains("mysterious force")),
        ) {
            triggered += 1;
            assert!(sim.mysterious_force_count >= before);
        }
    }
    assert!(triggered > 0, "force should trigger for some seeds");
}

#[test]
fn mysterious_force_never_fires_in_bottom_four_levels() {
    for seed in 0..100u64 {
        let mut sim = SimulationWorld::new_with_seed(seed);
        sim.current_branch = nethacked_types::BranchId::Gehennom;
        sim.depth = 3 + (seed as usize % 4); // 3..=6
        sim.arena.spawn_item(create_item_record(
            ItemKindId::AMULET_OF_YENDOR,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Blessed,
        ));
        let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
        sim.level.set_tile(p_coord, Tile::Stairs { up: true });
        let events = sim.step_player_action(ActionAst::Ascend);
        assert_eq!(sim.mysterious_force_count, 0);
        assert!(!events.iter().any(|e| {
            matches!(e, GameEvent::LogMessage { text } if text.contains("mysterious force"))
        }));
    }
}

#[test]
fn mysterious_force_count_serde_default() {
    let sim = SimulationWorld::new_with_seed(1);
    let mut v = serde_json::to_value(&sim).unwrap();
    v.as_object_mut().unwrap().remove("mysterious_force_count");
    let back: SimulationWorld = serde_json::from_value(v).unwrap();
    assert_eq!(back.mysterious_force_count, 0);
}

#[test]
fn test_quest_branch_transition_and_leader_qualification() {
    let mut sim = SimulationWorld::new_with_seed(777);
    sim.role_name = "Valkyrie".to_string();

    // Step onto Quest branch stairs
    sim.current_branch = nethacked_types::BranchId::Quest;
    sim.depth = 1;
    let gen_events = sim.unpack_or_generate_level(nethacked_types::BranchId::Quest, 1);
    assert!(gen_events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("Sanctuary of Norn"))
    ));

    // Stand on stairs down (towards Quest Locate)
    let stairs_down = sim.level.stairs_down;
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = stairs_down;
        p.level = 1; // Underleveled
    }

    // Attempt to descend while underleveled -> rejected by The Norn
    let events_rej = sim.step_player_action(ActionAst::Descend);
    assert!(events_rej.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("Norn") && text.contains("level 14"))));
    assert_eq!(sim.depth, 1);
    assert_eq!(
        sim.quest_state.progress,
        nethacked_core::QuestProgress::Unassigned
    );

    // Level up hero to level 14
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.level = 14;
    }
    sim.alignment_record = 30;

    // Attempt to descend now -> accepted, quest assigned, descent proceeds to depth 2
    let events_acc = sim.step_player_action(ActionAst::Descend);
    assert!(events_acc.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("Norn") && text.contains("Lord Surtur"))));
    assert_eq!(sim.depth, 2);
    assert_eq!(
        sim.quest_state.progress,
        nethacked_core::QuestProgress::Assigned
    );
}

#[test]
fn test_quest_nemesis_boss_fight_and_completion() {
    let mut sim = SimulationWorld::new_with_seed(888);
    sim.role_name = "Valkyrie".to_string();
    sim.quest_state.progress = nethacked_core::QuestProgress::Assigned;

    // Generate Quest Goal level (depth 3)
    sim.current_branch = nethacked_types::BranchId::Quest;
    sim.depth = 3;
    let _ = sim.unpack_or_generate_level(nethacked_types::BranchId::Quest, 3);

    // Verify Nemesis (Lord Surtur) exists
    let surtur_id = sim
        .arena
        .actors
        .iter()
        .find(|(_, a)| a.name == "Lord Surtur")
        .map(|(id, _)| id)
        .expect("Lord Surtur should be present in Quest Goal");

    let surtur_coord = sim.arena.actors.get(surtur_id).unwrap().coord;

    // Place hero adjacent to Lord Surtur with appropriate quest-level stats
    let hero_coord = surtur_coord.step(nethacked_types::Direction::West).unwrap();
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = hero_coord;
        p.level = 15;
    }

    // Give hero Vorpal Blade with +5 enchantment to strike down the nemesis
    let mut vorpal_rec = create_item_record(
        ItemKindId::ART_VORPAL_BLADE,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    );
    vorpal_rec.enchantment = 5;
    let vorpal = sim.arena.spawn_item(vorpal_rec);
    sim.set_uwep(Some(vorpal));

    // Deal lethal blow to Lord Surtur
    if let Some(surtur) = sim.arena.actors.get_mut(surtur_id) {
        surtur.hp = 1;
    }
    // C to-hit: tmp = 1 + AC 0 + lvl 15 + Vorpal Blade +5 = 21 > any d20; `find_mac`
    // reads the species' armor class, so the sum is moved by `u.uhitinc` (F1)
    let own = sim.find_mac(surtur_id);
    sim.progress.uhitinc += -own;
    let combat_events = sim.step_player_action(ActionAst::Move(nethacked_types::Direction::East));
    assert!(combat_events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("Lord Surtur") && text.contains("The Orb of Fate"))));
    assert_eq!(
        sim.quest_state.progress,
        nethacked_core::QuestProgress::NemesisDefeated
    );
    assert_eq!(
        sim.quest_state.artifact_location,
        nethacked_core::ArtifactLocation::DroppedOnFloor
    );

    // Step onto the dropped Quest Artifact and pick it up
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = surtur_coord;
    }
    let pickup_events = sim.step_player_action(ActionAst::PickUp);
    assert!(pickup_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("The Orb of Fate"))));
    assert_eq!(
        sim.quest_state.artifact_location,
        nethacked_core::ArtifactLocation::CarriedByHero
    );

    // Return to Quest Home (depth 1) and present artifact to The Norn
    sim.depth = 1;
    let _ = sim.unpack_or_generate_level(nethacked_types::BranchId::Quest, 1);
    let up_coord = sim.level.stairs_up;
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = up_coord;
    }

    let ascend_events = sim.step_player_action(ActionAst::Ascend);
    assert!(ascend_events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("Norn") && text.contains("bless"))));
    assert_eq!(
        sim.quest_state.progress,
        nethacked_core::QuestProgress::Completed
    );
}

#[test]
fn test_hero_polymorph_potion_and_damage_reversion() {
    // no pet: the rolls of this seed are the ones without its draws
    let mut sim = SimulationWorld::new_with_character(
        1024,
        nethacked_data::CharacterConfig {
            pettype: nethacked_data::PetType::None,
            ..Default::default()
        },
    );
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.hp = 100;
        p.max_hp = 100;
    }

    let potion = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "potion of polymorph".into(),
        class: ItemClass::Potion,
        weight: 2,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == potion).unwrap();

    sim.step_player_action(ActionAst::Quaff(idx));
    assert!(sim.hero.polymorph.is_some());
    assert_eq!(sim.hero.polymorph.as_ref().unwrap().hp, 20);
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().hp, 20);

    let mon_coord = nethacked_types::Coord::new_unchecked(p_coord.x + 1, p_coord.y);
    let mon = ActorRecord {
        sex: None,
        species: None,
        name: "Orc".into(),
        coord: mon_coord,
        hp: 50,
        max_hp: 50,
        ac: 0,
        level: 30,
        speed: 20,
        movement: 0,
        alignment: nethacked_types::Alignment::Chaotic,
        intrinsics: nethacked_types::Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    };
    // the orc alone: a blow of another after the reversion comes off her
    // own hit points (mhitu.c mdamageu), as the seed's jackal's did
    let pid = sim.player_id;
    sim.arena.actors.retain(|id, _| id == pid);
    sim.arena.spawn_actor(mon);
    sim.rng = rand_chacha::ChaCha8Rng::seed_from_u64(3);

    let mut poly_dropped = false;
    for _ in 0..20 {
        sim.step_menu_requested(ActionAst::Wait);
        if sim.hero.polymorph.is_none() {
            poly_dropped = true;
            break;
        }
    }
    assert!(
        poly_dropped,
        "Polymorph form should drop from lethal damage"
    );

    let current_base = sim.hero.base_hp;
    // C rehumanize: overkill is discarded, base HP stays untouched.
    assert_eq!(
        current_base, 100,
        "Reverting must not carry excess damage into base HP"
    );
}

#[test]
fn test_wand_of_polymorph_unique_monster_invariant() {
    // 1. Zap unique boss (Vlad)
    let mut sim1 = SimulationWorld::new_with_seed(1025);
    let p_coord1 = sim1.arena.actors.get(sim1.player_id).unwrap().coord;
    for dx in 1..=4 {
        sim1.level.set_tile(
            nethacked_types::Coord::new_unchecked(p_coord1.x + dx, p_coord1.y),
            nethacked_types::Tile::Room,
        );
    }
    let vlad_id = sim1.arena.spawn_actor(ActorRecord {
        sex: None,
        species: None,
        name: "Vlad the Impaler".into(),
        coord: nethacked_types::Coord::new_unchecked(p_coord1.x + 1, p_coord1.y),
        hp: 50,
        max_hp: 50,
        ac: -3,
        level: 14,
        speed: 12,
        movement: 0,
        alignment: nethacked_types::Alignment::Chaotic,
        intrinsics: nethacked_types::Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: true,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });
    sim1.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "wand of polymorph".into(),
        class: ItemClass::Wand,
        weight: 7,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 5,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim1.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
    sim1.step_player_action(ActionAst::ZapWand {
        dir: nethacked_types::Direction::East,
        energy: 5,
    });
    assert_eq!(
        sim1.arena.actors.get(vlad_id).unwrap().name,
        "Vlad the Impaler"
    );

    // 2. Zap regular monster (Orc)
    let mut sim2 = SimulationWorld::new_with_seed(1026);
    let p_coord2 = sim2.arena.actors.get(sim2.player_id).unwrap().coord;
    for dx in 1..=4 {
        sim2.level.set_tile(
            nethacked_types::Coord::new_unchecked(p_coord2.x + dx, p_coord2.y),
            nethacked_types::Tile::Room,
        );
    }
    let orc_id = sim2.arena.spawn_actor(ActorRecord {
        sex: None,
        species: None,
        name: "Orc".into(),
        coord: nethacked_types::Coord::new_unchecked(p_coord2.x + 1, p_coord2.y),
        hp: 10,
        max_hp: 10,
        ac: 10,
        level: 1,
        speed: 10,
        movement: 0,
        alignment: nethacked_types::Alignment::Chaotic,
        intrinsics: nethacked_types::Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });
    sim2.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "wand of polymorph".into(),
        class: ItemClass::Wand,
        weight: 7,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 5,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim2.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
    sim2.step_player_action(ActionAst::ZapWand {
        dir: nethacked_types::Direction::East,
        energy: 5,
    });
    assert_ne!(sim2.arena.actors.get(orc_id).unwrap().name, "Orc");
}

#[test]
fn test_scroll_of_genocide_conduct_and_level_wipe() {
    use nethacked_arena::{ActorRecord, ItemLocation, ItemRecord};
    use nethacked_core::genocide::is_genocided;
    use nethacked_sim::ActionAst;
    use nethacked_types::{Buc, ItemClass};

    let mut sim = SimulationWorld::new_with_seed(1027);
    let player_c = sim.arena.actors.get(sim.player_id).unwrap().coord;

    // Make space and spawn target monster (Goblin)
    let mon_c = nethacked_types::Coord::new_unchecked(player_c.x + 1, player_c.y);
    sim.level.set_tile(mon_c, nethacked_types::Tile::Room);
    let goblin_id = sim.arena.spawn_actor(ActorRecord {
        sex: None,
        species: None,
        name: "goblin".into(),
        coord: mon_c,
        hp: 10,
        max_hp: 10,
        ac: 10,
        level: 1,
        speed: 10,
        movement: 0,
        alignment: nethacked_types::Alignment::Chaotic,
        intrinsics: nethacked_types::Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });

    let scroll_id = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "scroll of genocide".into(),
        class: ItemClass::Scroll,
        weight: 2,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    assert!(sim.conducts.genocideless);
    assert!(sim.arena.actors.contains_key(goblin_id));

    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == scroll_id).unwrap();

    let _events = sim.step_player_action(ActionAst::Read(idx));

    assert!(!sim.conducts.genocideless);
    assert!(!sim.arena.actors.contains_key(goblin_id));
    assert!(is_genocided(&sim.genocide_registry, "goblin", 'o'));
}

#[test]
fn test_cursed_scroll_of_genocide_summons() {
    use nethacked_arena::{ItemLocation, ItemRecord};
    use nethacked_sim::ActionAst;
    use nethacked_types::{Buc, ItemClass};

    let mut sim = SimulationWorld::new_with_seed(1028);
    let player_c = sim.arena.actors.get(sim.player_id).unwrap().coord;

    for x in (player_c.x - 2)..=(player_c.x + 2) {
        for y in (player_c.y - 2)..=(player_c.y + 2) {
            let c = nethacked_types::Coord::new_unchecked(x, y);
            sim.level.set_tile(c, nethacked_types::Tile::Room);
        }
    }

    let scroll_id = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "scroll of genocide".into(),
        class: ItemClass::Scroll,
        weight: 2,
        buc: Buc::Cursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let before_count = sim.arena.actors.len();

    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == scroll_id).unwrap();

    sim.step_player_action(ActionAst::Read(idx));

    // C read.c do_genocide: rn1(3, 4) of them
    let came = sim.arena.actors.len() - before_count;
    assert!((4..=6).contains(&came), "{came}");
    assert!(!sim.conducts.genocideless);
}

#[test]
fn test_petrification_countdown_and_lizard_cure() {
    use nethacked_arena::{ItemLocation, ItemRecord};
    use nethacked_sim::{ActionAst, SimulationWorld};
    use nethacked_types::Buc;
    use nethacked_types::ItemClass;
    use nethacked_types::PetrificationState;

    let mut sim = SimulationWorld::new_with_seed(2001);

    // Infect hero; C timeout.c stoned_dialogue makes the hero helpless at
    // 3 ("Your limbs have turned to stone."), so the lizard comes at 3
    sim.hero.afflictions.petrification = Some(PetrificationState { turns_remaining: 5 });

    // Step wait -> ticks down
    sim.step_menu_requested(ActionAst::Wait);
    assert_eq!(
        sim.hero
            .afflictions
            .petrification
            .as_ref()
            .unwrap()
            .turns_remaining,
        4
    );

    sim.step_menu_requested(ActionAst::Wait);
    assert_eq!(
        sim.hero
            .afflictions
            .petrification
            .as_ref()
            .unwrap()
            .turns_remaining,
        3
    );

    // Spawn and eat lizard corpse
    let lizard = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "lizard corpse".into(),
        class: ItemClass::Food,
        weight: 10,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: Some(nethacked_arena::CorpseSpecies::Vanilla("LIZARD".into())),
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == lizard).unwrap();

    sim.step_player_action(ActionAst::Eat(idx));

    // Affliction cleared and hero survived
    assert!(sim.hero.afflictions.petrification.is_none());
    assert!(!sim.arena.actors.get(sim.player_id).unwrap().is_dead);
}

#[test]
fn t22_the_corpse_is_known_by_its_species_not_its_name() {
    // eat.c cprefx: PM_LIZARD cures stoning; the record's name is only text
    use nethacked_sim::{ActionAst, SimulationWorld};
    use nethacked_types::PetrificationState;
    let mut sim = SimulationWorld::new_with_seed(2003);
    sim.hero.afflictions.petrification = Some(PetrificationState { turns_remaining: 5 });
    let mut rec = create_item_record(
        ItemKindId::CORPSE,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    );
    rec.corpse_species = Some(nethacked_arena::CorpseSpecies::Vanilla("LIZARD".into()));
    rec.name = "the thing the cat left".into();
    let id = sim.arena.spawn_item(rec);
    let idx = sim.invent().iter().position(|&c| c == id).unwrap();
    sim.step_player_action(ActionAst::Eat(idx));
    assert!(sim.hero.afflictions.petrification.is_none());
    // a corpse whose name only mentions a lizard is not one
    let mut sim = SimulationWorld::new_with_seed(2004);
    sim.hero.afflictions.petrification = Some(PetrificationState { turns_remaining: 5 });
    let mut rec = create_item_record(
        ItemKindId::CORPSE,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    );
    rec.corpse_species = Some(nethacked_arena::CorpseSpecies::Vanilla("NEWT".into()));
    rec.name = "lizard-green newt corpse".into();
    let id = sim.arena.spawn_item(rec);
    let idx = sim.invent().iter().position(|&c| c == id).unwrap();
    sim.step_player_action(ActionAst::Eat(idx));
    assert!(sim.hero.afflictions.petrification.is_some());
}

#[test]
fn test_petrification_fatal_countdown() {
    use nethacked_sim::{ActionAst, SimulationWorld};
    use nethacked_types::PetrificationState;

    let mut sim = SimulationWorld::new_with_seed(2002);

    // Infect hero
    sim.hero.afflictions.petrification = Some(PetrificationState { turns_remaining: 2 });

    // Step wait -> ticks down
    sim.step_menu_requested(ActionAst::Wait);
    assert_eq!(
        sim.hero
            .afflictions
            .petrification
            .as_ref()
            .unwrap()
            .turns_remaining,
        1
    );

    // Step wait -> fatal
    sim.step_menu_requested(ActionAst::Wait);

    // Actor is dead
    assert!(sim.arena.actors.get(sim.player_id).unwrap().is_dead);
}

#[test]
fn test_weapon_skill_combat_bonus() {
    use nethacked_arena::{ActorRecord, ItemLocation, ItemRecord};
    use nethacked_sim::{ActionAst, SimulationWorld};
    use nethacked_types::Buc;
    use nethacked_types::ItemClass;
    use nethacked_types::{Alignment, Intrinsics, Skill, SkillLevel, Tile};

    let mut sim = SimulationWorld::new_with_seed(2003);

    // Give hero Expert in LongSword
    sim.hero
        .skills
        .skills
        .insert(Skill::LongSword, SkillLevel::Expert);

    // Spawn long sword
    let sword = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "long sword".into(),
        class: ItemClass::Weapon,
        weight: 40,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    // Wield it
    let carried = sim.arena.items_carried_by(sim.player_id);
    let idx = carried.iter().position(|&id| id == sword).unwrap();
    sim.step_player_action(ActionAst::Wield(idx));

    // Spawn a monster to attack
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let mon_coord = nethacked_types::Coord::new_unchecked(p_coord.x + 1, p_coord.y);
    sim.level.set_tile(mon_coord, Tile::Room);

    let mon_id = sim.arena.spawn_actor(ActorRecord {
        sex: None,
        species: None,
        name: "Orc".into(),
        coord: mon_coord,
        hp: 50,
        max_hp: 50,
        ac: 10,
        level: 1,
        speed: 10,
        movement: 0,
        alignment: Alignment::Chaotic,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });

    let hp_before = sim.arena.actors.get(mon_id).unwrap().hp;

    sim.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(37);
    sim.step_player_action(ActionAst::MeleeAttack(mon_coord));

    let hp_after = sim.arena.actors.get(mon_id).unwrap().hp;
    assert!(hp_after < hp_before);
}

#[test]
fn test_ranged_fire_arrow_hits_monster() {
    let mut sim = SimulationWorld::new_with_seed(201);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    // Place target monster to the East
    let mon_coord = nethacked_types::Coord::new_unchecked(p_coord.x + 3, p_coord.y);
    sim.level.set_tile(
        nethacked_types::Coord::new_unchecked(p_coord.x + 1, p_coord.y),
        Tile::Room,
    );
    sim.level.set_tile(
        nethacked_types::Coord::new_unchecked(p_coord.x + 2, p_coord.y),
        Tile::Room,
    );
    sim.level.set_tile(mon_coord, Tile::Room);

    let mon_id = sim.arena.spawn_actor(ActorRecord {
        sex: None,
        species: None,
        name: "Orc".into(),
        coord: mon_coord,
        hp: 15,
        max_hp: 15,
        ac: 10,
        level: 1,
        speed: 10,
        movement: 0,
        alignment: nethacked_types::Alignment::Chaotic,
        intrinsics: nethacked_types::Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });

    // Put arrow in hero inventory
    let arrow_id = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "arrow".into(),
        class: ItemClass::Weapon,
        weight: 1,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });

    // Quiver the arrow
    sim.step_player_action(ActionAst::Quiver(arrow_id));

    let hp_before = sim.arena.actors.get(mon_id).unwrap().hp;

    // Fire arrow East: thrown by hand (C dothrow.c:1643), -4 to hit; every
    // draw is 1 % x, so thitmonst's rnd(20) is 2 and the arrow hits.
    sim.attach_raw(vec![1; 256]);
    sim.step_player_action(ActionAst::Fire(Direction::East));
    sim.attach_raw(Vec::new());

    let hp_after = sim.arena.actors.get(mon_id).unwrap().hp;
    assert!(
        hp_after < hp_before,
        "Monster should take damage from the fired arrow"
    );

    // Verify item is no longer in inventory
    let carried = sim.arena.items_carried_by(sim.player_id);
    assert!(!carried.contains(&arrow_id));
}

#[test]
#[ignore = "waits for M7: the steed; C takes it off the map, the engine leaves it where the hero walks into it"]
fn test_steed_mounting_and_effective_movement() {
    let mut sim = SimulationWorld::new_with_seed(202);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    // Spawn tame horse adjacent
    let mon_coord = nethacked_types::Coord::new_unchecked(p_coord.x + 1, p_coord.y);
    sim.level.set_tile(mon_coord, Tile::Room);

    let horse_id = sim.arena.spawn_actor(ActorRecord {
        sex: None,
        species: None,
        name: "horse".into(),
        coord: mon_coord,
        hp: 30,
        max_hp: 30,
        ac: 10,
        level: 5,
        speed: 20,
        movement: 0,
        alignment: nethacked_types::Alignment::Neutral,
        intrinsics: nethacked_types::Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: true,
        tameness: 10,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });

    // Mount the steed
    sim.step_player_action(ActionAst::Mount(horse_id));

    assert!(
        sim.hero.mount.is_some(),
        "Hero should be mounted on the horse"
    );

    // Test movement consumes mount's movement cost
    // We could check energy before and after, but the test requirement is just to "verify moving consumes the mount's movement cost".
    // Wait, the action `Move` should succeed and the hero coordinate should change.
    sim.level.set_tile(
        nethacked_types::Coord::new_unchecked(p_coord.x + 2, p_coord.y),
        Tile::Room,
    );

    sim.step_player_action(ActionAst::Move(Direction::East));

    let hero_after = sim.arena.actors.get(sim.player_id).unwrap();
    assert_eq!(
        hero_after.coord,
        nethacked_types::Coord::new_unchecked(p_coord.x + 1, p_coord.y),
        "Hero should have moved"
    );
}

#[test]
fn test_trap_trigger_and_search_reveal() {
    let mut sim = SimulationWorld::new_with_seed(1234);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    // Find adjacent empty space for the trap
    let mut trap_coord = None;
    for d in nethacked_sim::Direction::all_compass() {
        if let Some(c) = p_coord.step(d) {
            if sim.level.is_passable(c) && sim.actor_at(c).is_none() {
                trap_coord = Some(c);
                break;
            }
        }
    }
    let trap_coord = trap_coord.unwrap();

    let trap = nethacked_types::TrapRecord {
        id: sim.level.traps.len(),
        trap_type: nethacked_types::TrapType::Arrow,
        state: nethacked_types::TrapState::Hidden,
        coord: trap_coord,
    };
    sim.level.traps.insert(trap_coord, trap);

    // Search -> Trap Revealed (C dosearch0 finds it on !rnl(8))
    for _ in 0..100 {
        sim.step_menu_requested(ActionAst::Search);
        if sim.level.traps[&trap_coord].state != nethacked_types::TrapState::Hidden {
            break;
        }
    }

    // We check that the trap state updated to Revealed
    let trap_after_search = sim.level.traps.get(&trap_coord).unwrap();
    assert_eq!(
        trap_after_search.state,
        nethacked_types::TrapState::Revealed
    );

    // Perform Untrap -> Trap Disarmed
    let _untrap_events = sim.step_player_action(ActionAst::Untrap(trap_coord));
    let trap_after_untrap = sim.level.traps.get(&trap_coord).unwrap();
    assert_eq!(
        trap_after_untrap.state,
        nethacked_types::TrapState::Disarmed
    );
}

#[test]
fn test_flying_bypasses_pit_trap() {
    let mut sim = SimulationWorld::new_with_seed(4242);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    // Find an open space to step into
    let mut step_dir = None;
    for d in nethacked_sim::Direction::all_compass() {
        if let Some(c) = p_coord.step(d) {
            if sim.level.is_passable(c) && sim.actor_at(c).is_none() {
                step_dir = Some(d);
                break;
            }
        }
    }
    let step_dir = step_dir.unwrap();
    let trap_coord = p_coord.step(step_dir).unwrap();

    let trap = nethacked_types::TrapRecord {
        id: sim.level.traps.len(),
        trap_type: nethacked_types::TrapType::Pit,
        state: nethacked_types::TrapState::Hidden,
        coord: trap_coord,
    };
    sim.level.traps.insert(trap_coord, trap);

    sim.set_intrinsic(Prop::Levitation, FROMOUTSIDE);

    let move_events = sim.step_player_action(ActionAst::Move(step_dir));

    // Trap should not trigger, so we should NOT see it print "pit"
    assert!(!move_events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("pit"))));

    // Trap state should remain Hidden since it wasn't triggered
    let trap_after = sim.level.traps.get(&trap_coord).unwrap();
    assert_eq!(trap_after.state, nethacked_types::TrapState::Hidden);
}

// -------------------------------------------------------------------------------------------------
// Simulation Tests for Corpse Nutrition, Cannibalism, Intrinsic Absorption, and Voluntary Conducts
// -------------------------------------------------------------------------------------------------

#[test]
fn test_corpse_eating_and_conduct_invalidation() {
    let mut sim = SimulationWorld::new_with_seed(42);

    let corpse = ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "goblin corpse".into(),
        class: ItemClass::Food,
        weight: 10,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: Some("goblin".into()),
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    };

    let corpse_id = sim.arena.items.insert(corpse);

    // Check initial conducts
    assert!(sim.conducts.vegan);
    assert!(sim.conducts.vegetarian);

    let initial_nutrition = sim.player_nutrition;

    let carried = sim.arena.items_carried_by(sim.player_id);
    let corpse_idx = carried.iter().position(|&id| id == corpse_id).unwrap();

    // Eat the corpse
    let _events = sim.step_player_action(ActionAst::Eat(corpse_idx));

    // Verify nutrition increases
    assert!(sim.player_nutrition > initial_nutrition);

    // Verify conducts are invalidated
    assert!(!sim.conducts.vegan);
    assert!(!sim.conducts.vegetarian);
}

#[test]
fn test_cannibalism_detection() {
    let mut sim = SimulationWorld::new_with_seed(42);

    let human_corpse = ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "human corpse".into(),
        class: ItemClass::Food,
        weight: 10,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: Some("human".into()),
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    };

    let corpse_id = sim.arena.items.insert(human_corpse);

    let carried = sim.arena.items_carried_by(sim.player_id);
    let corpse_idx = carried.iter().position(|&id| id == corpse_id).unwrap();

    let events = sim.step_player_action(ActionAst::Eat(corpse_idx));

    // Verify cannibalism violation occurs
    let has_cannibal_msg = events.iter().any(|e| {
        if let GameEvent::LogMessage { text } = e {
            text.contains("cannibal")
        } else {
            false
        }
    });

    assert!(has_cannibal_msg, "Expected cannibalism message");
}

#[test]
fn test_pacifist_conduct_violation_on_kill() {
    let mut sim = SimulationWorld::new_with_seed(0);
    assert!(sim.conducts.pacifist);

    let player = sim.arena.actors.get(sim.player_id).unwrap();
    let monster_pos = player.coord.step(Direction::East).unwrap();

    let monster = ActorRecord {
        sex: None,
        species: None,
        name: "goblin".into(),
        coord: monster_pos,
        hp: 1, // 1 HP to ensure a kill
        max_hp: 10,
        // C to-hit: tmp = 1 + AC 23 + lvl 1 + unskilled long sword -4 = 21 > any d20.
        ac: 23,
        level: 1,
        speed: 12,
        movement: 0,
        alignment: Alignment::Chaotic,
        intrinsics: Intrinsics::empty(),
        is_player: false,
        is_unique: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        abilities: vec![],
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    };

    sim.arena.actors.insert(monster);

    // Melee attack the monster
    let _events = sim.step_player_action(ActionAst::MeleeAttack(monster_pos));

    assert!(
        !sim.conducts.pacifist,
        "Pacifist conduct should be violated on kill"
    );
}

#[test]
fn test_luck_decay_fires_every_300_with_amulet() {
    let mut sim = SimulationWorld::new_with_seed(42);
    assert_eq!(sim.luck_timeout_period(), 600);
    sim.arena.spawn_item(create_item_record(
        ItemKindId::AMULET_OF_YENDOR,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    assert_eq!(sim.luck_timeout_period(), 300);
    sim.player_luck = 5;
    sim.scheduler.turn = 299;
    // Drive turns until the scheduler crosses turn 300.
    for _ in 0..200 {
        if sim.scheduler.turn >= 300 {
            break;
        }
        sim.step_menu_requested(ActionAst::Wait);
    }
    assert!(sim.scheduler.turn >= 300);
    assert_eq!(
        sim.player_luck, 4,
        "luck decays at turn 300 with the Amulet"
    );
}

#[test]
fn test_bones_curse_ratio_over_seeded_deaths() {
    let mut cursed = 0usize;
    let mut total = 0usize;
    for seed in 0..200u64 {
        let mut sim = SimulationWorld::new_with_seed(seed);
        sim.depth = 3;
        for _ in 0..20 {
            sim.arena.spawn_item(create_item_record(
                ItemKindId::LUCKSTONE,
                ItemLocation::CarriedBy(sim.player_id),
                Buc::Blessed,
            ));
        }
        let bones = sim.save_bones("test").unwrap();
        for it in &bones.items {
            total += 1;
            if it.buc == Buc::Cursed {
                cursed += 1;
            }
        }
    }
    let ratio = cursed as f64 / total as f64;
    assert!(
        (0.7..=0.9).contains(&ratio),
        "cursed ratio {ratio} outside 0.7-0.9"
    );
}

#[test]
fn test_bones_amulet_and_invocation_items_always_cursed() {
    // C bones.c:173-189: Amulet, Candelabrum, Bell, Book of the Dead always cursed.
    for kind in [
        ItemKindId::AMULET_OF_YENDOR,
        ItemKindId::CANDELABRUM_OF_INVOCATION,
        ItemKindId::BELL_OF_OPENING,
        ItemKindId::SPE_BOOK_OF_THE_DEAD,
    ] {
        for seed in 0..50u64 {
            let mut sim = SimulationWorld::new_with_seed(seed);
            sim.depth = 3;
            sim.arena.spawn_item(create_item_record(
                kind,
                ItemLocation::CarriedBy(sim.player_id),
                Buc::Blessed,
            ));
            let bones = sim.save_bones("test").unwrap();
            let name = nethacked_data::get_item_archetype(kind).name;
            let item = bones.items.iter().find(|i| i.name == name).unwrap();
            assert_eq!(item.buc, Buc::Cursed, "{kind:?} seed {seed}");
        }
    }
}

#[test]
fn test_bones_quest_artifact_takes_normal_curse_roll() {
    // C bones.c:291: quest artifacts are cursed only by the rn2(5) roll (about 4/5).
    let (mut cursed, mut kept) = (0, 0);
    for seed in 0..200u64 {
        let mut sim = SimulationWorld::new_with_seed(seed);
        sim.depth = 3;
        sim.arena.spawn_item(create_item_record(
            ItemKindId::ART_ORB_OF_FATE,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Blessed,
        ));
        let bones = sim.save_bones("test").unwrap();
        let orb = bones
            .items
            .iter()
            .find(|i| {
                i.name == nethacked_data::get_item_archetype(ItemKindId::ART_ORB_OF_FATE).name
            })
            .unwrap();
        match orb.buc {
            Buc::Cursed => cursed += 1,
            Buc::Blessed => kept += 1,
            other => panic!("unexpected {other:?}"),
        }
    }
    assert!(kept > 0, "quest artifact must sometimes keep its BUC");
    assert!(cursed > kept, "most rolls curse");
}

#[test]
fn test_player_nutrition_json_compat_and_negative() {
    // Saves written with the old u32 field (positive numbers) still load.
    let sim = SimulationWorld::new_with_seed(4242);
    let json = serde_json::to_string(&sim).expect("serialize");
    assert!(json.contains("\"player_nutrition\":900"));
    let restored: SimulationWorld = serde_json::from_str(&json).expect("positive loads");
    assert_eq!(restored.player_nutrition, 900);

    // Negative nutrition round-trips and maps to Fainting by C rules.
    let mut sim = sim;
    sim.player_nutrition = -50;
    let restored: SimulationWorld =
        serde_json::from_str(&serde_json::to_string(&sim).unwrap()).unwrap();
    assert_eq!(restored.player_nutrition, -50);
    assert_eq!(
        restored.hunger_state(),
        nethacked_sim::HungerState::Fainting
    );
    // C u.uhs is STARVED only on newuhs's death path (eat.c:3437), not for
    // a live hero below -(100 + 10 * ACURR(A_CON)).
    let con = sim.progress.attr_base[nethacked_sim::progress::A_CON];
    sim.player_nutrition = -(101 + 10 * con);
    assert_eq!(sim.hunger_state(), nethacked_sim::HungerState::Fainting);
}

/// Kill the configured class nemesis on the Quest goal level for `role` and
/// check that the quest state advances and the C artifact drops.
/// C: role.c urole table (nemesis +4, artifact +9).
fn quest_nemesis_kill_completes_for(role: &str, nemesis: &str, artifact: &str) {
    let mut sim = SimulationWorld::new_with_seed(889);
    sim.role_name = role.to_string();
    sim.quest_state.progress = nethacked_core::QuestProgress::Assigned;
    sim.current_branch = nethacked_types::BranchId::Quest;
    sim.depth = 3;
    let _ = sim.unpack_or_generate_level(nethacked_types::BranchId::Quest, 3);

    let nem_id = sim
        .arena
        .actors
        .iter()
        .find(|(_, a)| a.name == nemesis)
        .map(|(id, _)| id)
        .unwrap_or_else(|| panic!("{nemesis} should be present for {role}"));
    let nem_coord = sim.arena.actors.get(nem_id).unwrap().coord;
    let hero_coord = nem_coord.step(nethacked_types::Direction::West).unwrap();
    if let Some(p) = sim.arena.actors.get_mut(sim.player_id) {
        p.coord = hero_coord;
        p.level = 15;
    }
    let mut vorpal_rec = create_item_record(
        ItemKindId::ART_VORPAL_BLADE,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Blessed,
    );
    vorpal_rec.enchantment = 5;
    let vorpal = sim.arena.spawn_item(vorpal_rec);
    sim.set_uwep(Some(vorpal));
    // Basic in long sword, so the swing cannot miss (C's Valkyrie kit has none).
    sim.hero.skills.skills.insert(
        nethacked_types::Skill::LongSword,
        nethacked_types::SkillLevel::Basic,
    );
    if let Some(n) = sim.arena.actors.get_mut(nem_id) {
        n.hp = 1;
        n.ac = 0;
    }
    let events = sim.step_player_action(ActionAst::Move(nethacked_types::Direction::East));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, GameEvent::LogMessage { text }
            if text.contains(nemesis) && text.contains(artifact))),
        "{role}: nemesis defeat message missing"
    );
    assert_eq!(
        sim.quest_state.progress,
        nethacked_core::QuestProgress::NemesisDefeated
    );
    assert_eq!(
        sim.quest_state.artifact_location,
        nethacked_core::ArtifactLocation::DroppedOnFloor
    );
}

#[test]
fn test_quest_nemesis_kill_completes_rogue() {
    // C role.c:332 — Rogue nemesis is Master Assassin.
    quest_nemesis_kill_completes_for("Rogue", "Master Assassin", "Master Key of Thievery");
}

#[test]
fn test_quest_nemesis_kill_completes_tourist() {
    // C role.c:467 — Tourist nemesis is Master of Thieves.
    quest_nemesis_kill_completes_for(
        "Tourist",
        "Master of Thieves",
        "Platinum Yendorian Express Card",
    );
}

#[test]
fn test_quest_leader_spawned_per_role_matches_config() {
    // Leader species spawned on the Quest home level must carry the C leader name.
    for role in [
        "Valkyrie",
        "Wizard",
        "Barbarian",
        "Rogue",
        "Knight",
        "Monk",
        "Healer",
        "Tourist",
        "Archaeologist",
    ] {
        let cfg = nethacked_core::get_role_quest_config(role).unwrap();
        let mut sim = SimulationWorld::new_with_seed(5);
        sim.role_name = role.to_string();
        sim.current_branch = nethacked_types::BranchId::Quest;
        sim.depth = 1;
        let _ = sim.unpack_or_generate_level(nethacked_types::BranchId::Quest, 1);
        assert!(
            sim.arena
                .actors
                .iter()
                .any(|(_, a)| a.name == cfg.leader_name),
            "{role}: leader {} not spawned",
            cfg.leader_name
        );
    }
}

#[test]
fn test_quest_guardians_spawned_per_role_use_c_species() {
    for role in [
        "Valkyrie",
        "Wizard",
        "Barbarian",
        "Rogue",
        "Knight",
        "Monk",
        "Healer",
        "Tourist",
        "Archaeologist",
    ] {
        let cfg = nethacked_core::get_role_quest_config(role).unwrap();
        let mut sim = SimulationWorld::new_with_seed(5);
        sim.role_name = role.to_string();
        sim.current_branch = nethacked_types::BranchId::Quest;
        sim.depth = 1;
        let _ = sim.unpack_or_generate_level(nethacked_types::BranchId::Quest, 1);
        assert!(
            sim.arena
                .actors
                .iter()
                .any(|(_, a)| a.name == cfg.guardian_name),
            "{role}: guardian {} not spawned",
            cfg.guardian_name
        );
        assert!(
            !sim.arena
                .actors
                .iter()
                .any(|(_, a)| a.name == "quest guardian"),
            "{role}: generic guardian spawned"
        );
    }
}

/// Count hits of a fresh Valkyrie's first melee swing against a sturdy AC `ac` target
/// over many seeds.
fn valkyrie_first_swing_hits(ac: i32, seeds: u64) -> u64 {
    let mut hits = 0;
    for seed in 0..seeds {
        let mut sim = SimulationWorld::new_with_character(
            seed,
            CharacterConfig {
                role: RoleId::Valkyrie,
                ..CharacterConfig::default()
            },
        );
        // a monster of the first level may stand next to her
        let hero = sim.player_id;
        sim.arena.actors.retain(|id, _| id == hero);
        let p = sim.arena.actors.get(sim.player_id).unwrap().coord;
        let mc = Coord::new(p.x + 1, p.y).unwrap();
        let mon = ActorRecord {
            sex: None,
            species: None,
            name: "Dummy".into(),
            coord: mc,
            hp: 500,
            max_hp: 500,
            ac,
            level: 1,
            speed: 0,
            movement: 0,
            alignment: Alignment::Chaotic,
            intrinsics: Intrinsics::default(),
            is_player: false,
            is_dead: false,
            is_tame: false,
            tameness: 0,
            is_unique: false,
            abilities: Vec::new(),
            is_peaceful: false,
            mspec_used: 0,
            malign: 0,
            is_fleeing: false,
            is_cancelled: false,
            mon: Default::default(),
        };
        let mid = sim.arena.spawn_actor(mon);
        let events = sim.step_player_action(ActionAst::MeleeAttack(mc));
        if events
            .iter()
            .any(|e| matches!(e, GameEvent::AttackLanded { target, .. } if *target == mid))
        {
            hits += 1;
        }
    }
    hits
}

#[test]
fn test_fresh_valkyrie_to_hit_matches_c_basic_skill() {
    // Fresh Valkyrie: level 1, Luck 0, abon 0, spear (enchant from the actual
    // record) at Basic skill (weapon.c:1752 skill_init; weapon_hit_bonus 0).
    let sim = SimulationWorld::new_with_character(
        1,
        CharacterConfig {
            role: RoleId::Valkyrie,
            ..CharacterConfig::default()
        },
    );
    let w = sim.arena.items.get(sim.uwep().unwrap()).unwrap();
    let ench = w.enchantment as i32;
    let level = sim.arena.actors.get(sim.player_id).unwrap().level as i32;
    let lvl_skill = sim.hero.skills.skills[&nethacked_types::Skill::Spear];
    assert_eq!(lvl_skill, nethacked_types::SkillLevel::Basic);
    // C uhitm.c:365: tmp = 1 + abon(0) + AC 7 + level + Luck 0 + enchant + skill 0.
    let tmp = 1 + 7 + level + ench;
    assert_eq!(tmp, 9 + ench);
    // d20 < tmp: with tmp = 9 + ench the exact hit chance is (tmp - 1)/20.
    // AC 19 => tmp = 21 + ench >= 21: every swing hits (Unskilled -4 would miss d20 >= 17).
    assert_eq!(valkyrie_first_swing_hits(19, 200), 200);
    // AC 7: tmp = 9 + ench; some, but not all, of the swings hit.
    let hits = valkyrie_first_swing_hits(7, 400);
    let expect = 400.0 * f64::from(tmp - 1) / 20.0;
    assert!(
        (f64::from(hits as u32) - expect).abs() < 60.0,
        "hits {hits} vs expected ~{expect}"
    );
}

#[test]
fn test_initial_alignment_record_per_role_matches_c() {
    let roles = [
        (RoleId::Valkyrie, 0),
        (RoleId::Wizard, 0),
        (RoleId::Tourist, 0),
        (RoleId::Barbarian, 10),
        (RoleId::Rogue, 10),
        (RoleId::Knight, 10),
        (RoleId::Monk, 10),
        (RoleId::Healer, 10),
        (RoleId::Archaeologist, 10),
    ];

    for (role, expected_record) in roles {
        let sim = SimulationWorld::new_with_character(
            42,
            CharacterConfig {
                role,
                race: RaceId::Human,
                name: "Tester".to_string(),
                gender: Gender::Male,
                alignment: Alignment::Neutral,
                pettype: Default::default(),
            },
        );
        assert_eq!(
            sim.alignment_record, expected_record,
            "Role {role:?} should have initial alignment record {expected_record} matching NetHack C urole.initrecord"
        );
    }
}

#[test]
fn test_spawned_monsters_malign_matches_c_set_malign() {
    use nethacked_data::MonsterSpeciesId;

    // Lawful Knight hero
    let mut sim = SimulationWorld::new_with_character(
        101,
        CharacterConfig {
            role: RoleId::Knight,
            race: RaceId::Human,
            name: "Lancelot".to_string(),
            gender: Gender::Male,
            alignment: Alignment::Lawful,
            pettype: Default::default(),
        },
    );

    // Kobold: maligntyp = -2, always_hostile = true.
    // Crossaligned always_hostile (Lawful vs Chaotic): max(5, 2) = 5
    let kob_id = sim
        .spawn_monster_near(MonsterSpeciesId::KOBOLD, sim.level.stairs_up)
        .expect("spawn kobold");
    let kob = sim.arena.actors.get(kob_id).unwrap();
    assert_eq!(
        kob.malign, 5,
        "crossaligned always_hostile kobold malign should be 5"
    );

    // Goblin: maligntyp = -3, always_hostile = false.
    // Crossaligned (Lawful vs Chaotic): abs(mal) = 3
    let gob_id = sim
        .spawn_monster_near(MonsterSpeciesId::GOBLIN, sim.level.stairs_up)
        .expect("spawn goblin");
    let gob = sim.arena.actors.get(gob_id).unwrap();
    assert_eq!(
        gob.malign, 3,
        "crossaligned standard goblin malign should be 3"
    );

    // Shopkeeper: always_peaceful = true, maligntyp = 0.
    // Peaceful: -3 * max(5, 0) = -15
    let shk_id = sim
        .spawn_monster_near(MonsterSpeciesId::SHOPKEEPER, sim.level.stairs_up)
        .expect("spawn shopkeeper");
    let shk = sim.arena.actors.get(shk_id).unwrap();
    assert_eq!(
        shk.malign, -15,
        "always_peaceful shopkeeper malign should be -15"
    );

    // Chaotic Barbarian hero
    let mut sim_chaotic = SimulationWorld::new_with_character(
        102,
        CharacterConfig {
            role: RoleId::Barbarian,
            race: RaceId::Human,
            name: "Conan".to_string(),
            gender: Gender::Male,
            alignment: Alignment::Chaotic,
            pettype: Default::default(),
        },
    );

    // Kobold: maligntyp = -2, always_hostile = true.
    // Coaligned always_hostile (Chaotic vs Chaotic): 0
    let kob_chaotic_id = sim_chaotic
        .spawn_monster_near(MonsterSpeciesId::KOBOLD, sim_chaotic.level.stairs_up)
        .expect("spawn kobold for chaotic hero");
    let kob_chaotic = sim_chaotic.arena.actors.get(kob_chaotic_id).unwrap();
    assert_eq!(
        kob_chaotic.malign, 0,
        "coaligned always_hostile kobold malign should be 0"
    );
}

fn make_test_actor(
    name: &str,
    coord: Coord,
    alignment: Alignment,
    malign: i32,
    is_peaceful: bool,
    is_tame: bool,
) -> ActorRecord {
    ActorRecord {
        sex: None,
        species: None,
        name: name.into(),
        coord,
        hp: 50,
        max_hp: 50,
        ac: 0,
        level: 1,
        speed: 12,
        movement: 0,
        alignment,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_unique: false,
        is_dead: false,
        is_tame,
        tameness: if is_tame { 10 } else { 0 },
        abilities: Vec::new(),
        is_peaceful,
        mspec_used: 0,
        malign,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    }
}

/// C mon.c:3684-3694: the Tourist nemesis (Master of Thieves) is MS_LEADER but
/// not the hero's quest leader (`leader_m_id`) nor MS_NEMESIS, so killing it
/// applies neither the leader penalty nor the nemesis bonus, only `malign`.
#[test]
fn test_tourist_killing_master_of_thieves_only_applies_malign() {
    let mut sim = SimulationWorld::new_with_seed(42);
    sim.role_name = "Tourist".to_string();
    sim.alignment_record = 5;
    let favor = sim.divine_state.favor;
    let luck = sim.player_luck;
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let rec = make_test_actor(
        "Master of Thieves",
        p_coord.step(Direction::East).unwrap(),
        Alignment::Chaotic,
        -20,
        false,
        false,
    );
    let id = sim.arena.spawn_actor(rec);
    let mut events = Vec::new();
    sim.on_actor_killed(sim.player_id, id, &mut events);
    // 5 + malign(-20) = -15; no leader or nemesis adjustment.
    assert_eq!(sim.alignment_record, -15);
    assert!(!sim.quest_state.killed_leader);
    assert_eq!(sim.divine_state.favor, favor);
    // D1: a human not always hostile with malign <= 0 is a murder (mon.c:3646)
    assert_eq!(sim.player_luck, luck - 2);
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text == "You kill the Master of Thieves!")
    ));
    assert!(!events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("bad idea"))));
}

#[test]
fn test_kill_quest_leader_penalties_and_guardian_anger() {
    let mut sim = SimulationWorld::new_with_character(
        42,
        CharacterConfig {
            role: RoleId::Archaeologist,
            race: RaceId::Human,
            name: "Indiana".to_string(),
            gender: Gender::Male,
            alignment: Alignment::Neutral,
            pettype: Default::default(),
        },
    );
    // Archaeologist starts with alignment record 10, favor 5, luck 1 (C
    // set_wear: Helmet_on, the worn fedora, change_luck(1), do_wear.c:437)
    assert_eq!(sim.alignment_record, 10);
    assert_eq!(sim.divine_state.favor, 5);
    assert_eq!(sim.player_luck, 1);

    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let leader_c = p_coord.step(Direction::East).unwrap();
    let guardian_c = p_coord.step(Direction::West).unwrap();

    let leader_rec = make_test_actor(
        "Lord Carnarvon",
        leader_c,
        Alignment::Neutral,
        -20,
        true,
        false,
    );
    let leader_id = sim.arena.spawn_actor(leader_rec);

    let guardian_rec = make_test_actor("student", guardian_c, Alignment::Neutral, -9, true, false);
    let guardian_id = sim.arena.spawn_actor(guardian_rec);

    let mut events = Vec::new();
    sim.on_actor_killed(sim.player_id, leader_id, &mut events);

    // mon.c:3678:
    // lim = 10 + 0 / 200 = 10.
    // penalty = -(10 + 10 / 2) = -15.
    // adjalign(10, -15, 10) = -5.
    // anger_quest_guardians -> setmangry on the peaceful guardian: adjalign(-1) = -6.
    // leader.malign = -20: adjalign(-6, -20, 10) = -26.
    assert_eq!(sim.alignment_record, -26);
    assert_eq!(sim.divine_state.favor, -2); // 5 - 7 = -2
    assert_eq!(sim.player_luck, -10); // 1 - 20 clamped to -10
    assert!(sim.quest_state.killed_leader);

    // Guardian is angered; setmangry does not re-run set_malign, so it keeps
    // its peaceful malign (killing it later is still a penalty).
    let guardian = sim.arena.actors.get(guardian_id).unwrap();
    assert!(!guardian.is_peaceful);
    assert!(!guardian.is_tame);
    assert_eq!(guardian.malign, -9);

    // Check log message
    assert!(events.iter().any(
        |e| matches!(e, GameEvent::LogMessage { text } if text.contains("That was a bad idea..."))
    ));
}

#[test]
fn test_kill_quest_nemesis_bonus_conditioned_on_leader() {
    // Case 1: Leader NOT killed
    let mut sim1 = SimulationWorld::new_with_character(
        43,
        CharacterConfig {
            role: RoleId::Archaeologist,
            race: RaceId::Human,
            name: "Indy".to_string(),
            gender: Gender::Male,
            alignment: Alignment::Neutral,
            pettype: Default::default(),
        },
    );
    sim1.alignment_record = 5;
    sim1.quest_state.progress = nethacked_core::QuestProgress::Assigned;
    let p_coord = sim1.arena.actors.get(sim1.player_id).unwrap().coord;
    let nem_c = p_coord.step(Direction::East).unwrap();
    let nem_rec = make_test_actor(
        "Minion of Huhetotl",
        nem_c,
        Alignment::Chaotic,
        5,
        false,
        false,
    );
    let nem_id = sim1.arena.spawn_actor(nem_rec);
    let mut events1 = Vec::new();
    sim1.on_actor_killed(sim1.player_id, nem_id, &mut events1);
    // lim = 10. nem bonus = lim / 4 = 2.
    // adjalign(5, 2, 10) = 7.
    // adjalign(7, malign=5, 10) capped at lim=10 => 10.
    assert_eq!(sim1.alignment_record, 10);
    assert_eq!(
        sim1.quest_state.progress,
        nethacked_core::QuestProgress::NemesisDefeated
    );
    assert_eq!(
        sim1.quest_state.artifact_location,
        nethacked_core::ArtifactLocation::DroppedOnFloor
    );

    // Case 2: Leader WAS killed -> no nemesis alignment bonus
    let mut sim2 = SimulationWorld::new_with_character(
        44,
        CharacterConfig {
            role: RoleId::Archaeologist,
            race: RaceId::Human,
            name: "Indy2".to_string(),
            gender: Gender::Male,
            alignment: Alignment::Neutral,
            pettype: Default::default(),
        },
    );
    sim2.alignment_record = 0;
    sim2.quest_state.progress = nethacked_core::QuestProgress::Assigned;
    sim2.quest_state.killed_leader = true;
    let p_coord2 = sim2.arena.actors.get(sim2.player_id).unwrap().coord;
    let nem_c2 = p_coord2.step(Direction::East).unwrap();
    let nem_rec2 = make_test_actor(
        "Minion of Huhetotl",
        nem_c2,
        Alignment::Chaotic,
        5,
        false,
        false,
    );
    let nem_id2 = sim2.arena.spawn_actor(nem_rec2);
    let mut events2 = Vec::new();
    sim2.on_actor_killed(sim2.player_id, nem_id2, &mut events2);
    // No nemesis bonus! Only malign 5: adjalign(0, 5, 10) = 5.
    assert_eq!(sim2.alignment_record, 5);
}

#[test]
fn test_kill_quest_guardian_penalties() {
    let mut sim = SimulationWorld::new_with_character(
        0,
        CharacterConfig {
            role: RoleId::Archaeologist,
            race: RaceId::Human,
            name: "Indy3".to_string(),
            gender: Gender::Male,
            alignment: Alignment::Neutral,
            // the seed's rolls without a pet (makedog's draws, P1): the
            // peaceful's rn2(2) below is 0 (mon.c:3664)
            pettype: nethacked_data::PetType::None,
        },
    );
    sim.alignment_record = 10;
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let guardian_c = p_coord.step(Direction::East).unwrap();
    let guardian_rec = make_test_actor("student", guardian_c, Alignment::Neutral, -9, true, false);
    let guardian_id = sim.arena.spawn_actor(guardian_rec);

    let mut events = Vec::new();
    sim.on_actor_killed(sim.player_id, guardian_id, &mut events);

    // lim = 10. penalty = -(10 / 8) = -1.
    // adjalign(10, -1, 10) = 9.
    // malign -9: adjalign(9, -9, 10) = 0.
    assert_eq!(sim.alignment_record, 0);
    // The fedora's 1 (C set_wear, do_wear.c:437), then the same -4; D1: the
    // peaceful human student is a murder (-2, mon.c:3646) and a peaceful one
    // (-1 on rn2(2) == 0, mon.c:3664)
    assert_eq!(sim.player_luck, -6);
    assert_eq!(sim.divine_state.favor, 4); // 5 - 1 = 4
    assert!(events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("That was probably a bad idea..."))));
}

#[test]
fn test_kill_temple_priest_divine_protection_and_moloch_bonus() {
    let mut sim = SimulationWorld::new_with_character(
        45,
        CharacterConfig {
            role: RoleId::Knight,
            race: RaceId::Human,
            name: "Arthur".to_string(),
            gender: Gender::Male,
            alignment: Alignment::Lawful,
            pettype: Default::default(),
        },
    );
    sim.alignment_record = 5;
    sim.divine_protection = 7;

    // Coaligned temple priest
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    let priest_rec = make_test_actor(
        "priest",
        p_coord.step(Direction::East).unwrap(),
        Alignment::Lawful,
        -9,
        true,
        false,
    );
    let priest_id = sim.arena.spawn_actor(priest_rec);
    let mut events = Vec::new();
    sim.on_actor_killed(sim.player_id, priest_id, &mut events);
    // Coaligned priest: adjalign(-2), divine protection wiped to 0
    // 5 - 2 = 3. malign -9 => 3 - 9 = -6.
    assert_eq!(sim.alignment_record, -6);
    assert_eq!(sim.divine_protection, 0);

    // Crossaligned High Priest of Moloch
    let priest_moloch = make_test_actor(
        "High Priest of Moloch",
        p_coord.step(Direction::West).unwrap(),
        Alignment::Chaotic,
        20,
        false,
        false,
    );
    let moloch_id = sim.arena.spawn_actor(priest_moloch);
    let mut events2 = Vec::new();
    sim.on_actor_killed(sim.player_id, moloch_id, &mut events2);
    // Crossaligned priest: +2. Moloch high priest: +lim/4 (+2).
    // record before was -6. -6 + 2 + 2 = -2.
    // Then malign (+20): -2 + 20 capped at lim=10 => 10.
    assert_eq!(sim.alignment_record, 10);
}

#[test]
fn test_kill_tame_pet_and_peaceful_monster() {
    let mut sim = SimulationWorld::new_with_character(
        46,
        CharacterConfig {
            role: RoleId::Rogue,
            race: RaceId::Human,
            name: "Sneak".to_string(),
            gender: Gender::Male,
            alignment: Alignment::Chaotic,
            pettype: Default::default(),
        },
    );
    sim.alignment_record = 10;
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;

    // Tame pet
    let pet_rec = make_test_actor(
        "little dog",
        p_coord.step(Direction::East).unwrap(),
        Alignment::Chaotic,
        -3,
        true,
        true,
    );
    let pet_id = sim.arena.spawn_actor(pet_rec);

    let mut events = Vec::new();
    sim.on_actor_killed(sim.player_id, pet_id, &mut events);
    // Tame pet: adjalign(-15), malign -3 => 10 - 15 - 3 = -8.
    assert_eq!(sim.alignment_record, -8);
    assert!(events.iter().any(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("rumble of distant thunder"))));

    // Peaceful monster
    let peace_rec = make_test_actor(
        "watchman",
        p_coord.step(Direction::West).unwrap(),
        Alignment::Neutral,
        -5,
        true,
        false,
    );
    let peace_id = sim.arena.spawn_actor(peace_rec);

    let mut events2 = Vec::new();
    sim.on_actor_killed(sim.player_id, peace_id, &mut events2);
    // Peaceful monster: adjalign(-5), malign -5 => -8 - 5 - 5 = -18.
    assert_eq!(sim.alignment_record, -18);
}

/// X1c: a new light has `spe` 1 and `lamplit` 0 (mkobj.c:989-1009); lighting
/// and extinguishing flip `lamplit` and never touch `enchantment`.
// A lit candle's range is 2 (light.c candle_light_range, one candle): it widens the hero's sight in the dark.
fn light_toggles_lamplit(kind: ItemKindId, word: &str, widens: bool) {
    // C use_lamp
    let (on, off) = match word {
        "candle" => (
            "Your candle's flame burns brightly!",
            "You snuff out your candle.",
        ),
        "lantern" => ("Your lantern is now on.", "Your lantern is now off."),
        _ => ("Your lamp is now on.", "Your lamp is now off."),
    };
    let mut sim = SimulationWorld::new_with_seed(42);
    sim.level.is_dark = true;
    let (dark, _) = sim.compute_perception();
    let it = sim.arena.spawn_item(create_item_record(
        kind,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    sim.arena.items.get_mut(it).unwrap().enchantment = 1;
    assert!(!sim.arena.items[it].obj.lamplit);
    assert_eq!(
        sim.compute_perception().0.len(),
        dark.len(),
        "{word} born dark"
    );
    let idx = |s: &SimulationWorld| {
        s.arena
            .items_carried_by(s.player_id)
            .iter()
            .position(|&id| id == it)
            .unwrap()
    };
    let i = idx(&sim);
    let ev = sim.step_player_action(ActionAst::Apply(i));
    assert!(ev
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text == on)));
    assert!(sim.arena.items[it].obj.lamplit);
    assert_eq!(sim.arena.items[it].enchantment, 1);
    assert_eq!(sim.compute_perception().0.len() > dark.len(), widens);
    // the state survives a save and restore
    let json = serde_json::to_string(&sim).unwrap();
    let mut back: SimulationWorld = serde_json::from_str(&json).unwrap();
    assert!(back.arena.items[it].obj.lamplit);
    assert_eq!(back.compute_perception().0.len() > dark.len(), widens);
    let i = idx(&back);
    let ev = back.step_player_action(ActionAst::Apply(i));
    assert!(ev
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text == off)));
    assert!(!back.arena.items[it].obj.lamplit);
    assert_eq!(back.arena.items[it].enchantment, 1);
    assert_eq!(back.compute_perception().0.len(), dark.len());
}

#[test]
fn t22_apply_asks_the_kind_not_the_name() {
    // apply.c doapply switches on `otyp`; a record named otherwise is still a candle,
    // and an item with "lamp" in its name that is no lamp is not one
    let mut sim = SimulationWorld::new_with_seed(42);
    let mk = |sim: &mut SimulationWorld, kind: ItemKindId, name: &str| {
        let id = sim.arena.spawn_item(create_item_record(
            kind,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Uncursed,
        ));
        sim.arena.items.get_mut(id).unwrap().name = name.to_string();
        id
    };
    let candle = mk(&mut sim, ItemKindId::WAX_CANDLE, "ye olde light");
    let apply = |sim: &mut SimulationWorld, id| {
        let i = sim
            .arena
            .items_carried_by(sim.player_id)
            .iter()
            .position(|&c| c == id)
            .unwrap();
        sim.step_player_action(ActionAst::Apply(i))
    };
    let ev = apply(&mut sim, candle);
    assert!(sim.arena.items[candle].obj.lamplit);
    assert!(ev
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text } if text == "Your candle's flame burns brightly!")));
}

#[test]
fn x1c_oil_lamp_is_born_dark_and_apply_toggles_lamplit() {
    light_toggles_lamplit(ItemKindId::OIL_LAMP, "lamp", true);
}

#[test]
fn x1c_lantern_and_magic_lamp_toggle_lamplit() {
    light_toggles_lamplit(ItemKindId::BRASS_LANTERN, "lantern", true);
    light_toggles_lamplit(ItemKindId::MAGIC_LAMP, "lamp", true);
}

#[test]
fn x1c_candle_is_born_dark_and_apply_toggles_lamplit() {
    light_toggles_lamplit(ItemKindId::WAX_CANDLE, "candle", true);
}
