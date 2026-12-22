use super::*;
use crate::progress::{A_CON, A_STR};
use nethacked_arena::ItemLocation;
use nethacked_core::inventory::EncumbranceTier::{self, *};
use nethacked_data::MonsterSpeciesId;
use nethacked_data::Prop;
use nethacked_types::{Locale, PolymorphForm};

/// Capacity with Str 16 / Con 16: `25 * (16 + 16) + 50`.
const CAP: u32 = 850;
const TIERS: [EncumbranceTier; 6] = [
    Unencumbered,
    Burdened,
    Stressed,
    Strained,
    Overtaxed,
    Overloaded,
];

fn weight(tier: EncumbranceTier) -> u32 {
    match tier {
        Unencumbered => 0,
        Burdened => CAP + 1,
        Stressed => CAP + CAP / 2 + 1,
        Strained => CAP + CAP + 1,
        Overtaxed => CAP + 3 * CAP / 2 + 1,
        Overloaded => CAP + 2 * CAP + 1,
    }
}

fn world() -> (SimulationWorld, ItemId) {
    let mut world = SimulationWorld::new_with_seed(2649);
    world.locale = Locale::En;
    world.hero.polymorph = None;
    world.arena.items.clear();
    world.setworn(None, crate::worn::ALL_WORN);
    world.progress.attr_base[A_STR] = 16;
    world.progress.attr_base[A_CON] = 16;
    let item = world
        .ruleset
        .create_item_record_by_id(
            ItemKindId::DAGGER,
            ItemLocation::CarriedBy(world.player_id),
            Buc::Uncursed,
        )
        .unwrap();
    let load = world.arena.spawn_item(item);
    (world, load)
}

fn tier_parts(world: &SimulationWorld) -> EncumbranceTier {
    let (items, load) = (&world.arena.items, world.load());
    hero_encumbrance_parts(items, world.player_id, load, &world.progress)
}

#[test]
fn f_b1_pre_14_tier_helper_matches_hero_encumbrance() {
    let (mut world, load) = world();
    let pid = world.player_id;
    for (str_, con) in [(16, 16), (3, 3), (18, 1), (25, 30), (118, 18), (125, 25)] {
        world.progress.attr_base[A_STR] = str_;
        world.progress.attr_base[A_CON] = con;
        for levitating in [false, true] {
            world.hero_props.get_mut(Prop::Levitation).intrinsic = u32::from(levitating);
            for w in [0, 1, 400, 849, 850, 851, 1000, 1001, 1500, 2200, 3000, 5000] {
                world.arena.items[load].weight = w;
                assert_eq!(
                    tier_parts(&world),
                    world.hero_encumbrance(),
                    "str {str_} con {con} lev {levitating} weight {w}"
                );
            }
        }
    }
    // Container contents count through the carried root, as in the World.
    world.progress.attr_base[A_STR] = 16;
    world.progress.attr_base[A_CON] = 16;
    world.hero_props.get_mut(Prop::Levitation).intrinsic = 0;
    world.arena.items[load].weight = 0;
    let sack = world
        .ruleset
        .create_item_record_by_id(
            ItemKindId::SACK,
            ItemLocation::CarriedBy(pid),
            Buc::Uncursed,
        )
        .unwrap();
    let sack = world.arena.spawn_item(sack);
    let mut inner = world.arena.items[load].clone();
    inner.location = ItemLocation::InContainer(sack);
    inner.weight = 2000;
    world.arena.spawn_item(inner);
    assert_eq!(tier_parts(&world), world.hero_encumbrance());
    assert_ne!(world.hero_encumbrance(), Unencumbered);
}

#[test]
fn f_b1_pre_14_exercise_parts_match_world_method() {
    let mut texts = std::collections::BTreeSet::new();
    let mut seed = 0u64;
    for polymorphed in [false, true] {
        for aexe in [0i8, 49, -49, 50, -50] {
            for oldcap in TIERS {
                for newcap in TIERS {
                    let (mut world, load) = world();
                    if polymorphed {
                        world.hero.polymorph = Some(PolymorphForm {
                            monster_id: usize::from(MonsterSpeciesId::GOBLIN.0),
                            hp: 10,
                            max_hp: 10,
                            duration: 100,
                        });
                    }
                    world.arena.items[load].weight = weight(newcap);
                    assert_eq!(world.hero_encumbrance(), newcap);
                    world.progress.last_reported_encumbrance = oldcap;
                    world.progress.attr_exercise[A_STR] = aexe;
                    seed += 1;
                    world.rng = ChaCha8Rng::seed_from_u64(seed);
                    let mut reference = world.clone();
                    let mut reference_events = Vec::new();
                    let expected = reference.exercise_str_abuse(&mut reference_events);

                    let mut events = Vec::new();
                    let tier = tier_parts(&world);
                    let outcome = exercise_str_abuse_parts(
                        world.hero.polymorph.is_some(),
                        &mut world.progress,
                        &mut world.rng,
                        tier,
                        world.locale,
                        &mut events,
                    );
                    let case = format!("poly {polymorphed} aexe {aexe} {oldcap:?}->{newcap:?}");
                    assert_eq!(outcome, expected, "{case}");
                    assert_eq!(world.progress, reference.progress, "{case}");
                    assert_eq!(world.rng, reference.rng, "{case}");
                    assert_eq!(events, reference_events, "{case}");
                    for event in events {
                        if let GameEvent::LogMessage { text } = event {
                            texts.insert((oldcap < newcap, text));
                        }
                    }
                }
            }
        }
    }
    // Every reporting newcap arm, up (5) and down (4), was exercised.
    assert_eq!(texts.iter().filter(|(up, _)| *up).count(), 5);
    assert_eq!(texts.iter().filter(|(up, _)| !*up).count(), 4);
}
