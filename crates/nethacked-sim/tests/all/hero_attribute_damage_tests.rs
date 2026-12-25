use nethacked_arena::ActorId;
use nethacked_data::{AiBehavior, MonsterSpeciesId, Ruleset};
use nethacked_sim::{ActionAst, Coord, Direction, GameEvent, SimulationWorld, Tile};
use nethacked_types::{Skill, SkillLevel};
use rand::{Rng, RngCore, SeedableRng};
use std::sync::Arc;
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
fn public_strength_damage_preserves_weapon_skill_floor_owned_target_and_rng() {
    // Literal C dbon/abon at every damage tier edge; Basic bare hands +1
    // hit/+1 damage (weapon.c:1603, :1698), Expert dagger +3 hit/+2 damage.
    for (strength, dbon, abon) in [
        (3, -1, -2),
        (5, -1, -2),
        (6, 0, -1),
        (15, 0, 0),
        (16, 1, 0),
        (17, 1, 1),
        (18, 2, 1),
        (19, 3, 1),
        (93, 3, 2),
        (94, 4, 2),
        (108, 4, 2),
        (109, 5, 2),
        (117, 5, 2),
        (118, 6, 3),
        (119, 6, 3),
        (125, 6, 3),
    ] {
        for custom in [false, true] {
            for bump in [false, true] {
                for weapon in [false, true] {
                    for hit in [false, true] {
                        let (mut world, target) = world(custom);
                        world.progress.attr_base[0] = strength;
                        world.progress.attr_base[3] = 14;
                        world.progress.attr_max = world.progress.attr_base;
                        world.arena.actors.get_mut(world.player_id).unwrap().level = 3;
                        // The dagger's oc_hitbon is +2 (weapon.c:159).
                        let (die, enchant, skill_hit, skill_damage, hitbon) = if weapon {
                            let mut item = nethacked_data::create_item_record(
                                nethacked_data::ItemKindId::DAGGER,
                                nethacked_arena::ItemLocation::CarriedBy(world.player_id),
                                nethacked_types::Buc::Uncursed,
                            );
                            item.enchantment = -5;
                            let worn_id = world.arena.spawn_item(item);
                            world.set_uwep(Some(worn_id));
                            world
                                .hero
                                .skills
                                .skills
                                .insert(Skill::Dagger, SkillLevel::Expert);
                            // Owned ant-sized identity selects d4 despite
                            // display rename to red dragon (large uses d3).
                            (4, -5, 3, 2, 2)
                        } else {
                            (2, 0, 1, 1, 0)
                        };
                        world.rng = SeedableRng::seed_from_u64(37);
                        let mut expected_rng = world.rng.clone();
                        // C do_attack: overexertion's gethungry draws rn2(20)
                        // (eat.c:3191); exercise(A_STR) and, on a hit, hitum
                        // exercise(A_DEX) each draw rn2(19).
                        let _ = expected_rng.random_range(0..20u32);
                        let _ = expected_rng.random_range(0..19u32);
                        let roll = expected_rng.random_range(1..=20u32);
                        // C `find_mac` reads the armor class of the species (F1):
                        // the to-hit sum is brought to the roll by `u.uhitinc`
                        let want = roll as i32 - (1 + 3 + enchant + skill_hit + abon + hitbon)
                            + i32::from(hit);
                        let species = world.ruleset.monster_for_actor(&world.arena.actors[target]);
                        let own = species.map_or(0, |d| d.ac);
                        world.progress.uhitinc = want - own;
                        let damage = if hit {
                            let _ = expected_rng.random_range(0..19u32);
                            // dmgval clamps a negative enchantment's die at 0
                            // (weapon.c:299-301); 0 skips the bonuses
                            // (uhitm.c:1806) and becomes 1 (uhitm.c:1812).
                            let roll = expected_rng.random_range(1..=die) + enchant;
                            let bonus = if roll > 0 { skill_damage + dbon } else { 0 };
                            if !weapon && roll + bonus > 1 {
                                let _ = expected_rng.random_range(1..=100u32); // hmon_hitmon_stagger
                            }
                            // C known_hitum: the target that lives draws its
                            // flight (uhitm.c:625)
                            let _ = expected_rng.random_range(0..25u32);
                            Some((roll + bonus).max(1) as u32)
                        } else {
                            None
                        };
                        // C hitum: the ant's passive answers, the rn2(3) of
                        // its empty slot (uhitm.c:6019)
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
                        assert_eq!(
                            attacks,
                            [damage],
                            "STR{strength} weapon{weapon} custom{custom} bump{bump} hit{hit}"
                        );
                        assert_eq!(
                            world.arena.actors.get(target).unwrap().hp,
                            51 - damage.unwrap_or(0)
                        );
                        assert_eq!(world.arena.actors.get(target).unwrap().max_hp, 61);
                        assert_eq!(world.arena.actors.get(world.player_id).unwrap().coord, HERO);
                        assert_eq!(saved_value(&world), saved_value(&loaded));
                        let next = expected_rng.next_u64();
                        assert_eq!(world.rng.next_u64(), next);
                        assert_eq!(loaded.rng.next_u64(), next);
                    }
                }
            }
        }
    }
}

#[test]
fn polymorphed_hero_does_not_receive_stored_strength_damage() {
    let (mut world, target) = world(true);
    world.progress.attr_base[0] = 125;
    // Unskilled bare hands: no skill bonus either (weapon.c:1698).
    let skills = &mut world.hero.skills.skills;
    skills.insert(Skill::BareHanded, SkillLevel::Unskilled);
    // a form whose one attack is a weapon's: C hmonas gives it to known_hitum
    let mut forms = world.ruleset.monsters.iter();
    let form = forms.position(|d| d.id == Some(MonsterSpeciesId::GNOME));
    world.hero.set_form(form.unwrap(), 20, 100);
    // a sure hit as against armor class 30: `find_mac` reads the species' (F1)
    let species = world.ruleset.monster_for_actor(&world.arena.actors[target]);
    world.progress.uhitinc = 30 - species.map_or(0, |d| d.ac);
    world.rng = SeedableRng::seed_from_u64(37);
    let mut expected_rng = world.rng.clone();
    // C do_attack: overexertion's gethungry draws rn2(20) (eat.c:3191)
    let _ = expected_rng.random_range(0..20u32);
    let _ = expected_rng.random_range(1..=20u32);
    let damage = expected_rng.random_range(1..=2u32);
    // C known_hitum: the target that lives draws its flight (uhitm.c:625)
    let _ = expected_rng.random_range(0..25u32);
    // C hmonas: the ant's passive answers, the rn2(3) of its empty slot
    // (uhitm.c:6019), then mhitm_knockback (uhitm.c:5258, 5269)
    for sides in [3, 3, 6u32] {
        let _ = expected_rng.random_range(0..sides);
    }
    let events = world.step_player_action(ActionAst::MeleeAttack(TARGET));
    assert!(events.iter().any(|event| matches!(event, GameEvent::AttackLanded { attacker, target: id, damage: actual, .. } if *attacker == world.player_id && *id == target && *actual == damage)));
    assert_eq!(world.arena.actors.get(target).unwrap().hp, 51 - damage);
    assert_eq!(world.rng.next_u64(), expected_rng.next_u64());
}

/// The save, without the timers of the objects this test took away.
fn saved_value(world: &SimulationWorld) -> serde_json::Value {
    serde_json::from_str(&world.to_save_json().unwrap()).unwrap()
}
