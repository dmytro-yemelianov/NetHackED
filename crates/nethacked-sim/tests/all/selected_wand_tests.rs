//! Backend selected-wand fixtures; accepted public regression helpers reused below.
use nethacked_arena::{ActorId, ActorSex, ActorSpecies, ItemDefinition, ItemId, ItemLocation};
use nethacked_data::{CharacterConfig, ItemKindId as I, MonsterSpeciesId as M, RoleId, Ruleset};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Buc, Coord, Direction, Tile, COLNO, ROWNO};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::{collections::HashSet, sync::Arc};

const HERO: Coord = Coord::new_unchecked(20, 10);

fn api1_canonical_save(w: &SimulationWorld) -> Vec<u8> {
    let value: serde_json::Value = serde_json::from_str(&w.to_save_json().unwrap()).unwrap();
    serde_json::to_vec(&value).unwrap()
}

#[test]
fn api1_positive_boundaries_preserve_selected_generation_recharges_and_no_charge_draw() {
    // F14: source literals, including old-save values above SPE_LIM99.
    for custom in [false, true] {
        for (charge, post) in [(1, 0), (99, 98), (127, 126)] {
            let mut w = identity_world(identity_rules());
            let first = spawn(&mut w, I::WAN_FIRE, 7, Buc::Uncursed);
            let chosen = spawn(&mut w, I::WAN_FIRE, charge, Buc::Uncursed);
            if custom {
                w.arena.items[chosen].definition = Some(ItemDefinition::Custom("pack rod".into()));
                w.arena.items[chosen].name = "Pack ROD".into();
            }
            w.arena.items[chosen].recharged = 3;
            ready(&mut w);
            let first_record = w.arena.items[first].clone();
            let mut expected_record = w.arena.items[chosen].clone();
            expected_record.enchantment = post;
            let rng = w.rng.clone(); // An empty beam draws nothing; the turn does.
            let t0 = w.scheduler.turn;
            let mut action = selected(&w, chosen, true);
            if let ActionAst::ZapSelectedWand { energy, .. } = &mut action {
                *energy = 6;
            }
            let mut restored = SimulationWorld::from_save_json(
                &w.to_save_json().unwrap(),
                w.ruleset.clone(),
                &w.ruleset_ref,
            )
            .unwrap();
            let events = w.step_player_action(action.clone());
            assert_eq!(events, restored.step_player_action(action));
            let expected_path: Vec<_> =
                (4..10).rev().map(|y| Coord::new_unchecked(20, y)).collect();
            assert_eq!(
                events,
                vec![
                    GameEvent::BeamPropagated {
                        path: expected_path
                    },
                    GameEvent::TurnAdvanced { turn: 1 }
                ]
            );
            assert_eq!(w.rng, after_turns(&rng, &w, t0));
            assert_eq!(w.scheduler.turn, 1);
            assert_eq!(w.scheduler.hero_energy, 12);
            assert_eq!(w.arena.items[first], first_record);
            assert_eq!(w.arena.items[chosen], expected_record);
            assert_eq!(api1_canonical_save(&w), api1_canonical_save(&restored));
            assert_eq!(w.rng, restored.rng);
        }
    }
}

#[test]
fn api1_active_cached_signed_oldsave_roundtrip_and_public_continuation() {
    let mut original = identity_world(identity_rules());
    let mut active = Vec::new();
    let mut cached = Vec::new();
    // Negative boundary and over-normal positive boundary must not be clamped.
    for charge in [-128, -1, 0, 1, 99, 127] {
        let id = spawn(&mut original, I::WAN_FIRE, charge, Buc::Uncursed);
        original.arena.items[id].recharged = 3;
        active.push((id, charge));
        let cached_id = spawn(&mut original, I::WAN_FIRE, charge, Buc::Uncursed);
        let mut record = original.arena.items.remove(cached_id).unwrap();
        record.location = ItemLocation::Floor(HERO);
        record.recharged = 3;
        cached.push((cached_id, record));
    }
    original.stored_levels.push((
        (BranchId::DungeonsOfDoom, 8),
        nethacked_sim::world::StoredLevel {
            level: original.level.clone(),
            monsters: vec![],
            items: cached,
            unpaid_items: vec![],
        },
    ));
    ready(&mut original);
    for oldsave in [false, true] {
        let mut wire: serde_json::Value =
            serde_json::from_str(&original.to_save_json().unwrap()).unwrap();
        if oldsave {
            // Strip only optional identity keys from the native save.
            // Existing S1 setup and assertions remain untouched.
            fn strip(value: &mut serde_json::Value) {
                match value {
                    serde_json::Value::Object(map) => {
                        map.remove("definition");
                        for child in map.values_mut() {
                            strip(child);
                        }
                    }
                    serde_json::Value::Array(array) => {
                        for child in array {
                            strip(child);
                        }
                    }
                    _ => {}
                }
            }
            strip(&mut wire);
        }
        let mut direct = SimulationWorld::from_save_json(
            &wire.to_string(),
            original.ruleset.clone(),
            &original.ruleset_ref,
        )
        .unwrap();
        let roundtrip: serde_json::Value =
            serde_json::from_str(&direct.to_save_json().unwrap()).unwrap();
        assert_eq!(roundtrip, wire);
        assert_eq!(direct.rng, original.rng);
        for ((id, charge), (_, record)) in active.iter().zip(&direct.stored_levels[0].1.items) {
            assert_eq!(direct.arena.items[*id].enchantment, *charge);
            assert_eq!(record.enchantment, *charge);
            assert_eq!(record.recharged, 3);
            assert_eq!(direct.arena.items[*id].recharged, 3);
            assert_eq!(direct.arena.items[*id].definition.is_none(), oldsave);
            assert_eq!(record.definition.is_none(), oldsave);
        }
        let cached_before = serde_json::to_value(&direct.stored_levels).unwrap();
        let mut restored = SimulationWorld::from_save_json(
            &direct.to_save_json().unwrap(),
            direct.ruleset.clone(),
            &direct.ruleset_ref,
        )
        .unwrap();
        // Cached objects are absent from the carried snapshot and cannot be selected.
        assert_eq!(direct.arena.items_carried_by(direct.player_id).len(), 6);
        for (index, expected) in [(3, 0), (4, 98), (5, 126)] {
            let id = active[index].0;
            let rng = direct.rng.clone();
            let t0 = direct.scheduler.turn;
            let turn = direct.scheduler.turn;
            let mut action = selected(&direct, id, true);
            if let ActionAst::ZapSelectedWand { energy, .. } = &mut action {
                *energy = 6;
            }
            assert_eq!(
                direct.step_player_action(action.clone()),
                restored.step_player_action(action)
            );
            assert_eq!(direct.arena.items[id].enchantment, expected);
            assert_eq!(direct.arena.items[id].recharged, 3);
            assert_eq!(direct.rng, after_turns(&rng, &direct, t0));
            assert_eq!(direct.rng, restored.rng);
            assert_eq!(direct.scheduler.turn, turn + 1);
            assert_eq!(direct.scheduler.hero_energy, 12);
            assert_eq!(api1_canonical_save(&direct), api1_canonical_save(&restored));
            assert_eq!(
                serde_json::to_value(&direct.stored_levels).unwrap(),
                cached_before
            );
            restored = SimulationWorld::from_save_json(
                &restored.to_save_json().unwrap(),
                restored.ruleset.clone(),
                &restored.ruleset_ref,
            )
            .unwrap();
        }
        for (id, charge) in &active[..3] {
            assert_eq!(direct.arena.items[*id].enchantment, *charge);
        }
        let rng = direct.rng.clone();
        let t0 = direct.scheduler.turn;
        assert_eq!(
            direct.step_player_action(ActionAst::Wait),
            restored.step_player_action(ActionAst::Wait)
        );
        assert_eq!(direct.rng, after_turns(&rng, &direct, t0));
        assert_eq!(direct.rng, restored.rng);
        assert_eq!(api1_canonical_save(&direct), api1_canonical_save(&restored));
        assert_eq!(
            serde_json::to_value(&direct.stored_levels).unwrap(),
            cached_before
        );
    }
}

#[path = "support/turn.rs"]
mod turn;

/// The model `rng` advanced by the quiet hero turns `w` ran since `t0`.
fn after_turns(rng: &ChaCha8Rng, w: &SimulationWorld, t0: u64) -> ChaCha8Rng {
    let mut rng = rng.clone();
    turn::hero_turns(&mut rng, w, t0, w.scheduler.turn - t0);
    rng
}

fn rules() -> Ruleset {
    let mut rs = (*Ruleset::vanilla()).clone();
    for d in &mut rs.monsters {
        d.frequency = 0;
    }
    let d = rs
        .monsters
        .iter_mut()
        .find(|d| d.id == Some(M::GIANT_ANT))
        .unwrap();
    d.id = None;
    d.name = "Owned candidate".into();
    d.glyph = 'c';
    d.frequency = 1;
    d.difficulty = 1;
    d.level = 2;
    d.sample_hp = true;
    d.speed = 0;
    d.flags = vec!["animal".into(), "female".into()];
    d.gen_flags = vec![];
    d.always_hostile = true;
    d.peaceful_by_default = false;
    d.m2_race = None;
    d.maligntyp = 0;
    d.is_unique = false;
    d.abilities.clear();
    rs.items
        .iter_mut()
        .find(|d| d.id == Some(I::WAN_CREATE_MONSTER))
        .unwrap()
        .name = "Owned rod".into();
    rs.roles
        .iter_mut()
        .find(|d| d.id == RoleId::Healer)
        .unwrap()
        .name = "Owned profession".into();
    rs.monsters
        .iter_mut()
        .find(|d| d.id == Some(M::HEALER))
        .unwrap()
        .name = "Owned original healer".into();
    rs.reindex();
    rs
}

fn world(rs: Ruleset, seed: u64) -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Healer,
        ..Default::default()
    };
    let mut w = SimulationWorld::new_with_character_and_ruleset(
        seed,
        config,
        Arc::new(rs),
        nethacked_data::ruleset::RulesetRef::vanilla(),
    );
    // known types: the lines name them, not their looks
    for kind in [I::WAN_FIRE, I::WAN_CREATE_MONSTER] {
        w.set_oc_name_known(kind, true);
    }
    w.arena.actors.retain(|id, _| id == w.player_id);
    w.arena.items.clear();
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.recompute_hero_ac();
    w.set_uwep(None);
    w.unpaid_items.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    let hero = &mut w.arena.actors[w.player_id];
    hero.coord = HERO;
    hero.level = 2;
    hero.hp = 1000;
    hero.max_hp = 1000;
    w.hero_props = Default::default(); // no speed
    w.current_branch = BranchId::DungeonsOfDoom;
    w.depth = 7;
    w.scheduler.hero_energy = 12;
    w.scheduler.hero_speed = 12;
    w.scheduler.turn = 0;
    let mut wand = w
        .ruleset
        .create_item_record(
            "Owned rod",
            ItemLocation::CarriedBy(w.player_id),
            Buc::Uncursed,
        )
        .unwrap();
    wand.enchantment = 3;
    w.arena.spawn_item(wand);
    // C attrib.c AVAL: at the cap a zap's exercise(A_WIS) draws nothing
    w.progress.attr_exercise[nethacked_sim::Attr::Wis.index()] = 50;
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    turn::quiet(&mut w);
    w.moveloop.debug_mongen = false; // C makemon makes nothing under it
    w
}
fn save(w: &SimulationWorld) -> serde_json::Value {
    serde_json::from_str(&w.to_save_json().unwrap()).unwrap()
}
fn load(w: &SimulationWorld) -> SimulationWorld {
    SimulationWorld::from_save_json(
        &w.to_save_json().unwrap(),
        w.ruleset.clone(),
        &w.ruleset_ref,
    )
    .unwrap()
}
/// The monsters in the order of their births (the arena fills old gaps first).
fn actors(w: &SimulationWorld) -> Vec<(ActorId, nethacked_arena::ActorRecord)> {
    let others = w.arena.actors.iter().filter(|(id, _)| *id != w.player_id);
    let mut others: Vec<_> = others.map(|(id, a)| (id, a.clone())).collect();
    others.sort_by_key(|(_, a)| a.mon.birth);
    others
}
// Independent perimeter construction; source y-major ring order, no production rings/goodpos calls.
fn shuffled(rng: &mut ChaCha8Rng, max: i32) -> Vec<Coord> {
    let mut result = Vec::new();
    for radius in 1..=max {
        let mut ring = Vec::new();
        for dy in -radius..=radius {
            let xs: Vec<i32> = if dy.abs() == radius {
                (-radius..=radius).collect()
            } else {
                vec![-radius, radius]
            };
            for dx in xs {
                let (x, y) = (20 + dx, 10 + dy);
                if x > 0 && x < COLNO as i32 && y >= 0 && y < ROWNO as i32 {
                    ring.push(Coord::new_unchecked(x as usize, y as usize));
                }
            }
        }
        for index in 0..ring.len().saturating_sub(1) {
            let offset = rng.random_range(0..(ring.len() - index) as u32) as usize;
            ring.swap(index, index + offset);
        }
        result.extend(ring);
    }
    result
}
fn placement(rng: &mut ChaCha8Rng, legal: impl Fn(Coord, bool) -> bool) -> Option<Coord> {
    for scary in [true, false] {
        let near = shuffled(rng, 3);
        if let Some(c) = near.iter().find(|&&c| legal(c, scary)) {
            return Some(*c);
        }
        let all = shuffled(rng, 80);
        if let Some(c) = all.into_iter().skip(near.len()).find(|&c| legal(c, scary)) {
            return Some(c);
        }
    }
    None
}
fn count(rng: &mut ChaCha8Rng) -> u32 {
    if rng.random_range(0..23u32) != 0 {
        1
    } else {
        rng.random_range(0..7u32) + 2
    }
}
fn seed_for(quantity: u32) -> u64 {
    (0..10000)
        .find(|&seed| count(&mut ChaCha8Rng::seed_from_u64(seed)) == quantity)
        .unwrap()
}
fn hp(rng: &mut ChaCha8Rng) -> u32 {
    let sum: u32 = (0..3).map(|_| rng.random_range(1..=8u32)).sum();
    sum + u32::from(sum == 3)
}
fn initialize(rng: &mut ChaCha8Rng, attempts: u32) -> u32 {
    for _ in 0..attempts {
        let _ = rng.random_range(0..1u32);
    }
    let _ = rng.random_range(1..=2u32);
    let hp = hp(rng);
    belongings(rng);
    hp
}
/// What it carries, and the saddle it might wear (C makemon.c:1440-1459).
fn belongings(rng: &mut ChaCha8Rng) {
    // m_initinv: an animal uses no items, whatever comes up
    let _ = rng.random_range(0..50u32);
    let _ = rng.random_range(0..100u32);
    let _ = rng.random_range(0..100u32);
}
fn allocations(rng: &mut ChaCha8Rng, quantity: usize) {
    for _ in 0..quantity {
        let _ = rng.random_range(0..12u32);
    }
}

#[test]
fn selected_create_count_one_two_eight_preserves_native_draw_and_scheduler_order() {
    for quantity in [1, 2, 8] {
        let mut w = world(rules(), seed_for(quantity));
        w.arena.items.clear();
        let nonwand = spawn(&mut w, I::DAGGER, 0, Buc::Uncursed);
        let first = spawn(&mut w, I::WAN_FIRE, 7, Buc::Uncursed);
        let chosen = spawn(&mut w, I::WAN_CREATE_MONSTER, 2, Buc::Uncursed);
        let carried = w.arena.items_carried_by(w.player_id);
        let records = [nonwand, first, chosen].map(|id| w.arena.items[id].clone());
        for (&id, record) in carried.iter().zip(records) {
            w.arena.items[id] = record;
        }
        let [nonwand, first, chosen] = carried.as_slice() else {
            panic!("expected complete three-item snapshot");
        };
        let (nonwand, first, chosen) = (*nonwand, *first, *chosen);
        assert_eq!(
            w.arena.items[nonwand].class,
            nethacked_types::ItemClass::Weapon
        );
        assert_eq!(
            selected(&w, chosen, true),
            ActionAst::ZapSelectedWand {
                item_index: 2,
                expected_item: Some(chosen),
                dir: Direction::North,
                energy: 999,
            }
        );
        let action = selected(&w, chosen, true);
        let mut restored = load(&w);
        assert_eq!(save(&w), save(&restored));
        assert_eq!(w.rng, restored.rng);
        let mut oracle = w.rng.clone();
        let t0 = w.scheduler.turn;
        assert_eq!(count(&mut oracle), quantity);
        let mut occupied = HashSet::new();
        occupied.insert(HERO);
        let mut expected = Vec::new();
        for _ in 0..quantity {
            let c = placement(&mut oracle, |c, _| !occupied.contains(&c)).unwrap();
            occupied.insert(c);
            expected.push((c, initialize(&mut oracle, 1)));
        }
        allocations(&mut oracle, quantity as usize);
        let turn = w.scheduler.turn;
        let events = w.step_player_action(action.clone());
        assert_eq!(events, restored.step_player_action(action));
        assert!(!events
            .iter()
            .any(|event| matches!(event, GameEvent::BeamPropagated { .. })));
        assert_eq!(save(&w), save(&restored));
        let actual = actors(&w);
        assert_eq!(actual.len(), quantity as usize); // No selected group flag in this leader/turn fixture
        for ((_, actor), (coord, hp)) in actual.iter().zip(expected) {
            assert_eq!(
                (actor.coord, actor.level, actor.hp, actor.max_hp),
                (coord, 3, hp, hp)
            );
            assert_eq!(actor.name, "Owned candidate");
            assert_eq!(
                actor.species,
                Some(ActorSpecies::Custom("owned candidate".into()))
            );
            assert_eq!(actor.sex, Some(ActorSex::Female));
            assert!(!actor.is_peaceful);
            assert_eq!(actor.movement, 0);
        }
        assert_eq!(w.rng, after_turns(&oracle, &w, t0));
        assert_eq!(w.scheduler.turn, turn + 1);
        assert_eq!(w.scheduler.hero_energy, 12);
        assert_eq!(w.arena.items[chosen].enchantment, 1);
        assert_eq!(w.arena.items[first].enchantment, 7);
        let mut next = load(&w);
        assert_eq!(
            w.step_player_action(ActionAst::Wait),
            next.step_player_action(ActionAst::Wait)
        );
        assert_eq!(save(&w), save(&next));
    }
}

fn identity_rules() -> Ruleset {
    let mut rules = (*Ruleset::vanilla()).clone();
    for m in &mut rules.monsters {
        m.frequency = 0;
    }
    let m = rules
        .monsters
        .iter_mut()
        .find(|m| m.id == Some(M::GIANT_ANT))
        .unwrap();
    m.name = "Owned candidate".into();
    m.frequency = 1;
    m.difficulty = 1;
    m.level = 1;
    m.sample_hp = false;
    m.base_hp = 71;
    m.max_hp = 83;
    m.speed = 0;
    m.gen_flags.clear();
    m.abilities.clear();
    let def = rules
        .items
        .iter_mut()
        .find(|d| d.id == Some(I::WAN_CREATE_MONSTER))
        .unwrap();
    def.name = "Owned rod".into();
    let mut custom = def.clone();
    custom.id = None;
    custom.name = "Pack ROD".into();
    rules.items.push(custom);
    rules.reindex();
    rules
}

fn identity_world(rules: Ruleset) -> SimulationWorld {
    let mut world = SimulationWorld::new_with_character_and_ruleset(
        33,
        CharacterConfig::default(),
        Arc::new(rules),
        nethacked_data::ruleset::RulesetRef::vanilla(),
    );
    world.arena.actors.retain(|id, _| id == world.player_id);
    world.arena.items.clear();
    world.setworn(None, nethacked_sim::ALL_WORN);
    world.set_dressing(None);
    world.recompute_hero_ac();
    world.set_uwep(None);
    world.unpaid_items.clear();
    world.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    world.arena.actors[world.player_id].coord = HERO;
    world.arena.actors[world.player_id].level = 2;
    world.arena.actors[world.player_id].hp = 1000;
    world.arena.actors[world.player_id].max_hp = 1000;
    world.scheduler.turn = 0;
    world.scheduler.hero_energy = 12;
    world.scheduler.hero_speed = 12;
    world.depth = 7;
    // C attrib.c AVAL: at the cap a zap's exercise(A_WIS) draws nothing
    world.progress.attr_exercise[nethacked_sim::Attr::Wis.index()] = 50;
    world.rng = ChaCha8Rng::seed_from_u64(33);
    turn::quiet(&mut world);
    world.moveloop.debug_mongen = false; // C makemon makes nothing under it
    world
}

fn identity_wand(w: &mut SimulationWorld, custom: bool, display: &str) -> ItemId {
    let mut item = if custom {
        w.ruleset
            .create_item_record(
                "pack rod",
                ItemLocation::CarriedBy(w.player_id),
                Buc::Uncursed,
            )
            .unwrap()
    } else {
        w.ruleset
            .create_item_record_by_id(
                I::WAN_CREATE_MONSTER,
                ItemLocation::CarriedBy(w.player_id),
                Buc::Uncursed,
            )
            .unwrap()
    };
    item.name = display.into();
    item.enchantment = 2;
    w.arena.spawn_item(item)
}

fn spawn(w: &mut SimulationWorld, kind: I, charge: i8, buc: Buc) -> ItemId {
    let mut item = w
        .ruleset
        .create_item_record_by_id(kind, ItemLocation::CarriedBy(w.player_id), buc)
        .unwrap();
    item.enchantment = charge;
    w.arena.spawn_item(item)
}
fn selected(w: &SimulationWorld, id: ItemId, token: bool) -> ActionAst {
    ActionAst::ZapSelectedWand {
        item_index: w
            .arena
            .items_carried_by(w.player_id)
            .iter()
            .position(|&current| current == id)
            .unwrap()
            .try_into()
            .unwrap(),
        expected_item: token.then_some(id),
        dir: Direction::North,
        energy: 999,
    }
}
fn ready(w: &mut SimulationWorld) {
    // Reconcile through the public no-time path before taking the snapshot.
    assert_eq!(
        w.step_player_action(ActionAst::CancelZapSelection),
        vec![GameEvent::LogMessage {
            text: "Never mind.".into()
        }]
    );
    assert!(!w.arena.actors[w.player_id].is_dead);
    assert_eq!(w.hero.afflictions.transient.helpless, 0);
    assert!(w.dressing().is_none());
    assert_eq!(w.scheduler.hero_energy, 12);
}
fn no_time(w: &mut SimulationWorld, action: ActionAst, message: &str) {
    ready(w);
    let before = save(w);
    let rng = w.rng.clone();
    let t0 = w.scheduler.turn;
    let events = w.step_player_action(action);
    assert_eq!(
        events,
        vec![GameEvent::LogMessage {
            text: message.into()
        }]
    );
    assert_eq!(w.rng, after_turns(&rng, w, t0));
    let mut after = save(w);
    // Event recording is the only permitted canonical-world difference.
    assert_ne!(after["event_log"], before["event_log"]);
    after["event_log"] = before["event_log"].clone();
    assert_eq!(after, before);
}

#[test]
fn cancellation_two_charged_wands_has_only_exact_log() {
    let mut w = identity_world(identity_rules());
    spawn(&mut w, I::WAN_FIRE, 5, Buc::Uncursed);
    identity_wand(&mut w, false, "Owned rod");
    no_time(&mut w, ActionAst::CancelZapSelection, "Never mind.");
}

#[test]
fn range_token_class_and_identity_refusals_are_ordered_and_no_time() {
    let mut w = identity_world(identity_rules());
    let nonwand = spawn(&mut w, I::DAGGER, 0, Buc::Uncursed);
    let first = spawn(&mut w, I::WAN_FIRE, 5, Buc::Uncursed);
    let chosen = identity_wand(&mut w, false, "Owned rod");
    w.arena.items[nonwand].definition = Some(ItemDefinition::Custom("missing".into()));
    for index in [3, u32::MAX] {
        no_time(
            &mut w,
            ActionAst::ZapSelectedWand {
                item_index: index,
                expected_item: Some(first),
                dir: Direction::East,
                energy: 6,
            },
            "You don't have that object.",
        );
    }
    let nonwand_action = selected(&w, nonwand, true);
    no_time(&mut w, nonwand_action, "That is a silly thing to zap.");
    let mut wrong_token = selected(&w, nonwand, true);
    if let ActionAst::ZapSelectedWand { expected_item, .. } = &mut wrong_token {
        *expected_item = Some(chosen);
    }
    no_time(&mut w, wrong_token, "You don't have that object.");
    for key in [
        ItemDefinition::Vanilla("UNKNOWN_SYMBOL".into()),
        ItemDefinition::Custom("missing key".into()),
        ItemDefinition::Vanilla("WAN_CREATE_MONSTER".into()),
    ] {
        w.arena.items[chosen].definition = Some(key.clone());
        if key == ItemDefinition::Vanilla("WAN_CREATE_MONSTER".into()) {
            let mut rs = (*w.ruleset).clone();
            rs.items.retain(|d| d.id != Some(I::WAN_CREATE_MONSTER));
            rs.reindex();
            w.ruleset = Arc::new(rs);
        }
        let witness = w
            .ruleset
            .monster_by_id(M::GIANT_ANT)
            .unwrap()
            .create_record_with_hp(Coord::new_unchecked(21, 10), 77, 77, 1);
        w.arena.spawn_actor(witness);
        w.level
            .set_tile(Coord::new_unchecked(22, 10), Tile::Pool { frozen: false });
        let action = selected(&w, chosen, true);
        no_time(
            &mut w,
            action,
            "You cannot zap that wand: its definition is unavailable.",
        );
    }
}

#[test]
fn indirect_floor_moved_deleted_recycled_and_reordered_tokens_never_choose_first_wand() {
    for mode in [
        "container",
        "floor",
        "moved",
        "deleted",
        "recycled",
        "reordered",
    ] {
        let mut w = identity_world(identity_rules());
        let first = spawn(&mut w, I::WAN_FIRE, 5, Buc::Uncursed);
        let chosen = identity_wand(&mut w, false, "Owned rod");
        let records = [first, chosen].map(|id| w.arena.items[id].clone());
        let carried = w.arena.items_carried_by(w.player_id);
        for (&id, record) in carried.iter().zip(records) {
            w.arena.items[id] = record;
        }
        let (first, chosen) = (carried[0], carried[1]);
        let action = selected(&w, chosen, true);
        match mode {
            "container" => w.arena.items[chosen].location = ItemLocation::InContainer(first),
            "floor" => w.arena.items[chosen].location = ItemLocation::Floor(HERO),
            "moved" => w.arena.items[chosen].location = ItemLocation::Limbo,
            "deleted" => {
                w.arena.items.remove(chosen);
            }
            "recycled" => {
                w.arena.items.remove(chosen);
                let replacement = identity_wand(&mut w, false, "Owned rod");
                assert_ne!(replacement, chosen);
                assert_eq!(w.arena.items_carried_by(w.player_id).len(), 2);
            }
            "reordered" => {
                w.arena.items[first].location = ItemLocation::Limbo;
                assert_eq!(w.arena.items_carried_by(w.player_id), vec![chosen]);
            }
            _ => unreachable!(),
        }
        no_time(&mut w, action, "You don't have that object.");
    }
}

#[test]
fn index_only_uses_current_snapshot_without_stale_detection_claim() {
    let mut w = identity_world(identity_rules());
    let removed = spawn(&mut w, I::WAN_FIRE, 5, Buc::Uncursed);
    let chosen = identity_wand(&mut w, false, "Owned rod");
    w.arena.items.remove(removed);
    let action = selected(&w, chosen, false);
    w.step_player_action(action);
    assert_eq!(w.arena.items[chosen].enchantment, 1);
}

#[test]
fn canonical_and_custom_display_renames_keep_owned_effects_and_witnesses() {
    for custom in [false, true] {
        let mut a = identity_world(identity_rules());
        a.rng = ChaCha8Rng::seed_from_u64(34); // the turn after brings no one
        spawn(&mut a, I::WAN_FIRE, 7, Buc::Uncursed);
        let id = identity_wand(
            &mut a,
            custom,
            "wand of create monster cold death secret door",
        );
        let mut witness = a
            .ruleset
            .monster_by_id(M::GIANT_ANT)
            .unwrap()
            .create_record_with_hp(Coord::new_unchecked(22, 10), 77, 77, 1);
        let target = a.arena.spawn_actor(witness.clone());
        witness.mon.birth = a.arena.actors[target].mon.birth; // new at its spawn (M5a X1)
        let mut b = load(&a);
        b.arena.items[id].name = if custom { "Pack ROD" } else { "Owned rod" }.into();
        let action = selected(&a, id, true);
        assert_eq!(
            a.step_player_action(action.clone()),
            b.step_player_action(action)
        );
        assert_eq!(a.rng, b.rng);
        witness.mon.meverseen = true; // drawn in sight (display.c display_monster)
        assert_eq!(a.arena.actors[target], witness);
        assert_eq!(a.arena.items[id].enchantment, 1);
        assert_eq!(a.arena.actors.len(), if custom { 2 } else { 3 });
        if !custom {
            let created = a
                .arena
                .actors
                .iter()
                .find(|(key, _)| *key != a.player_id && *key != target)
                .unwrap()
                .1;
            assert_eq!(
                (created.name.as_str(), created.hp, created.max_hp),
                // 71, and a point of mon_regen on turn 0 (T2)
                ("Owned candidate", 72, 83)
            );
        }
    }
}

fn omit_definitions(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.remove("definition");
            for child in map.values_mut() {
                omit_definitions(child);
            }
        }
        serde_json::Value::Array(array) => {
            for child in array {
                omit_definitions(child);
            }
        }
        _ => {}
    }
}
#[test]
fn legacy_definition_oldload_and_selected_cancel_json_transcripts_continue_canonically() {
    let mut original = identity_world(identity_rules());
    let id = identity_wand(&mut original, false, "Owned rod");
    let mut wire = save(&original);
    omit_definitions(&mut wire);
    let mut direct = SimulationWorld::from_save_json(
        &wire.to_string(),
        original.ruleset.clone(),
        &original.ruleset_ref,
    )
    .unwrap();
    assert_eq!(save(&direct), wire);
    assert_eq!(direct.rng, original.rng);
    assert!(direct.arena.items[id].definition.is_none());
    let mut restored = load(&direct);
    for action in [
        selected(&direct, id, true),
        ActionAst::CancelZapSelection,
        selected(&direct, id, false),
        ActionAst::CancelZapSelection,
        ActionAst::Wait,
    ] {
        let transcript = serde_json::to_value(&action).unwrap();
        let replay: ActionAst = serde_json::from_value(transcript).unwrap();
        assert_eq!(
            direct.step_player_action(action),
            restored.step_player_action(replay)
        );
        assert_eq!(save(&direct), save(&restored));
        assert_eq!(direct.rng, restored.rng);
        restored = load(&restored);
    }
    assert!(direct.arena.items[id].definition.is_none());
    assert_eq!(direct.arena.items[id].enchantment, 0);
}

#[test]
fn old_action_json_and_new_optional_token_omission_are_canonical() {
    let old = serde_json::json!({"ZapWand":{"dir":"East","energy":6}});
    let action: ActionAst = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(
        serde_json::to_vec(&serde_json::to_value(action).unwrap()).unwrap(),
        serde_json::to_vec(&old).unwrap()
    );
    let new =
        serde_json::json!({"ZapSelectedWand":{"item_index":4294967295u32,"dir":"East","energy":6}});
    let action: ActionAst = serde_json::from_value(new.clone()).unwrap();
    assert_eq!(serde_json::to_value(action).unwrap(), new);
    assert_eq!(
        serde_json::to_value(ActionAst::CancelZapSelection).unwrap(),
        serde_json::json!("CancelZapSelection")
    );
}

#[test]
fn existing_charge_behavior_matches_legacy_for_empty_negative_zero_cursed_blessed() {
    for charge in [-1, 0, 2] {
        for buc in [Buc::Uncursed, Buc::Cursed, Buc::Blessed] {
            let mut a = identity_world(identity_rules());
            let id = spawn(&mut a, I::WAN_FIRE, charge, buc);
            let mut b = load(&a);
            assert_eq!(
                a.step_player_action(selected(&b, id, true)),
                b.step_player_action(ActionAst::ZapWand {
                    dir: Direction::North,
                    energy: 999
                })
            );
            assert_eq!(save(&a), save(&b));
            assert_eq!(a.rng, b.rng);
        }
    }
    let mut empty = identity_world(identity_rules());
    no_time(
        &mut empty,
        ActionAst::ZapSelectedWand {
            item_index: 0,
            expected_item: None,
            dir: Direction::East,
            energy: 6,
        },
        "You don't have that object.",
    );
}

#[test]
fn helpless_replaces_and_dressing_delays_selection_actions() {
    for dressing in [false, true] {
        let mut a = identity_world(identity_rules());
        spawn(&mut a, I::WAN_FIRE, 5, Buc::Uncursed);
        if dressing {
            let armor = spawn(&mut a, I::PLATE_MAIL, 0, Buc::Uncursed);
            let index = a
                .arena
                .items_carried_by(a.player_id)
                .iter()
                .position(|&id| id == armor)
                .unwrap();
            a.step_player_action(ActionAst::Wear(index));
            assert!(a.dressing().is_some());
        } else {
            a.hero.afflictions.transient.helpless = 2;
        }
        for action in [
            ActionAst::CancelZapSelection,
            ActionAst::ZapSelectedWand {
                item_index: u32::MAX,
                expected_item: None,
                dir: Direction::East,
                energy: 6,
            },
        ] {
            let mut selected_world = load(&a);
            let mut wait_world = load(&a);
            let selected = selected_world.step_player_action(action.clone());
            let mut expected = Vec::new();
            if dressing {
                // C reads no command during the armor's delay: the command
                // runs once the delay's turns have passed.
                while wait_world.dressing().is_some() {
                    expected.extend(wait_world.step_player_action(ActionAst::Wait));
                }
                expected.extend(wait_world.step_player_action(action));
            } else {
                expected = wait_world.step_player_action(ActionAst::Wait);
            }
            assert_eq!(selected, expected);
            assert_eq!(save(&selected_world), save(&wait_world));
        }
    }
}

/// P11a-P1-PRE-API1 public fixtures on the legacy route: the capacity refusal
/// (zap.c:2636-2637; F-PRE-02, F-PRE-03 is the unchanged tests above) and the
/// unpaid usage fee (zap.c:2642, shk.c:5687-5733; F-PRE-04..08, F-PRE-10).
/// F-PRE-01 (nohands) is held to HE07; F-PRE-09 is owned by P11a-C1-IN1.
/// "Paid twin": the same world with the wand paid (no ledger tuple) and its
/// RNG pre-advanced by the fee path's draws; the zap world must equal it
/// whole-state (event log aside) once the fee's own effects are applied.
mod p1_pre {
    use super::*;
    use nethacked_core::inventory::EncumbranceTier;
    use nethacked_dungeon::room::{Rect, Room};
    use nethacked_dungeon::RoomType;
    use nethacked_sim::actions::wand::ports::WandDraw;
    use nethacked_sim::billing::UsageDebit;
    use nethacked_sim::progress::A_WIS;
    use nethacked_sim::world::BillCreditor;

    const KEEPER: Coord = Coord::new_unchecked(17, 10);
    const CAPACITY: &str = "You can't do that while carrying so much stuff.";
    const NOTHING: &str = "Nothing happens.";

    fn log(text: &str) -> GameEvent {
        GameEvent::LogMessage { text: text.into() }
    }

    /// `identity_world` with the hero inside a shop (15,5)-(27,15) whose
    /// live peaceful shopkeeper stands at KEEPER, off the North beam; 1000
    /// HP, Wis 10, AEXE 0; RNG reseeded after setup.
    fn shop_world() -> (SimulationWorld, ActorId) {
        let mut w = identity_world(identity_rules());
        w.hero.polymorph = None;
        w.hero.base_hp = 1000;
        w.hero.base_max_hp = 1000;
        w.progress.attr_base[A_WIS] = 10;
        w.progress.attr_exercise = [0; 6];
        w.level
            .rooms
            .push(Room::new(Rect::new(15, 5, 12, 10), RoomType::Shop));
        let mut keeper = w
            .ruleset
            .create_monster_record_by_id(M::SHOPKEEPER, KEEPER, &mut w.rng)
            .unwrap();
        keeper.is_peaceful = true;
        let keeper = w.arena.spawn_actor(keeper);
        assert_eq!(w.arena.actors[keeper].name, "shopkeeper");
        w.rng = ChaCha8Rng::seed_from_u64(33);
        (w, keeper)
    }

    /// The wand of fire's catalog base cost (world.rs:435-437).
    fn wand_base(w: &SimulationWorld) -> u32 {
        w.ruleset.item_by_id(I::WAN_FIRE).unwrap().cost
    }

    /// A carried wand of fire with `spe` charges, unpaid at `base`.
    fn unpaid(w: &mut SimulationWorld, spe: i8, buc: Buc, base: u32) -> ItemId {
        let id = spawn(w, I::WAN_FIRE, spe, buc);
        w.unpaid_items.push((id, base));
        id
    }

    fn creditor(w: &SimulationWorld, keeper: ActorId) -> BillCreditor {
        BillCreditor {
            branch: w.current_branch,
            depth: w.depth,
            shopkeeper: keeper,
        }
    }

    /// The fee path's draws from `rng` (shk.c:5720-5723, attrib.c:509):
    /// "Hey!", "Ahem.", the Wis roll unless saturated, and the advanced RNG.
    fn fee_draws(rng: &ChaCha8Rng, wisdom: bool) -> (bool, bool, Option<u32>, ChaCha8Rng) {
        let mut rng = rng.clone();
        let hey = WandDraw::Below(3).sample(&mut rng) == 0;
        let ahem = WandDraw::Below(3).sample(&mut rng) == 0;
        let roll = wisdom.then(|| WandDraw::Below(19).sample(&mut rng));
        (hey, ahem, roll, rng)
    }

    /// First seed whose fee-path draws satisfy `accept` (the RNG passed is
    /// the one after them, for the backfire gate).
    fn fee_seed(
        wisdom: bool,
        accept: impl Fn(bool, bool, Option<u32>, &mut ChaCha8Rng) -> bool,
    ) -> ChaCha8Rng {
        (0u64..100_000)
            .map(ChaCha8Rng::seed_from_u64)
            .find(|rng| {
                let (hey, ahem, roll, mut after) = fee_draws(rng, wisdom);
                accept(hey, ahem, roll, &mut after)
            })
            .expect("bounded seed search")
    }

    /// The canonical save without the event log.
    fn state(w: &SimulationWorld) -> serde_json::Value {
        let mut value = save(w);
        value.as_object_mut().unwrap().remove("event_log");
        value
    }

    /// Steps `w` and a twin (`w` edited by `edit`, its RNG then replaced by
    /// `rng`) through the same action.
    fn step_twin(
        w: &mut SimulationWorld,
        action: ActionAst,
        rng: Option<ChaCha8Rng>,
        edit: impl FnOnce(&mut SimulationWorld),
    ) -> (Vec<GameEvent>, SimulationWorld, Vec<GameEvent>) {
        let mut twin = w.clone();
        edit(&mut twin);
        if let Some(rng) = rng {
            twin.rng = rng;
        }
        let events = w.step_player_action(action.clone());
        let twin_events = twin.step_player_action(action);
        (events, twin, twin_events)
    }

    fn mentions_fee(events: &[GameEvent]) -> bool {
        events.iter().any(
            |event| matches!(event, GameEvent::LogMessage { text } if text.contains("Usage fee")),
        )
    }

    #[test]
    fn f_pre_02_capacity_refusal_precedes_selection_and_strained_proceeds() {
        for (num, den, tier) in [
            (11u32, 4u32, EncumbranceTier::Overtaxed),
            (4, 1, EncumbranceTier::Overloaded),
        ] {
            // In a shop with an unpaid cursed wand: no fee, draw or billing.
            let (mut w, _) = shop_world();
            let base = wand_base(&w);
            let id = unpaid(&mut w, 1, Buc::Cursed, base);
            let load = spawn(&mut w, I::DAGGER, 0, Buc::Uncursed);
            w.arena.items[load].weight = w.hero_weight_capacity() * num / den;
            assert_eq!(w.hero_encumbrance(), tier);
            let chosen = selected(&w, id, true);
            no_time(&mut w, chosen, CAPACITY);
            // Ahead of "You don't have that object." and "That is a silly
            // thing to zap.".
            for index in [5, u32::MAX] {
                no_time(
                    &mut w,
                    ActionAst::ZapSelectedWand {
                        item_index: index,
                        expected_item: Some(id),
                        dir: Direction::East,
                        energy: 6,
                    },
                    CAPACITY,
                );
            }
            let nonwand = selected(&w, load, true);
            no_time(&mut w, nonwand, CAPACITY);
            let first = ActionAst::ZapWand {
                dir: Direction::North,
                energy: 999,
            };
            no_time(&mut w, first.clone(), CAPACITY);
            // Ahead of "You have no wand to zap.".
            w.arena.items.remove(id);
            w.unpaid_items.clear();
            assert_eq!(w.hero_encumbrance(), tier);
            no_time(&mut w, first, CAPACITY);
        }
        // Strained is below EXT_ENCUMBER (hack.h:462): the zap proceeds.
        let mut w = identity_world(identity_rules());
        let id = spawn(&mut w, I::WAN_FIRE, 2, Buc::Uncursed);
        let load = spawn(&mut w, I::DAGGER, 0, Buc::Uncursed);
        w.arena.items[load].weight = w.hero_weight_capacity() * 9 / 4;
        assert_eq!(w.hero_encumbrance(), EncumbranceTier::Strained);
        ready(&mut w);
        let events = w.step_player_action(selected(&w, id, true));
        assert!(matches!(events[0], GameEvent::BeamPropagated { .. }));
        assert!(!events.contains(&log(CAPACITY)));
        assert_eq!(w.arena.items[id].enchantment, 1);
    }

    #[test]
    fn f_pre_04_unpaid_fee_line_draws_and_debit_on_top_of_the_paid_twin() {
        // Every prefix pair, each with a Wis gain and a Wis miss.
        for hey in [false, true] {
            for ahem in [false, true] {
                for gain in [false, true] {
                    let (mut w, keeper) = shop_world();
                    let base = wand_base(&w);
                    let id = unpaid(&mut w, 1, Buc::Uncursed, base);
                    let fee = w.get_unpaid_cost(id).unwrap();
                    assert_eq!(fee, 233);
                    ready(&mut w);
                    w.rng = fee_seed(true, |h, a, roll, _| {
                        h == hey && a == ahem && roll.is_some_and(|r| (r > 10) == gain)
                    });
                    let (.., advanced) = fee_draws(&w.rng, true);
                    let action = selected(&w, id, true);
                    let (events, twin, twin_events) =
                        step_twin(&mut w, action, Some(advanced), |t| t.unpaid_items.clear());
                    let text = match (hey, ahem) {
                        (false, false) => "\"Usage fee, 233 zorkmids.\"",
                        (true, false) => "\"Hey!  Usage fee, 233 zorkmids.\"",
                        (false, true) => "\"Ahem.  Usage fee, 233 zorkmids.\"",
                        (true, true) => "\"Hey!  Ahem.  Usage fee, 233 zorkmids.\"",
                    };
                    assert_eq!(events[0], log(text));
                    assert!(matches!(events[1], GameEvent::BeamPropagated { .. }));
                    assert_eq!(events[1..], twin_events[..]);
                    assert_eq!(w.rng, twin.rng, "exactly the fee-path draws");
                    assert_eq!(
                        w.billing.usage_debits,
                        vec![UsageDebit {
                            creditor: creditor(&w, keeper),
                            amount: u64::from(fee),
                        }]
                    );
                    assert_eq!(w.unpaid_items, vec![(id, base)]);
                    assert!(w.billing.live_terms.is_empty() && w.billing.consumed.is_empty());
                    assert_eq!(w.arena.items[id].enchantment, 0);
                    assert_eq!(w.scheduler.turn, 1);
                    // the twin has the zap's and the discovery's exercise
                    let wisdom = twin.progress.attr_exercise[A_WIS] + i8::from(gain);
                    assert_eq!(w.progress.attr_exercise[A_WIS], wisdom);
                    let mut expected = twin.clone();
                    expected.unpaid_items = vec![(id, base)];
                    expected.billing.usage_debits = w.billing.usage_debits.clone();
                    expected.progress.attr_exercise[A_WIS] = wisdom;
                    assert_eq!(state(&w), state(&expected));
                }
            }
        }
        // Saturated Wis exercise (attrib.c:499): the two prefixes only.
        for aexe in [50i8, -50] {
            let (mut w, _) = shop_world();
            let base = wand_base(&w);
            let id = unpaid(&mut w, 1, Buc::Uncursed, base);
            w.progress.attr_exercise[A_WIS] = aexe;
            ready(&mut w);
            let (.., advanced) = fee_draws(&w.rng, false);
            let action = selected(&w, id, true);
            let (events, twin, twin_events) =
                step_twin(&mut w, action, Some(advanced), |t| t.unpaid_items.clear());
            assert!(mentions_fee(&events[..1]));
            assert_eq!(events[1..], twin_events[..]);
            assert_eq!(w.rng, twin.rng);
            assert_eq!(w.progress.attr_exercise[A_WIS], aexe);
            assert_eq!(w.billing.usage_debits.len(), 1);
        }
    }

    #[test]
    fn f_pre_04_cursed_fee_precedes_the_backfire_roll_and_the_debit_survives() {
        for backfire in [false, true] {
            let (mut w, keeper) = shop_world();
            let base = wand_base(&w);
            let id = unpaid(&mut w, 1, Buc::Cursed, base);
            ready(&mut w);
            // [3, 3, 19, 100]: the gate follows the fee path (zap.c:2642 <
            // 2645 < 2647).
            w.rng = fee_seed(true, |_, _, _, after| {
                (WandDraw::Below(100).sample(after) == 0) == backfire
            });
            let (.., advanced) = fee_draws(&w.rng, true);
            let action = selected(&w, id, true);
            let (events, twin, twin_events) =
                step_twin(&mut w, action, Some(advanced), |t| t.unpaid_items.clear());
            assert!(mentions_fee(&events[..1]));
            assert_eq!(events[1..], twin_events[..]);
            assert_eq!(w.rng, twin.rng);
            assert_eq!(
                w.billing.usage_debits,
                vec![UsageDebit {
                    creditor: creditor(&w, keeper),
                    amount: 233,
                }]
            );
            if backfire {
                let look = w.oc_descr(I::WAN_FIRE).unwrap();
                let line = format!("The {look} wand suddenly explodes!");
                assert_eq!(events[1], log(&line));
                assert!(w.arena.items.get(id).is_none());
                // Billed retirement (the wand was unpaid); the debit stays.
                assert_eq!(w.billing.consumed.len(), 1);
                assert!(w.unpaid_items.is_empty());
            } else {
                assert!(matches!(events[1], GameEvent::BeamPropagated { .. }));
                assert_eq!(w.unpaid_items, vec![(id, base)]);
            }
        }
    }

    #[test]
    fn f_pre_05_quarter_fee_accumulates_and_zero_fee_is_silent() {
        // spe 3 and 2 pay 233 / 4 (shk.c:5666-5668); spe 1 pays in full.
        let (mut w, keeper) = shop_world();
        let base = wand_base(&w);
        let id = unpaid(&mut w, 3, Buc::Uncursed, base);
        ready(&mut w);
        for (fee, total) in [(58u32, 58u64), (58, 116), (233, 349)] {
            let events = w.step_player_action(selected(&w, id, true));
            let GameEvent::LogMessage { text } = &events[0] else {
                panic!("{events:?}");
            };
            assert!(text.starts_with('"'), "{text}");
            assert!(
                text.ends_with(&format!("Usage fee, {fee} zorkmids.\"")),
                "{text}"
            );
            assert_eq!(
                w.billing.usage_debits,
                vec![UsageDebit {
                    creditor: creditor(&w, keeper),
                    amount: total,
                }]
            );
        }
        assert_eq!(w.arena.items[id].enchantment, 0);
        // A one-zorkmid fee is singular (invent.c:1551): base 1, spe 1.
        let (mut w, _) = shop_world();
        let id = unpaid(&mut w, 1, Buc::Uncursed, 1);
        assert_eq!(w.get_unpaid_cost(id), Some(1));
        ready(&mut w);
        w.rng = fee_seed(true, |hey, ahem, _, _| !hey && !ahem);
        let events = w.step_player_action(selected(&w, id, true));
        assert_eq!(events[0], log("\"Usage fee, 1 zorkmid.\""));
        assert_eq!(w.billing.usage_debits[0].amount, 1);
        // Zero fee (base 1, spe 3: 1 / 4 == 0, shk.c:5701-5702): no draw,
        // line or debit.
        let (mut w, _) = shop_world();
        let id = unpaid(&mut w, 3, Buc::Uncursed, 1);
        ready(&mut w);
        let action = selected(&w, id, true);
        let (events, twin, twin_events) =
            step_twin(&mut w, action, None, |t| t.unpaid_items.clear());
        assert_eq!(events, twin_events);
        assert_eq!(w.rng, twin.rng);
        assert!(w.billing.usage_debits.is_empty());
        let mut expected = twin.clone();
        expected.unpaid_items = vec![(id, 1)];
        assert_eq!(state(&w), state(&expected));
    }

    #[test]
    fn f_pre_06_empty_and_negative_unpaid_wands_pay_nothing() {
        for spe in [0i8, -1] {
            let (mut w, _) = shop_world();
            w.set_oc_name_known(I::WAN_FIRE, true); // the line names it
            let base = wand_base(&w);
            let id = unpaid(&mut w, spe, Buc::Uncursed, base);
            ready(&mut w);
            // P11a-C1-IN1: the zero wand fails its wrest draw (independent
            // oracle).
            if spe == 0 {
                assert_ne!(w.rng.clone().random_range(0..121u32), 0);
            }
            let mut snapshot = w.arena.items[id].clone();
            snapshot.location = ItemLocation::Limbo;
            let action = selected(&w, id, true);
            let (events, twin, twin_events) =
                step_twin(&mut w, action, None, |t| t.unpaid_items.clear());
            assert_eq!(events, twin_events);
            let lines: Vec<_> = events
                .iter()
                .filter(|event| matches!(event, GameEvent::LogMessage { .. }))
                .collect();
            let dust = log("The wand of fire turns to dust.");
            if spe == 0 {
                assert_eq!(lines, vec![&log(NOTHING)], "spe {spe}");
            } else {
                assert_eq!(lines, vec![&log(NOTHING), &dust], "spe {spe}");
            }
            assert_eq!(w.rng, twin.rng);
            assert_eq!(w.scheduler.turn, 1, "time spent");
            assert!(w.billing.usage_debits.is_empty());
            if spe == 0 {
                assert_eq!(w.arena.items[id].enchantment, spe);
                assert_eq!(w.unpaid_items, vec![(id, base)]);
            } else {
                // zap.c:2677-2679: the unpaid wand becomes a consumed bill.
                assert!(w.arena.items.get(id).is_none());
                assert!(w.unpaid_items.is_empty());
                assert_eq!(w.billing.consumed.len(), 1);
                assert_eq!(w.billing.consumed[0].origin, id);
                assert_eq!(w.billing.consumed[0].object, snapshot);
            }
        }
    }

    /// F-PRE-09 (P11a-C1-IN1): an unpaid wand pays its usage fee for the
    /// last charge; the later zero-charge wrest zap pays nothing
    /// (shk.c:5695-5696), wrests (zap.c:2516-2520) and the -1 wand turns to
    /// dust as a consumed bill with unknown terms, keeping the debit.
    #[test]
    fn f_pre_09_fee_then_wrest_dust_keeps_the_debit_and_consumes_the_bill() {
        let (mut w, keeper) = shop_world();
        let base = wand_base(&w);
        let id = unpaid(&mut w, 1, Buc::Uncursed, base);
        ready(&mut w);
        let events = w.step_player_action(selected(&w, id, true));
        assert!(mentions_fee(&events[..1]));
        assert_eq!(w.arena.items[id].enchantment, 0);
        let debits = vec![UsageDebit {
            creditor: creditor(&w, keeper),
            amount: 233,
        }];
        assert_eq!(w.billing.usage_debits, debits);
        // [121 -> 0]: reseed to the first wrest seed (independent oracle).
        w.rng = (0u64..100_000)
            .map(ChaCha8Rng::seed_from_u64)
            .find(|rng| rng.clone().random_range(0..121u32) == 0)
            .expect("bounded seed search");
        let mut snapshot = w.arena.items[id].clone();
        snapshot.enchantment = -1;
        snapshot.location = ItemLocation::Limbo;
        let turn = w.scheduler.turn;
        let events = w.step_player_action(selected(&w, id, true));
        assert!(!mentions_fee(&events));
        assert_eq!(
            events[0],
            log("You wrest one last charge from the worn-out wand.")
        );
        assert!(matches!(events[1], GameEvent::BeamPropagated { .. }));
        assert_eq!(events[2], log("The wand of fire turns to dust."));
        assert!(w.arena.items.get(id).is_none());
        assert!(w.unpaid_items.is_empty());
        assert!(w.billing.live_terms.is_empty());
        assert_eq!(w.billing.consumed.len(), 1);
        let record = &w.billing.consumed[0];
        assert_eq!(record.origin, id);
        assert_eq!(record.object, snapshot);
        // billing.rs `unknown_bill_terms(base)`.
        assert_eq!(
            record.terms,
            nethacked_sim::world::BillTerms {
                billed_quantity: None,
                unit_price: None,
                creditor: None,
                legacy_base_cost: base,
            }
        );
        assert_eq!(w.billing.usage_debits, debits);
        assert_eq!(w.scheduler.turn, turn + 1);
    }

    #[test]
    fn f_pre_07_paid_wand_in_a_shop_matches_a_twin_without_the_shop() {
        for buc in [Buc::Uncursed, Buc::Cursed] {
            let (mut w, _) = shop_world();
            // the same light with the room and without it
            w.level.lit = Some(vec![vec![true; ROWNO]; COLNO]);
            let id = spawn(&mut w, I::WAN_FIRE, 2, buc);
            ready(&mut w);
            let action = selected(&w, id, true);
            let (events, twin, twin_events) =
                step_twin(&mut w, action, None, |t| t.level.rooms.clear());
            assert_eq!(events, twin_events);
            assert!(!mentions_fee(&events));
            assert_eq!(w.rng, twin.rng);
            assert!(w.billing.usage_debits.is_empty());
            let mut expected = twin.clone();
            expected.level.rooms = w.level.rooms.clone();
            assert_eq!(state(&w), state(&expected), "{buc:?}");
        }
    }

    #[test]
    fn f_pre_08_no_fee_outside_the_shop_or_without_a_live_interior_shopkeeper() {
        for variant in [
            "hero on the wall",
            "keeper dead",
            "keeper on the wall",
            "no keeper",
        ] {
            let (mut w, keeper) = shop_world();
            let base = wand_base(&w);
            let id = unpaid(&mut w, 1, Buc::Uncursed, base);
            let pid = w.player_id;
            match variant {
                "hero on the wall" => w.arena.actors[pid].coord = Coord::new_unchecked(20, 15),
                "keeper dead" => w.arena.actors[keeper].is_dead = true,
                "keeper on the wall" => w.arena.actors[keeper].coord = Coord::new_unchecked(15, 10),
                "no keeper" => {
                    w.arena.actors.remove(keeper);
                }
                _ => unreachable!(),
            }
            ready(&mut w);
            let action = selected(&w, id, true);
            let (events, twin, twin_events) =
                step_twin(&mut w, action, None, |t| t.unpaid_items.clear());
            assert_eq!(events, twin_events, "{variant}");
            assert!(!mentions_fee(&events), "{variant}");
            assert_eq!(w.rng, twin.rng, "{variant}");
            assert!(w.billing.usage_debits.is_empty(), "{variant}");
            let mut expected = twin.clone();
            expected.unpaid_items = vec![(id, base)];
            assert_eq!(state(&w), state(&expected), "{variant}");
        }
    }

    #[test]
    fn f_pre_10_debit_survives_load_and_fee_free_saves_have_no_key() {
        let keys = |w: &SimulationWorld| -> Vec<String> {
            save(w)["billing"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect()
        };
        let (mut w, keeper) = shop_world();
        let base = wand_base(&w);
        let id = unpaid(&mut w, 1, Buc::Uncursed, base);
        ready(&mut w);
        assert_eq!(keys(&w), ["consumed", "live_terms"]);
        w.step_player_action(selected(&w, id, true));
        let debits = vec![UsageDebit {
            creditor: creditor(&w, keeper),
            amount: 233,
        }];
        assert_eq!(w.billing.usage_debits, debits);
        assert_eq!(
            save(&w)["billing"]["usage_debits"],
            serde_json::to_value(&debits).unwrap()
        );
        let mut loaded = load(&w);
        assert_eq!(loaded.billing, w.billing);
        assert_eq!(save(&loaded), save(&w));
        assert_eq!(
            w.step_player_action(ActionAst::Wait),
            loaded.step_player_action(ActionAst::Wait)
        );
        assert_eq!(save(&loaded), save(&w));
        assert_eq!(load(&loaded).billing.usage_debits, debits);
        // A fee-free zap in a shop keeps the key absent.
        let (mut w, _) = shop_world();
        let id = spawn(&mut w, I::WAN_FIRE, 2, Buc::Uncursed);
        ready(&mut w);
        w.step_player_action(selected(&w, id, true));
        assert_eq!(keys(&w), ["consumed", "live_terms"]);
        assert_eq!(keys(&load(&w)), ["consumed", "live_terms"]);
        // Preselection refusals with an unpaid wand in a shop: byte-identical
        // apart from the event log, no draw (no_time).
        let (mut w, _) = shop_world();
        let id = unpaid(&mut w, 1, Buc::Uncursed, base);
        no_time(
            &mut w,
            ActionAst::ZapSelectedWand {
                item_index: u32::MAX,
                expected_item: Some(id),
                dir: Direction::North,
                energy: 999,
            },
            "You don't have that object.",
        );
        let load = spawn(&mut w, I::DAGGER, 0, Buc::Uncursed);
        w.arena.items[load].weight = w.hero_weight_capacity() * 4;
        let chosen = selected(&w, id, true);
        no_time(&mut w, chosen, CAPACITY);
        assert_eq!(keys(&w), ["consumed", "live_terms"]);
    }

    /// C `currencies[]` (invent.c:1521-1543), copied independently of the
    /// production table.
    const C_CURRENCIES: [&str; 21] = [
        "Altarian Dollar",
        "Ankh-Morpork Dollar",
        "auric",
        "buckazoid",
        "cirbozoid",
        "credit chit",
        "cubit",
        "Flanian Pobble Bead",
        "fretzer",
        "imperial credit",
        "Hong Kong Luna Dollar",
        "kongbuck",
        "nanite",
        "quatloo",
        "simoleon",
        "solari",
        "spacebuck",
        "sporebuck",
        "Triganic Pu",
        "woolong",
        "zorkmid",
    ];

    /// Range pin for attrib.c:509 `rn2(19) > ACURR(A_WIS)`: the expected
    /// gain comes from a cloned RNG with an explicit `random_range(0..19)`
    /// after the two `random_range(0..3)` prefixes, so a changed bound or
    /// order changes the asserted AEXE for some seed. The zap's own exercise
    /// (zap.c:3436) and the discovery's (o_init.c:481) follow it.
    #[test]
    fn f_pre_04_wis_exercise_roll_is_pinned_to_rn2_19() {
        let (mut base, _) = shop_world();
        let fee = wand_base(&base);
        let id = unpaid(&mut base, 1, Buc::Uncursed, fee);
        ready(&mut base);
        let (mut gains, mut misses, mut top) = (0, 0, false);
        for seed in 0..400u64 {
            // Wis 17: only the top roll 18 gains, which rn2(18) never yields.
            let wisdom = if seed % 2 == 0 { 17 } else { 10 };
            let mut w = base.clone();
            w.progress.attr_base[A_WIS] = wisdom;
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            let mut oracle = w.rng.clone();
            let _ = oracle.random_range(0..3u32);
            let _ = oracle.random_range(0..3u32);
            let roll = oracle.random_range(0..19u32) as i32;
            let gained = i8::from(roll > wisdom)
                + i8::from(oracle.random_range(0..19u32) as i32 > wisdom)
                + i8::from(oracle.random_range(0..19u32) as i32 > wisdom);
            w.step_player_action(selected(&w, id, true));
            assert_eq!(
                w.progress.attr_exercise[A_WIS], gained,
                "seed {seed} roll {roll} wis {wisdom}"
            );
            gains += usize::from(roll > wisdom);
            misses += usize::from(roll <= wisdom);
            top |= wisdom == 17 && roll == 18;
        }
        assert!(gains > 0 && misses > 0 && top);
    }

    /// Range and order pin for the hallucinated currency (invent.c:1550,
    /// hack.h:1493): `rn2(3)`, `rn2(3)` (shk.c:5721, 5723), then one
    /// `rn2(SIZE(currencies))` inside the `verbalize` arguments (shk.c:5729),
    /// then the Wis `rn2(19)` (shk.c:5730). Each expected word comes from a
    /// cloned RNG with an explicit `random_range(0..21)`.
    #[test]
    fn f_pre_04_hallucinated_currency_is_one_rn2_21_after_the_prefixes() {
        let (mut base, _) = shop_world();
        let cost = wand_base(&base);
        let id = unpaid(&mut base, 1, Buc::Uncursed, cost);
        base.hero.afflictions.transient.hallucinating = 50;
        ready(&mut base);
        let mut seen = [false; 21];
        for seed in 0..600u64 {
            let mut w = base.clone();
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            let mut oracle = w.rng.clone();
            let hey = oracle.random_range(0..3u32) == 0;
            let ahem = oracle.random_range(0..3u32) == 0;
            let index = oracle.random_range(0..21u32) as usize;
            // the fee's, the zap's and the discovery's
            let gained: i8 = (0..3)
                .map(|_| i8::from(oracle.random_range(0..19u32) > 10))
                .sum();
            let events = w.step_player_action(selected(&w, id, true));
            let text = format!(
                "\"{}{}Usage fee, 233 {}s.\"",
                if hey { "Hey!  " } else { "" },
                if ahem { "Ahem.  " } else { "" },
                C_CURRENCIES[index]
            );
            assert_eq!(events[0], log(&text), "seed {seed}");
            assert_eq!(w.progress.attr_exercise[A_WIS], gained, "seed {seed}");
            seen[index] = true;
        }
        assert!(seen.iter().all(|&s| s), "every currency rolled");
        // Exactly four draws on top of the paid twin, then the zap.
        let mut w = base.clone();
        let mut advanced = w.rng.clone();
        for n in [3u32, 3, 21, 19] {
            let _ = advanced.random_range(0..n);
        }
        let action = selected(&w, id, true);
        let (events, twin, twin_events) =
            step_twin(&mut w, action, Some(advanced), |t| t.unpaid_items.clear());
        assert_eq!(events[1..], twin_events[..]);
        assert_eq!(w.rng, twin.rng);
        // A one-unit fee keeps the rolled word singular (invent.c:1551).
        let (mut w, _) = shop_world();
        let id = unpaid(&mut w, 1, Buc::Uncursed, 1);
        w.hero.afflictions.transient.hallucinating = 50;
        ready(&mut w);
        w.rng = (0u64..10_000)
            .map(ChaCha8Rng::seed_from_u64)
            .find(|rng| {
                let mut rng = rng.clone();
                rng.random_range(0..3u32) != 0
                    && rng.random_range(0..3u32) != 0
                    && rng.random_range(0..21u32) == 18
            })
            .unwrap();
        let events = w.step_player_action(selected(&w, id, true));
        assert_eq!(events[0], log("\"Usage fee, 1 Triganic Pu.\""));
    }
}

/// P11a-C1-IN1 public fixtures on the legacy route (zap.c:2514-2522,
/// 2626-2683): the signed charge gate for every valid selected or first
/// wand, failed attempts, the zero-charge wrest and negative-charge dust
/// through the accepted LIFE finalizer. F-PRE-09 lives in `p1_pre`; the
/// cursed zero-charge backfire (F09/F10) in tests/b1_pre_backfire_tests.rs;
/// the facade twins in the item-effects oracle tests. Every wrest draw is an
/// independent `random_range(0..121)` oracle, never the production sampler.
mod in1 {
    use super::*;
    use nethacked_sim::world::BillTerms;
    use nethacked_sim::{ObjectTimerKind, ObjectTimerTarget};

    const NOTHING: &str = "Nothing happens.";
    const WREST: &str = "You wrest one last charge from the worn-out wand.";

    fn log(text: &str) -> GameEvent {
        GameEvent::LogMessage { text: text.into() }
    }

    fn fire_dust(quantity: u32) -> GameEvent {
        log(if quantity == 1 {
            "The wand of fire turns to dust."
        } else {
            "The wands of fire turn to dust."
        })
    }

    /// C `rn2(WAND_WREST_CHANCE)` (zap.c:2516, hack.h:1411).
    fn wrest_draw(rng: &mut ChaCha8Rng) -> u32 {
        rng.random_range(0..121u32)
    }

    /// Rewrites the records of `ids` into the carried snapshot order, so the
    /// i-th id's record becomes the i-th carried item; returns the new ids.
    fn ordered<const N: usize>(w: &mut SimulationWorld, ids: [ItemId; N]) -> [ItemId; N] {
        let carried = w.arena.items_carried_by(w.player_id);
        let records = ids.map(|id| w.arena.items[id].clone());
        for (&id, record) in carried.iter().zip(records) {
            w.arena.items[id] = record;
        }
        carried
            .try_into()
            .expect("exactly the arranged items are carried")
    }

    fn first_wand() -> ActionAst {
        ActionAst::ZapWand {
            dir: Direction::North,
            energy: 999,
        }
    }

    #[test]
    fn f05_negative_wands_fail_then_turn_to_dust_whole() {
        for spe in [-1i8, -128] {
            for buc in [Buc::Uncursed, Buc::Blessed, Buc::Cursed] {
                for quantity in [1u32, 3] {
                    for by_index in [true, false] {
                        for billed in [false, true] {
                            let case = format!(
                                "spe {spe} {buc:?} q{quantity} index {by_index} billed {billed}"
                            );
                            let mut w = identity_world(identity_rules());
                            w.set_oc_name_known(I::WAN_FIRE, true); // the line names it
                            let other = spawn(&mut w, I::WAN_FIRE, 7, Buc::Uncursed);
                            let chosen = spawn(&mut w, I::WAN_FIRE, spe, buc);
                            // ZapWand takes the first wand: the chosen one.
                            let (other, chosen) = if by_index {
                                let [other, chosen] = ordered(&mut w, [other, chosen]);
                                (other, chosen)
                            } else {
                                let [chosen, other] = ordered(&mut w, [chosen, other]);
                                (other, chosen)
                            };
                            w.arena.items[chosen].quantity = quantity;
                            let terms = BillTerms {
                                billed_quantity: Some(quantity),
                                unit_price: Some(40),
                                creditor: None,
                                legacy_base_cost: 30,
                            };
                            if billed {
                                w.unpaid_items.push((chosen, 30));
                                w.record_bill_terms(chosen, terms.clone()).unwrap();
                            }
                            w.set_uwep(Some(chosen));
                            w.set_uquiver(Some(chosen));
                            ready(&mut w);
                            let rng = w.rng.clone();
                            let t0 = w.scheduler.turn;
                            let other_record = w.arena.items[other].clone();
                            let mut snapshot = w.arena.items[chosen].clone();
                            snapshot.location = ItemLocation::Limbo;
                            let action = if by_index {
                                selected(&w, chosen, true)
                            } else {
                                first_wand()
                            };

                            let events = w.step_player_action(action);

                            // zap.c:2646, then 2677-2679; no effect, backfire or
                            // direction, no draw, one NORMAL_SPEED action.
                            assert_eq!(
                                events,
                                vec![
                                    log(NOTHING),
                                    fire_dust(quantity),
                                    GameEvent::TurnAdvanced { turn: 1 }
                                ],
                                "{case}"
                            );
                            // The whole generation is gone, never q3 -> q2.
                            assert!(w.arena.items.get(chosen).is_none(), "{case}");
                            assert_eq!(w.arena.items[other], other_record, "{case}");
                            assert_eq!((w.uwep(), w.uquiver()), (None, None));
                            assert_eq!(w.arena.actors[w.player_id].ac, w.compute_hero_ac());
                            assert_eq!(w.rng, after_turns(&rng, &w, t0), "{case}");
                            assert_eq!((w.scheduler.turn, w.scheduler.hero_energy), (1, 12));
                            assert!(w.unpaid_items.is_empty(), "{case}");
                            assert!(w.billing.live_terms.is_empty(), "{case}");
                            if billed {
                                assert_eq!(w.billing.consumed.len(), 1, "{case}");
                                let record = &w.billing.consumed[0];
                                assert_eq!(record.origin, chosen);
                                assert_eq!(record.object, snapshot, "{case}");
                                assert_eq!(record.object.quantity, quantity);
                                assert_eq!(record.terms, terms);
                            } else {
                                assert!(w.billing.consumed.is_empty(), "{case}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn f06_zero_charge_failed_wrest_spends_exactly_one_draw_and_one_action() {
        for buc in [Buc::Uncursed, Buc::Cursed] {
            for draw in [1u32, 120] {
                for by_index in [true, false] {
                    let case = format!("{buc:?} draw {draw} index {by_index}");
                    let mut w = identity_world(identity_rules());
                    let chosen = spawn(&mut w, I::WAN_FIRE, 0, buc);
                    ready(&mut w);
                    // [121]: bounded search for the prescribed failing draw.
                    w.rng = (0u64..100_000)
                        .map(ChaCha8Rng::seed_from_u64)
                        .find(|rng| wrest_draw(&mut rng.clone()) == draw)
                        .expect("bounded seed search");
                    let mut expected = w.rng.clone();
                    let t0 = w.scheduler.turn;
                    assert_eq!(wrest_draw(&mut expected), draw);
                    let before = w.arena.items[chosen].clone();
                    let action = if by_index {
                        selected(&w, chosen, true)
                    } else {
                        first_wand()
                    };
                    let mut restored = load(&w);

                    let events = w.step_player_action(action.clone());

                    assert_eq!(events, restored.step_player_action(action), "{case}");
                    // No backfire draw or effect: exactly one draw consumed.
                    assert_eq!(
                        events,
                        vec![log(NOTHING), GameEvent::TurnAdvanced { turn: 1 }],
                        "{case}"
                    );
                    assert_eq!(w.arena.items[chosen], before, "{case}");
                    assert_eq!(w.rng, after_turns(&expected, &w, t0), "{case}");
                    assert_eq!((w.scheduler.turn, w.scheduler.hero_energy), (1, 12));
                    assert_eq!(save(&w), save(&restored), "{case}");
                }
            }
        }
    }

    /// Recorded literals: the first seeds (bounded search from 0) whose
    /// wrest draw is 0 and whose creation count (makemon.c `rn2(23)`, then
    /// `rn2(7) + 2`) yields 1, 2 and 8.
    const WREST_CREATE: [(u32, u64); 3] = [(1, 63), (2, 6385), (8, 14269)];

    fn wrest_create_seed(from: u64, quantity: u32) -> u64 {
        (from..from + 5_000_000)
            .find(|&seed| {
                let mut rng = ChaCha8Rng::seed_from_u64(seed);
                wrest_draw(&mut rng) == 0 && count(&mut rng) == quantity
            })
            .expect("bounded seed search")
    }

    /// F07 (count 1) and F08 (counts 2 and 8): a zero-charge uncursed
    /// canonical create-monster wand wrests, creates through the accepted P10
    /// native order, then turns to dust before the turn tick.
    #[test]
    fn f07_f08_zero_create_monster_wrests_creates_then_turns_to_dust() {
        for (quantity, literal) in WREST_CREATE {
            let seed = wrest_create_seed(literal, quantity);
            assert_eq!(seed, literal, "recorded literal for count {quantity}");
            let mut w = world(rules(), seed);
            w.arena.items.clear();
            let first = spawn(&mut w, I::WAN_FIRE, 7, Buc::Uncursed);
            let chosen = spawn(&mut w, I::WAN_CREATE_MONSTER, 0, Buc::Uncursed);
            let [first, chosen] = ordered(&mut w, [first, chosen]);
            let action = selected(&w, chosen, true);
            let mut restored = load(&w);
            let mut oracle = w.rng.clone();
            let t0 = w.scheduler.turn;
            assert_eq!(wrest_draw(&mut oracle), 0);
            assert_eq!(count(&mut oracle), quantity);
            let mut occupied = HashSet::new();
            occupied.insert(HERO);
            let mut expected = Vec::new();
            for _ in 0..quantity {
                let c = placement(&mut oracle, |c, _| !occupied.contains(&c)).unwrap();
                occupied.insert(c);
                expected.push((c, initialize(&mut oracle, 1)));
            }
            allocations(&mut oracle, quantity as usize);
            let first_record = w.arena.items[first].clone();
            let turn = w.scheduler.turn;

            let events = w.step_player_action(action.clone());

            assert_eq!(events, restored.step_player_action(action));
            assert!(!events
                .iter()
                .any(|event| matches!(event, GameEvent::BeamPropagated { .. })));
            let dust = log("The Owned rod turns to dust.");
            // but for the line of each monster that she sees come
            let told = |event: &&GameEvent| match event {
                GameEvent::LogMessage { text } => !text.contains(" suddenly appears"),
                _ => false,
            };
            let logs: Vec<_> = events.iter().filter(told).collect();
            assert_eq!(logs, vec![&log(WREST), &dust], "count {quantity}");
            // Wrest first; dust after the effects, before the turn tick.
            assert_eq!(events[0], log(WREST));
            let dust_at = events.iter().position(|e| *e == dust).unwrap();
            let tick_at = events
                .iter()
                .position(|e| matches!(e, GameEvent::TurnAdvanced { .. }))
                .unwrap();
            assert!(dust_at < tick_at, "{events:?}");
            let actual = actors(&w);
            assert_eq!(actual.len(), quantity as usize);
            for ((_, actor), (coord, hp)) in actual.iter().zip(expected) {
                assert_eq!(
                    (actor.coord, actor.level, actor.hp, actor.max_hp),
                    (coord, 3, hp, hp)
                );
                assert_eq!(actor.name, "Owned candidate");
            }
            assert_eq!(w.rng, after_turns(&oracle, &w, t0));
            assert_eq!(w.scheduler.turn, turn + 1);
            assert_eq!(w.scheduler.hero_energy, 12);
            assert!(w.arena.items.get(chosen).is_none());
            assert_eq!(w.arena.items[first], first_record);
            assert_eq!(save(&w), save(&restored));
        }
    }

    #[test]
    fn f12_every_valid_identity_shares_the_signed_law_and_definition_dust() {
        for variant in ["canonical", "custom", "oldload", "first"] {
            for charge in [-1i8, 0] {
                let case = format!("{variant} charge {charge}");
                let mut w = identity_world(identity_rules());
                w.set_oc_name_known(I::WAN_CREATE_MONSTER, true); // the line names it
                let other = spawn(&mut w, I::WAN_FIRE, 7, Buc::Uncursed);
                let chosen = identity_wand(
                    &mut w,
                    variant == "custom",
                    "wand of create monster cold death secret door",
                );
                let (other, chosen) = if variant == "first" {
                    let [chosen, other] = ordered(&mut w, [chosen, other]);
                    (other, chosen)
                } else {
                    let [other, chosen] = ordered(&mut w, [other, chosen]);
                    (other, chosen)
                };
                if variant == "oldload" {
                    w.arena.items[chosen].definition = None;
                    w.arena.items[chosen].name = "Owned rod".into();
                }
                w.arena.items[chosen].enchantment = charge;
                ready(&mut w);
                let mut oracle = w.rng.clone();
                let t0 = w.scheduler.turn;
                if charge == 0 {
                    assert_ne!(wrest_draw(&mut oracle), 0, "{case}: zero-fail seed");
                }
                let other_record = w.arena.items[other].clone();
                let action = if variant == "first" {
                    first_wand()
                } else {
                    selected(&w, chosen, true)
                };
                let mut restored = load(&w);

                let events = w.step_player_action(action.clone());

                assert_eq!(events, restored.step_player_action(action), "{case}");
                let tick = GameEvent::TurnAdvanced { turn: 1 };
                if charge < 0 {
                    // Named from the definition, never the display name.
                    let dust = if variant == "custom" {
                        "Pack ROD turns to dust." // C the(): a proper name
                    } else {
                        "The Owned rod turns to dust."
                    };
                    assert_eq!(events, vec![log(NOTHING), log(dust), tick], "{case}");
                    assert!(w.arena.items.get(chosen).is_none(), "{case}");
                } else {
                    assert_eq!(events, vec![log(NOTHING), tick], "{case}");
                    assert_eq!(w.arena.items[chosen].enchantment, 0, "{case}");
                }
                assert_eq!(w.rng, after_turns(&oracle, &w, t0), "{case}");
                assert_eq!(w.arena.items[other], other_record, "{case}");
                assert_eq!(save(&w), save(&restored), "{case}");
            }
        }
        // An unknown explicit identity never falls back (accepted S1
        // refusal): no charge, draw or time at any sign.
        for charge in [-1i8, 0] {
            let mut w = identity_world(identity_rules());
            let chosen = identity_wand(&mut w, false, "Owned rod");
            w.arena.items[chosen].enchantment = charge;
            w.arena.items[chosen].definition = Some(ItemDefinition::Custom("missing key".into()));
            let action = selected(&w, chosen, true);
            no_time(
                &mut w,
                action,
                "You cannot zap that wand: its definition is unavailable.",
            );
            assert_eq!(w.arena.items[chosen].enchantment, charge);
        }
    }

    #[test]
    fn f13_dust_clears_wield_quiver_and_timers_and_keeps_the_first_wand() {
        for by_index in [true, false] {
            let mut w = identity_world(identity_rules());
            w.set_oc_name_known(I::WAN_FIRE, true); // the line names it
            let other = spawn(&mut w, I::WAN_FIRE, 7, Buc::Uncursed);
            let chosen = spawn(&mut w, I::WAN_FIRE, -1, Buc::Cursed);
            let (other, chosen) = if by_index {
                let [other, chosen] = ordered(&mut w, [other, chosen]);
                (other, chosen)
            } else {
                let [chosen, other] = ordered(&mut w, [chosen, other]);
                (other, chosen)
            };
            w.set_uwep(Some(chosen));
            w.set_uquiver(Some(chosen));
            for id in [chosen, other] {
                w.start_object_timer(ObjectTimerTarget::Active(id), ObjectTimerKind::RotCorpse, 9)
                    .unwrap();
            }
            ready(&mut w);
            let other_record = w.arena.items[other].clone();
            let action = if by_index {
                selected(&w, chosen, true)
            } else {
                first_wand()
            };

            let events = w.step_player_action(action);

            assert_eq!(events[..2], [log(NOTHING), fire_dust(1)]);
            assert!(w.arena.items.get(chosen).is_none());
            assert_eq!((w.uwep(), w.uquiver()), (None, None));
            assert_eq!(w.arena.actors[w.player_id].ac, w.compute_hero_ac());
            let timers: Vec<_> = w.object_timers.entries().iter().map(|t| t.target).collect();
            assert_eq!(timers, vec![ObjectTimerTarget::Active(other)]);
            assert_eq!(w.arena.items[other], other_record);
            assert_eq!(w.scheduler.turn, 1);
        }
    }

    #[test]
    fn f14_nonpositive_active_and_cached_signed_saves_continue_canonically() {
        for oldsave in [false, true] {
            let mut original = identity_world(identity_rules());
            original.set_oc_name_known(I::WAN_FIRE, true); // the line names it
            let mut active = Vec::new();
            let mut cached = Vec::new();
            for charge in [-128i8, -1, 0] {
                let id = spawn(&mut original, I::WAN_FIRE, charge, Buc::Uncursed);
                original.arena.items[id].recharged = 3;
                active.push((id, charge));
                let cached_id = spawn(&mut original, I::WAN_FIRE, charge, Buc::Uncursed);
                let mut record = original.arena.items.remove(cached_id).unwrap();
                record.location = ItemLocation::Floor(HERO);
                record.recharged = 3;
                cached.push((cached_id, record));
            }
            original.stored_levels.push((
                (BranchId::DungeonsOfDoom, 8),
                nethacked_sim::world::StoredLevel {
                    level: original.level.clone(),
                    monsters: vec![],
                    items: cached,
                    unpaid_items: vec![],
                },
            ));
            ready(&mut original);
            let mut wire = save(&original);
            if oldsave {
                omit_definitions(&mut wire);
            }
            let mut direct = SimulationWorld::from_save_json(
                &wire.to_string(),
                original.ruleset.clone(),
                &original.ruleset_ref,
            )
            .unwrap();
            assert_eq!(save(&direct), wire);
            assert_eq!(direct.arena.items_carried_by(direct.player_id).len(), 3);
            let cached_before = serde_json::to_value(&direct.stored_levels).unwrap();
            let mut restored = load(&direct);
            for (id, charge) in &active {
                let case = format!("oldsave {oldsave} charge {charge}");
                let mut oracle = direct.rng.clone();
                let t0 = direct.scheduler.turn;
                let wrested = *charge == 0 && wrest_draw(&mut oracle) == 0;
                if *charge != 0 {
                    oracle = direct.rng.clone();
                }
                let turn = direct.scheduler.turn;
                let mut action = selected(&direct, *id, true);
                if let ActionAst::ZapSelectedWand { energy, .. } = &mut action {
                    *energy = 6;
                }

                let events = direct.step_player_action(action.clone());

                assert_eq!(events, restored.step_player_action(action), "{case}");
                assert_eq!(events[0], log(if wrested { WREST } else { NOTHING }));
                if *charge < 0 || wrested {
                    assert!(events.contains(&fire_dust(1)), "{case}");
                    assert!(direct.arena.items.get(*id).is_none(), "{case}");
                } else {
                    // Retained at 0, no clamp; the recharge counter is kept.
                    assert_eq!(direct.arena.items[*id].enchantment, 0, "{case}");
                    assert_eq!(direct.arena.items[*id].recharged, 3, "{case}");
                    assert_eq!(direct.rng, after_turns(&oracle, &direct, t0), "{case}");
                }
                assert_eq!(direct.rng, restored.rng, "{case}");
                assert_eq!(direct.scheduler.turn, turn + 1, "{case}");
                assert_eq!(direct.scheduler.hero_energy, 12, "{case}");
                assert_eq!(api1_canonical_save(&direct), api1_canonical_save(&restored));
                // Cached copies cannot be selected and survive the active zap.
                assert_eq!(
                    serde_json::to_value(&direct.stored_levels).unwrap(),
                    cached_before,
                    "{case}"
                );
                restored = load(&restored);
            }
        }
    }
}
