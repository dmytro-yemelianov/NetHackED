use nethacked_arena::ActorId;
use nethacked_data::{AiBehavior, MonsterSpeciesId, Ruleset};
use nethacked_sim::{ActionAst, Coord, Direction, GameEvent, SimulationWorld, Tile};
use nethacked_types::{Skill, SkillLevel};
use rand::{Rng, RngCore, SeedableRng};
use std::sync::Arc;

#[path = "support/aim.rs"]
mod aim;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERO: Coord = Coord::new_unchecked(10, 10);
const TARGET: Coord = Coord::new_unchecked(11, 10);

fn world(custom: bool) -> (SimulationWorld, ActorId) {
    let mut world = one_hero::new(10);
    world.arena.actors.retain(|id, _| id == world.player_id);
    world.arena.items.clear();
    world.set_uwep(None);
    world.player_luck = 0;
    world
        .hero
        .skills
        .skills
        .insert(Skill::BareHanded, SkillLevel::Basic);
    world.arena.actors.get_mut(world.player_id).unwrap().coord = HERO;
    world.level.set_tile(HERO, Tile::Room);
    world.level.set_tile(TARGET, Tile::Room);
    let mut rules = (*Ruleset::vanilla()).clone();
    let def = rules
        .monsters
        .iter_mut()
        .find(|m| m.id == Some(MonsterSpeciesId::GIANT_ANT))
        .unwrap();
    def.name = "Owned target".into();
    def.sample_hp = false;
    def.base_hp = 51;
    def.max_hp = 61;
    def.speed = 0;
    def.ai_behavior = AiBehavior::Stationary;
    def.always_hostile = true;
    def.peaceful_by_default = false;
    def.attacks.clear();
    if custom {
        let mut added = def.clone();
        added.id = None;
        added.name = "Pack target".into();
        rules.monsters.push(added);
    }
    rules.reindex();
    world.ruleset = Arc::new(rules);
    let id = world
        .spawn_monster_by_name(
            if custom {
                "Pack target"
            } else {
                "Owned target"
            },
            TARGET,
        )
        .unwrap();
    // Combat must keep using owned identity, even after a display rename.
    world.arena.actors.get_mut(id).unwrap().name = "red dragon".into();
    assert_eq!(
        (
            world.arena.actors.get(id).unwrap().hp,
            world.arena.actors.get(id).unwrap().max_hp
        ),
        (51, 61)
    );
    world.scheduler.hero_energy = 24;
    (world, id)
}

#[test]
fn public_attack_and_bump_obey_literal_attribute_thresholds_and_draws() {
    // Independent released-C abon expectations. No production formula is
    // used to choose the attack threshold. Basic bare-hand hit bonus is +1.
    for (strength, dexterity, level, abon, dbon) in [
        (3, 3, 3, -5, -1),
        (10, 10, 1, 1, 0),
        (10, 10, 2, 1, 0),
        (10, 10, 3, 0, 0),
        (67, 14, 3, 1, 3),
        (68, 14, 3, 2, 3),
        (117, 15, 3, 3, 5),
        (118, 15, 3, 4, 6),
        (125, 25, 3, 14, 6),
    ] {
        for custom in [false, true] {
            for bump in [false, true] {
                for hit in [false, true] {
                    let (mut world, target) = world(custom);
                    world.progress.attr_base[0] = strength;
                    world.progress.attr_base[3] = dexterity;
                    world.progress.attr_max = world.progress.attr_base;
                    world.arena.actors.get_mut(world.player_id).unwrap().level = level;
                    world.rng = SeedableRng::seed_from_u64(37);
                    let mut expected_rng = world.rng.clone();
                    // C do_attack: overexertion's gethungry draws rn2(20)
                    // (eat.c:3191), then exercise(A_STR, TRUE) rn2(19).
                    let _ = expected_rng.random_range(0..20u32);
                    let str_roll = expected_rng.random_range(0..19u32) as i32;
                    let roll = expected_rng.random_range(1..=20u32);
                    // tmp == roll misses; tmp == roll+1 hits (strict >).
                    let want = roll as i32 - (1 + level as i32 + 1 + abon) + i32::from(hit);
                    aim::aim_at(&mut world, target, want);
                    // C hitum: `if (tmp > dieroll) exercise(A_DEX, TRUE)`.
                    let dex_roll = hit.then(|| expected_rng.random_range(0..19u32) as i32);
                    let expected_damage = if hit {
                        // Literal released-C dbon expectations, plus Basic
                        // bare hands' +1 (weapon.c:1698), at least 1.
                        let damage = expected_rng.random_range(1..=2u32) as i32 + 1 + dbon;
                        if damage > 1 {
                            let _ = expected_rng.random_range(1..=100u32); // hmon_hitmon_stagger
                        }
                        // C known_hitum: the target that lives draws its flight (uhitm.c:625)
                        let _ = expected_rng.random_range(0..25u32);
                        Some(damage.max(1) as u32)
                    } else {
                        None
                    };
                    // C hitum: the ant's passive answers, the rn2(3) of its
                    // empty slot (uhitm.c:6019)
                    let _ = expected_rng.random_range(0..3u32);
                    let saved = world.to_save_json().unwrap();
                    let mut loaded = SimulationWorld::from_save_json(
                        &saved,
                        world.ruleset.clone(),
                        &world.ruleset_ref,
                    )
                    .unwrap();
                    let action = if bump {
                        ActionAst::Move(Direction::East)
                    } else {
                        ActionAst::MeleeAttack(TARGET)
                    };
                    let events = world.step_player_action(action.clone());
                    assert_eq!(events, loaded.step_player_action(action));
                    let attacks: Vec<_> = events
                        .iter()
                        .filter_map(|event| match event {
                            GameEvent::AttackLanded {
                                attacker,
                                target: id,
                                damage,
                                ..
                            } if *attacker == world.player_id && *id == target => {
                                Some(Some(*damage))
                            }
                            GameEvent::AttackMissed {
                                attacker,
                                target: id,
                                ..
                            } if *attacker == world.player_id && *id == target => Some(None),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(attacks, [expected_damage], "STR{strength} DX{dexterity} level{level} custom{custom} bump{bump} hit{hit}");
                    assert_eq!(world.arena.actors.get(world.player_id).unwrap().coord, HERO);
                    assert_eq!(world.arena.actors.get(target).unwrap().max_hp, 61);
                    assert_eq!(
                        world.arena.actors.get(target).unwrap().hp,
                        51 - expected_damage.unwrap_or(0)
                    );
                    assert_eq!(saved_value(&world), saved_value(&loaded));
                    // C exercise: AEXE gains `rn2(19) > ACURR(i)`.
                    let aexe = world.progress.attr_exercise;
                    assert_eq!(aexe[0], i8::from(str_roll > strength.min(125)));
                    assert_eq!(aexe[3], i8::from(dex_roll.is_some_and(|r| r > dexterity)));
                    let next = expected_rng.next_u64();
                    assert_eq!(world.rng.next_u64(), next, "hit/miss draw order");
                    assert_eq!(loaded.rng.next_u64(), next, "save RNG continuation");
                }
            }
        }
    }
}

#[test]
fn an_attack_rubs_the_engraving_under_the_hero() {
    use nethacked_core::engraving::{Engraving, EngravingMedium as M};
    // C do_attack: gethungry's rn2(20) of overexertion (the first raw 0),
    // exercise(A_STR, TRUE), then u_wipe_engr(3); carved text
    // loses a character when rn2(1 + 50 / (3 + 1)) is 0, burned text draws
    // nothing (engrave.c wipe_engr_at). Raw draws: rn2(x) = r % x and
    // rnd(20) = r % 20 + 1, so the last raw draw, 19, is a missing 20. A character
    // draws its place, whether it is rubbed out, and into which of its substitutes.
    for (medium, raw, after) in [
        (M::Carved, vec![0, 0, 0, 1, 1, 1, 19], Some("a| aerarium")),
        (M::Carved, vec![0, 0, 1, 19], Some("ad aerarium")),
        (M::Burned, vec![0, 0, 19], Some("ad aerarium")),
        (
            M::Dust,
            vec![0, 0, 0, 0, 0, 0, 2, 0, 19],
            Some("d aerarium"),
        ),
    ] {
        let (mut world, target) = world(false);
        let engraving = Engraving::new("ad aerarium", medium);
        world.level.set_engraving(HERO, engraving);
        world.attach_raw(raw);
        let events = world.step_player_action(ActionAst::MeleeAttack(TARGET));
        let missed = GameEvent::AttackMissed {
            attacker: world.player_id,
            target,
        };
        assert!(events.contains(&missed), "{medium:?}: {events:?}");
        let now = world.level.engravings.get(&HERO).map(|e| e.text.as_str());
        assert_eq!(now, after, "{medium:?}");
    }
}

/// The save, without the timers of the objects this test took away.
fn saved_value(world: &SimulationWorld) -> serde_json::Value {
    serde_json::from_str(&world.to_save_json().unwrap()).unwrap()
}
