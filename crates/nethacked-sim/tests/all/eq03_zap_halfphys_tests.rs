//! EQ03-zap-halfphys: C `Half_physical_damage` predicate and the
//! `Maybe_Half_Phys` rounding (fixtures F-EQ03-01..04 and 11).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{create_monster_record, ItemKindId, MonsterSpeciesId};
use nethacked_sim::actions::equipment::{
    invent_confers_half_physical_damage, HALF_PHYSICAL_ARTIFACT_IDS,
};
use nethacked_sim::world::maybe_half_phys;
use nethacked_sim::{Buc, SimulationWorld};
use nethacked_types::Locale;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn world() -> SimulationWorld {
    let mut world = one_hero::new(42);
    world.locale = Locale::En;
    world
}

fn spawn(world: &mut SimulationWorld, kind: ItemKindId, at: ItemLocation, buc: Buc) -> ItemId {
    let item = world
        .ruleset
        .create_item_record_by_id(kind, at, buc)
        .unwrap();
    world.arena.spawn_item(item)
}

fn carry(world: &mut SimulationWorld, kind: ItemKindId, buc: Buc) -> ItemId {
    let at = ItemLocation::CarriedBy(world.player_id);
    spawn(world, kind, at, buc)
}

/// Polymorphed into a goblin (eyed form; never the native dummy id 1); the
/// player actor mirrors the form HP.
fn set_polymorphed(world: &mut SimulationWorld, form: (i32, i32), base: (i32, i32)) {
    world.hero.base_hp = base.0;
    world.hero.base_max_hp = base.1;
    world
        .hero
        .set_form(usize::from(MonsterSpeciesId::GOBLIN.0), form.1, 100);
    world.hero.mh = form.0;
    world.hero.macurr = world.progress.attr_base;
    world.hero.mamax = world.progress.attr_max;
    let pid = world.player_id;
    let actor = world.arena.actors.get_mut(pid).unwrap();
    actor.hp = form.0 as u32;
    actor.max_hp = form.1 as u32;
}

#[test]
fn f_eq03_01_maybe_half_phys_rounding() {
    for (dmg, halved) in [
        (1, 1),
        (2, 1),
        (3, 2),
        (4, 2),
        (5, 3),
        (6, 3),
        (9, 5),
        (12, 6),
        (18, 9),
    ] {
        assert_eq!(maybe_half_phys(dmg, true), halved, "half {dmg}");
        assert_eq!(maybe_half_phys(dmg, false), dmg, "identity {dmg}");
    }
}

#[test]
fn f_eq03_02_baseline_predicate_is_false() {
    let world = world();
    assert!(!world.half_physical_damage());
    assert_eq!(maybe_half_phys(9, world.half_physical_damage()), 9);
}

#[test]
fn f_eq03_03_carried_sources_confer_half_physical() {
    let mut orb = world();
    carry(&mut orb, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    assert!(orb.half_physical_damage());
    assert_eq!(maybe_half_phys(9, orb.half_physical_damage()), 5);

    for buc in [Buc::Cursed, Buc::Blessed] {
        let mut key = world();
        let id = carry(&mut key, ItemKindId::ART_MASTER_KEY_OF_THIEVERY, buc);
        assert_eq!(key.arena.items[id].buc, buc);
        assert!(key.half_physical_damage(), "{buc:?}");
    }
    assert_eq!(
        HALF_PHYSICAL_ARTIFACT_IDS,
        ["ART_MASTER_KEY_OF_THIEVERY", "ART_ORB_OF_FATE"]
    );
}

#[test]
fn f_eq03_04_non_applicability_and_stacked_removal() {
    // Orb on the floor.
    let mut w = world();
    let coord = w.hero_coord();
    spawn(
        &mut w,
        ItemKindId::ART_ORB_OF_FATE,
        ItemLocation::Floor(coord),
        Buc::Uncursed,
    );
    assert!(!w.half_physical_damage());

    // Orb inside a carried bag: container contents are not C gi.invent.
    let mut w = world();
    let sack = carry(&mut w, ItemKindId::SACK, Buc::Uncursed);
    spawn(
        &mut w,
        ItemKindId::ART_ORB_OF_FATE,
        ItemLocation::InContainer(sack),
        Buc::Uncursed,
    );
    assert!(!w.half_physical_damage());

    // Orb carried by a monster.
    let mut w = world();
    let coord = w.hero_coord();
    let mut rng = w.rng.clone();
    let goblin = w.arena.spawn_actor(create_monster_record(
        MonsterSpeciesId::GOBLIN,
        coord,
        &mut rng,
    ));
    spawn(
        &mut w,
        ItemKindId::ART_ORB_OF_FATE,
        ItemLocation::CarriedBy(goblin),
        Buc::Uncursed,
    );
    assert!(!w.half_physical_damage());

    // Plain crystal ball (the Orb's base item) carried.
    let mut w = world();
    let ball = carry(&mut w, ItemKindId::CRYSTAL_BALL, Buc::Uncursed);
    assert_eq!(w.arena.items[ball].artifact_id, None);
    assert!(!w.half_physical_damage());

    // HSPDAM-only quest artifacts carried.
    for kind in [
        ItemKindId::ART_EYE_OF_THE_AETHIOPICA,
        ItemKindId::ART_YENDORIAN_EXPRESS_CARD,
    ] {
        let mut w = world();
        let id = carry(&mut w, kind, Buc::Uncursed);
        assert!(w.arena.items[id].artifact_id.is_some(), "{kind:?}");
        assert!(!w.half_physical_damage(), "{kind:?}");
    }

    // Stacked sources: removing one keeps the other; removing both clears.
    let mut w = world();
    let coord = w.hero_coord();
    let key = carry(
        &mut w,
        ItemKindId::ART_MASTER_KEY_OF_THIEVERY,
        Buc::Uncursed,
    );
    let orb = carry(&mut w, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    assert!(w.half_physical_damage());
    w.arena.items[orb].location = ItemLocation::Floor(coord);
    assert!(w.half_physical_damage());
    w.arena.items[key].location = ItemLocation::Floor(coord);
    assert!(!w.half_physical_damage());

    // Polymorph-independent (predicate read only; no damage applied).
    let mut w = world();
    carry(&mut w, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    set_polymorphed(&mut w, (10, 10), (20, 20));
    assert!(w.half_physical_damage());

    // The free function reads canonical IDs only.
    let w = world();
    let orb = w
        .ruleset
        .create_item_record_by_id(
            ItemKindId::ART_ORB_OF_FATE,
            ItemLocation::Limbo,
            Buc::Uncursed,
        )
        .unwrap();
    let mut renamed = orb.clone();
    renamed.artifact_id = None;
    assert!(invent_confers_half_physical_damage([&orb]));
    assert!(!invent_confers_half_physical_damage([&renamed]));
    assert!(!invent_confers_half_physical_damage([]));
}

/// Remove every `"artifact_id": "ART_ORB_OF_FATE"` key; returns how many.
fn strip_orb_artifact_id(value: &mut serde_json::Value) -> usize {
    match value {
        serde_json::Value::Object(map) => {
            let mut removed = 0;
            if map.get("artifact_id").and_then(|v| v.as_str()) == Some("ART_ORB_OF_FATE") {
                map.remove("artifact_id");
                removed += 1;
            }
            removed + map.values_mut().map(strip_orb_artifact_id).sum::<usize>()
        }
        serde_json::Value::Array(items) => items.iter_mut().map(strip_orb_artifact_id).sum(),
        _ => 0,
    }
}

#[test]
fn f_eq03_11_save_load_keeps_predicate() {
    let mut w = world();
    carry(&mut w, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    assert!(w.half_physical_damage());
    let json = w.to_save_json().unwrap();
    // Derived on read: no new serialized field.
    assert!(!json.contains("half_phys"));
    assert!(!json.contains("half_physical"));
    let loaded = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert!(loaded.half_physical_damage());

    // Legacy record without artifact_id keeps only the display name: the
    // predicate never matches names, registration restores the canonical ID.
    let mut legacy = world();
    let orb = carry(&mut legacy, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    legacy.arena.items[orb].artifact_id = None;
    assert_eq!(legacy.arena.items[orb].name, "The Orb of Fate");
    assert!(!legacy.half_physical_damage());
    legacy.register_existing_artifacts();
    assert_eq!(
        legacy.arena.items[orb].artifact_id.as_deref(),
        Some("ART_ORB_OF_FATE")
    );
    assert!(legacy.half_physical_damage());

    // Same through a legacy save lacking the field: load re-registers it.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(strip_orb_artifact_id(&mut value), 1);
    let legacy_json = serde_json::to_string(&value).unwrap();
    let loaded =
        SimulationWorld::from_save_json(&legacy_json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert!(loaded.half_physical_damage());
}
