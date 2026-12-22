use nethacked_arena::ActorSpecies;
use nethacked_data::{Attack, AttackType, DamageType, MonsterSpeciesId as M, Ruleset};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld, Tile};
use nethacked_types::Coord;
use rand::RngCore;
use std::sync::Arc;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERO: Coord = Coord::new_unchecked(10, 10);
const MON: Coord = Coord::new_unchecked(11, 10);

fn world(custom: bool) -> (SimulationWorld, nethacked_arena::ActorId) {
    let mut world = one_hero::new(414);
    world.arena.actors.retain(|id, _| id == world.player_id);
    world.arena.items.clear();
    world.setworn(None, nethacked_sim::ALL_WORN);
    world.set_dressing(None);
    world.recompute_hero_ac();
    for x in 5..=20 {
        for y in 5..=15 {
            world.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
    }
    let hero = world.arena.actors.get_mut(world.player_id).unwrap();
    hero.coord = HERO;
    hero.hp = 10000;
    hero.max_hp = 10000;
    hero.ac = 10;
    let mut rules = (*Ruleset::vanilla()).clone();
    let def = rules
        .monsters
        .iter_mut()
        .find(|m| m.id == Some(M::GIANT_ANT))
        .unwrap();
    def.name = "Owned fighter".into();
    def.level = 100;
    def.speed = 12;
    def.sample_hp = false;
    def.base_hp = 51;
    def.max_hp = 61;
    def.always_hostile = true;
    def.peaceful_by_default = false;
    def.abilities.clear();
    def.attacks = vec![
        Attack {
            at: AttackType::Bite,
            ad: DamageType::Phys,
            n: 1,
            d: 1,
        },
        Attack {
            at: AttackType::Claw,
            ad: DamageType::Phys,
            n: 2,
            d: 1,
        },
    ];
    if custom {
        let mut added = def.clone();
        added.id = None;
        added.name = "Pack fighter".into();
        rules.monsters.push(added);
    }
    rules.reindex();
    world.ruleset = Arc::new(rules);
    let id = world
        .spawn_monster_by_name(
            if custom {
                "Pack fighter"
            } else {
                "Owned fighter"
            },
            MON,
        )
        .unwrap();
    world.arena.actors.get_mut(id).unwrap().name = "red dragon".into();
    world.arena.actors[id].movement = 12;
    (world, id)
}

#[test]
fn renamed_owned_attacks_continue_identically_after_full_save_reload() {
    for custom in [false, true] {
        let (mut world, id) = world(custom);
        // Lowest natural-healing threshold: level 0 and Con 3 (C ACURR is at
        // least 3), so at most 1 HP heals when rn2(100) < 3. Regeneration
        // stays eligible so its RNG draws cross the full-save boundary.
        world.arena.actors.get_mut(world.player_id).unwrap().level = 0;
        world.progress.attr_base[4] = 3;
        let actor = world.arena.actors.get(id).unwrap();
        assert_eq!((actor.hp, actor.max_hp), (51, 61));
        assert_eq!(
            actor.species,
            Some(if custom {
                ActorSpecies::Custom("pack fighter".into())
            } else {
                ActorSpecies::Vanilla("GIANT_ANT".into())
            })
        );
        let saved = world.to_save_json().unwrap();
        let mut loaded =
            SimulationWorld::from_save_json(&saved, world.ruleset.clone(), &world.ruleset_ref)
                .unwrap();
        assert_eq!(
            serde_json::to_value(&world).unwrap(),
            serde_json::to_value(&loaded).unwrap()
        );
        for _ in 0..5 {
            let before = world.arena.actors.get(world.player_id).unwrap().hp;
            let events = world.step_menu_requested(ActionAst::Wait);
            let hp = world.arena.actors.get(world.player_id).unwrap().hp;
            assert!((before - 3..=before - 2).contains(&hp), "{before} -> {hp}");
            let damages: Vec<_> = events
                .iter()
                .filter_map(|e| match e {
                    GameEvent::AttackLanded {
                        attacker, damage, ..
                    } if *attacker == id => Some(*damage),
                    _ => None,
                })
                .collect();
            assert_eq!(damages, [1, 2]);
            assert_eq!(events, loaded.step_menu_requested(ActionAst::Wait));
            assert_eq!(
                serde_json::to_value(&world).unwrap(),
                serde_json::to_value(&loaded).unwrap()
            );
        }
        assert_eq!(world.rng.next_u64(), loaded.rng.next_u64());
    }
}

#[test]
fn pet_promotion_updates_identity_even_with_renamed_owned_definitions() {
    let (mut world, id) = world(false);
    let mut rules = (*world.ruleset).clone();
    rules
        .monsters
        .iter_mut()
        .find(|m| m.id == Some(M::LITTLE_DOG))
        .unwrap()
        .name = "Owned puppy".into();
    rules
        .monsters
        .iter_mut()
        .find(|m| m.id == Some(M::DOG))
        .unwrap()
        .name = "Owned adult".into();
    rules.reindex();
    world.ruleset = Arc::new(rules);
    let mut pet = world
        .ruleset
        .create_monster_record_by_id(M::LITTLE_DOG, MON, &mut world.rng)
        .unwrap();
    pet.name = "Fido".into();
    pet.is_tame = true;
    pet.level = 3;
    world.arena.actors[id] = pet;
    world.newedog(id);
    world.initedog(id, true);
    // a pet grows by grow_up, here from a wraith corpse (mon.c m_consume_obj,
    // makemon.c grow_up): rnd(8) points and a level, the dog's 4
    let eat_a_wraith = |world: &mut SimulationWorld| {
        let corpse = world
            .ruleset
            .create_corpse_record("wraith", nethacked_arena::ItemLocation::Floor(MON));
        let corpse = world.arena.spawn_item(corpse.unwrap());
        let before = world.arena.actors[id].max_hp;
        let mut ev = Vec::new();
        assert_eq!(world.dog_eat(id, corpse, MON, false, true, &mut ev), 1);
        before
    };
    let before = eat_a_wraith(&mut world);
    let pet = &world.arena.actors[id];
    assert_eq!(pet.species, Some(ActorSpecies::Vanilla("DOG".into())));
    assert!((before + 1..=before + 8).contains(&pet.max_hp));
    assert_eq!(
        world.ruleset.monster_for_actor(pet).unwrap().name,
        "Owned adult"
    );
    // a bigger form the ruleset does not have: grow_up finds no species for
    // little_to_big, so it stays a dog, whose definition is still found
    let mut rules = (*world.ruleset).clone();
    rules.monsters.retain(|def| def.id != Some(M::LARGE_DOG));
    rules.reindex();
    world.ruleset = Arc::new(rules);
    world.arena.actors[id].level = 6;
    eat_a_wraith(&mut world);
    let pet = &world.arena.actors[id];
    assert_eq!(pet.level, 7);
    assert_eq!(pet.species, Some(ActorSpecies::Vanilla("DOG".into())));
    assert_eq!(
        world.ruleset.monster_for_actor(pet).unwrap().name,
        "Owned adult"
    );
}

#[test]
fn full_legacy_world_load_retains_absent_identity_and_name_lookup() {
    let (world, id) = world(false);
    let mut old: serde_json::Value = serde_json::from_str(&world.to_save_json().unwrap()).unwrap();
    fn remove_identity(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                map.remove("species");
                for value in map.values_mut() {
                    remove_identity(value);
                }
            }
            serde_json::Value::Array(values) => {
                for value in values {
                    remove_identity(value);
                }
            }
            _ => {}
        }
    }
    remove_identity(&mut old);
    let loaded = SimulationWorld::from_save_json(
        &serde_json::to_string(&old).unwrap(),
        world.ruleset.clone(),
        &world.ruleset_ref,
    )
    .unwrap();
    assert!(loaded
        .arena
        .actors
        .values()
        .all(|actor| actor.species.is_none()));
    assert_eq!(
        loaded
            .ruleset
            .monster_for_actor(&loaded.arena.actors[id])
            .unwrap()
            .id,
        Some(M::RED_DRAGON)
    );
    assert_eq!(serde_json::to_value(&loaded).unwrap(), old);
}
