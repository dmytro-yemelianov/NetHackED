//! Compatibility witnesses for the extracted domain seams.
use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::ActionAst;
use nethacked_data::{ItemKindId, MonsterSpeciesId};
use nethacked_sim::{
    object_timers::{ObjectTimerError, ObjectTimerKind, ObjectTimerTarget},
    GameEvent, SimulationWorld,
};
use nethacked_types::{Buc, Coord, Direction, Locale, Tile};
use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const ORIGIN: Coord = Coord::new_unchecked(20, 10);
const TARGET: Coord = Coord::new_unchecked(21, 10);
fn fixture(wand: &str, target: Option<&str>) -> (SimulationWorld, ItemId, Option<ActorId>) {
    let mut world = one_hero::new(53);
    world.arena.actors.retain(|id, _| id == world.player_id);
    world.arena.items.clear();
    world.setworn(None, nethacked_sim::ALL_WORN);
    world.set_dressing(None);
    world.set_uwep(None);
    world.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    let player = &mut world.arena.actors[world.player_id];
    player.coord = ORIGIN;
    player.hp = 1000;
    player.max_hp = 1000;
    player.level = 2;
    world.scheduler.hero_energy = 120;
    world.scheduler.hero_speed = 12;
    world.scheduler.turn = 0;
    let mut item = world
        .ruleset
        .create_item_record(
            wand,
            ItemLocation::CarriedBy(world.player_id),
            Buc::Uncursed,
        )
        .unwrap();
    item.enchantment = 3;
    // C attrib.c AVAL: at the cap a zap's exercise(A_WIS) draws nothing
    world.progress.attr_exercise[nethacked_sim::Attr::Wis.index()] = 50;
    let id = world.arena.spawn_item(item);
    let actor = target.map(|name| {
        let mut actor = world
            .ruleset
            .create_monster_record(name, TARGET, &mut world.rng)
            .unwrap_or_else(|| panic!("missing fixture species: {name}"));
        actor.hp = 1;
        actor.max_hp = 1;
        actor.speed = 0;
        actor.movement = 0;
        world.arena.spawn_actor(actor)
    });
    world.rng = ChaCha8Rng::seed_from_u64(100);
    (world, id, actor)
}
fn selected(id: ItemId) -> ActionAst {
    ActionAst::ZapSelectedWand {
        item_index: 0,
        expected_item: Some(id),
        dir: Direction::East,
        energy: 6,
    }
}
fn snapshot(value: &(impl serde::Serialize + ?Sized)) -> serde_json::Value {
    serde_json::to_value(value).unwrap()
}

#[test]
fn borrowed_timer_queue_preserves_reconciliation_serials_ties_and_error_precedence() {
    let (mut world, wand, _) = fixture("wand of striking", None);
    let a = world.arena.spawn_item(
        world
            .ruleset
            .create_item_record("rock", ItemLocation::Floor(TARGET), Buc::Uncursed)
            .unwrap(),
    );
    let b = world.arena.spawn_item(
        world
            .ruleset
            .create_item_record("rock", ItemLocation::Floor(TARGET), Buc::Uncursed)
            .unwrap(),
    );
    let active = ObjectTimerTarget::Active;
    let rot = ObjectTimerKind::RotCorpse;
    let first = world.start_object_timer(active(a), rot, 40).unwrap();
    let second = world.start_object_timer(active(b), rot, 40).unwrap();
    assert_eq!(
        world
            .object_timers
            .entries()
            .iter()
            .map(|t| t.serial)
            .collect::<Vec<_>>(),
        vec![second, first]
    );
    world.arena.items.remove(a);
    assert_eq!(
        world.start_object_timer(active(b), rot, u64::MAX),
        Err(ObjectTimerError::Duplicate)
    );
    assert_eq!(world.object_timers.entries().len(), 1);
    assert_eq!(
        world.start_object_timer(active(a), rot, u64::MAX),
        Err(ObjectTimerError::MissingObject)
    );
    assert_eq!(world.cancel_object_timers(active(b)), 1);
    let third = world.start_object_timer(active(wand), rot, 40).unwrap();
    assert_eq!(third, second + 1);
    world.scheduler.turn = 1;
    assert_eq!(
        world.start_object_timer(active(wand), ObjectTimerKind::ReviveMonster, u64::MAX),
        Err(ObjectTimerError::ClockOverflow)
    );
    assert_eq!(
        world.start_object_timer_signed(active(wand), ObjectTimerKind::ReviveMonster, -1),
        Ok(third + 1)
    );
    assert_eq!(world.object_timers.entries()[0].due, 0);
}

#[test]
fn empty_locale_draws_nothing_and_a_polymorphed_hero_creates_too() {
    let (mut empty, wand, _) = fixture("wand of striking", None);
    empty.locale = Locale::Uk;
    empty.arena.items[wand].enchantment = -1;
    let mut expected_rng = empty.rng.clone();
    let name = empty.clone().tobjnam_observe(wand, None); // "Жезл (forked)"
    let events = empty.step_player_action(selected(wand));
    // P11a-C1-IN1: the signed law (zap.c:2646, 2677-2679) through the LIFE
    // finalizer
    assert_eq!(
        snapshot(&events),
        snapshot(&vec![
            GameEvent::LogMessage {
                text: nethacked_i18n::Messages::nothing_happens(Locale::Uk).into()
            },
            GameEvent::LogMessage {
                text: format!("{name} розсипається на порох.")
            }
        ])
    );
    assert!(empty.arena.items.get(wand).is_none());
    assert_eq!(empty.scheduler.hero_energy, 108);
    assert_eq!(empty.rng.next_u64(), expected_rng.next_u64());

    let (mut polymorphed, wand, _) = fixture("wand of create monster", None);
    let gnome = |m: &nethacked_data::MonsterDef| m.name == "gnome"; // a giant ant has no hands
    let form = polymorphed.ruleset.monsters.iter().position(gnome);
    polymorphed.hero.set_form(form.unwrap(), 20, 100);
    polymorphed.hero.mh = 5;
    // C zap.c zapnodir asks nothing about the hero's form
    polymorphed.step_player_action(selected(wand));
    assert!(polymorphed.arena.actors.len() > 1);
    assert_eq!(polymorphed.arena.items[wand].enchantment, 2);
}

#[test]
fn nonlethal_beams_keep_actor_effects_and_legacy_selection_equivalent() {
    for name in [
        "wand of digging",
        "wand of teleportation",
        "wand of polymorph",
        "wand of cold",
        "wand of striking",
    ] {
        let (mut selected_world, wand, target) = fixture(name, Some("giant ant"));
        let (mut legacy, legacy_wand, legacy_target) = fixture(name, Some("giant ant"));
        let target = target.unwrap();
        let legacy_target = legacy_target.unwrap();
        for (world, id) in [(&mut selected_world, target), (&mut legacy, legacy_target)] {
            let actor = &mut world.arena.actors[id];
            actor.hp = 1000;
            actor.max_hp = 1000;
            actor.is_peaceful = true;
        }
        let selected_events = selected_world.step_player_action(selected(wand));
        let legacy_events = legacy.step_player_action(ActionAst::ZapWand {
            dir: Direction::East,
            energy: 6,
        });
        assert_eq!(
            snapshot(&selected_events),
            snapshot(&legacy_events),
            "{name}"
        );
        assert_eq!(
            snapshot(&selected_world.arena.actors),
            snapshot(&legacy.arena.actors)
        );
        assert_eq!(selected_world.arena.items[wand].enchantment, 2);
        assert_eq!(legacy.arena.items[legacy_wand].enchantment, 2);
        if name.contains("digging") {
            assert_eq!(selected_world.arena.actors[target].hp, 1000);
            assert!(selected_world.arena.actors[target].is_peaceful);
        } else {
            assert!(!selected_world.arena.actors[target].is_peaceful);
            if name.contains("teleport") {
                assert_eq!(selected_world.arena.actors[target].hp, 1000);
            } else if name.contains("polymorph") {
                // D2: C's newcham, a random new shape (it was a goblin)
                assert_ne!(
                    selected_world.arena.actors[target].species,
                    Some(
                        selected_world
                            .ruleset
                            .monster_by_id(MonsterSpeciesId::GIANT_ANT)
                            .unwrap()
                            .actor_species()
                    )
                );
            } else if name.contains("cold") {
                // C's zhitm: d(6, 6)
                assert!((964..=994).contains(&selected_world.arena.actors[target].hp));
            } else {
                // C's bhitm: d(2, 12), halved for one who resists
                assert!((976..1000).contains(&selected_world.arena.actors[target].hp));
            }
        }
        assert_eq!(selected_world.rng.next_u64(), legacy.rng.next_u64());
    }
}

#[test]
fn terrain_operations_and_appended_blocking_cell_preserve_events() {
    let (mut striking, wand, _) = fixture("wand of striking", None);
    // the raised bridge's wall, with the span to the east of it
    let span = Coord::new_unchecked(TARGET.x + 1, TARGET.y);
    striking.level.set_tile(TARGET, Tile::DrawbridgeWall);
    striking.level.set_tile(span, Tile::drawbridge_of(false, 3));
    let mut action = selected(wand);
    if let ActionAst::ZapSelectedWand { energy, .. } = &mut action {
        *energy = 0;
    }
    let events = striking.step_player_action(action);
    assert!(matches!(striking.level.get_tile(span), Tile::Moat));
    assert!(matches!(striking.level.get_tile(TARGET), Tile::Door { .. }));
    assert!(events.iter().any(|event| matches!(event, GameEvent::LogMessage { text } if text == "The portcullis of the drawbridge falls into the moat!")));
    let (mut cold, wand, _) = fixture("wand of cold", None);
    cold.level.set_tile(TARGET, Tile::Pool);
    cold.step_player_action(selected(wand));
    assert!(matches!(
        cold.level.get_tile(TARGET),
        Tile::Ice { was_moat: false }
    ));
    let (mut detection, wand, _) = fixture("wand of secret door detection", None);
    detection.level.set_tile(
        TARGET,
        Tile::SecretDoor {
            locked: true,
            trapped: false,
        },
    );
    let events = detection.step_player_action(selected(wand));
    assert!(matches!(
        detection.level.get_tile(TARGET),
        Tile::Door { .. }
    ));
    assert_eq!(
        snapshot(&events),
        snapshot(&vec![GameEvent::LogMessage {
            text: "You reveal a secret door!".into()
        }])
    );
    assert_eq!(
        detection
            .ruleset
            .item("wand of secret door detection")
            .unwrap()
            .id,
        Some(ItemKindId::WAN_SECRET_DOOR_DETECTION)
    );
}

#[test]
fn anger_preserves_elbereth_draw_alignment_engraving_and_localized_event_order() {
    use nethacked_core::engraving::{Engraving, EngravingMedium};
    for locale in [Locale::En, Locale::Uk] {
        let (mut world, wand, target) = fixture("wand of teleportation", Some("giant ant"));
        let target = target.unwrap();
        world.locale = locale;
        world.arena.actors[target].is_peaceful = true;
        world.arena.actors[target].is_tame = false;
        world.alignment_record = 0;
        world
            .level
            .set_engraving(ORIGIN, Engraving::new("Elbereth", EngravingMedium::Burned));
        let events = world.step_player_action(selected(wand));
        // C setmangry: rnd(5) for the engraving, one for the peaceful
        assert!((-6..=-2).contains(&world.alignment_record));
        assert!(world.level.get_engraving(ORIGIN).is_none());
        assert!(!world.arena.actors[target].is_peaceful);
        let logs: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                GameEvent::LogMessage { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        // C bhitm: the ray moves the ant, then `wakeup` angers it
        assert_eq!(logs[1], nethacked_i18n::Messages::feel_hypocrite(locale));
        assert_eq!(logs[2], nethacked_i18n::Messages::engraving_fades(locale));
    }
}
