use super::*;

#[test]
fn item_record_without_recharged_deserializes_to_zero() {
    let mut arena = EntityArena::new();
    let id = arena.spawn_item(ItemRecord {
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
        enchantment: 4,
        erosion: 1,
        proofed: false,
        location: ItemLocation::Floor(Coord::new(1, 1).unwrap()),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 3,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
    let mut v = serde_json::to_value(arena.items.get(id).unwrap()).unwrap();
    assert_eq!(v["recharged"], 3);
    v.as_object_mut().unwrap().remove("recharged");
    let back: ItemRecord = serde_json::from_value(v).unwrap();
    assert_eq!(back.recharged, 0);
    assert_eq!(back.erosion, 1);
    assert_eq!(back.quantity, 1);
    assert!(!back.poisoned);
    let mut old = serde_json::to_value(&back).unwrap();
    assert!(old.get("quantity").is_none());
    assert!(old.get("poisoned").is_none());
    old.as_object_mut().unwrap().remove("quantity");
    old.as_object_mut().unwrap().remove("poisoned");
    let mut loaded: ItemRecord = serde_json::from_value(old).unwrap();
    assert_eq!(loaded.quantity, 1);
    assert!(!loaded.poisoned);
    assert!(!loaded.locked && !loaded.trapped && !loaded.trap_known);
    loaded.quantity = 9;
    loaded.poisoned = true;
    loaded.locked = true;
    loaded.trapped = true;
    loaded.trap_known = true;
    let encoded = serde_json::to_string(&loaded).unwrap();
    assert_eq!(
        serde_json::from_str::<ItemRecord>(&encoded).unwrap(),
        loaded
    );
}

#[test]
fn corpse_no_revive_defaults_omits_false_and_persists_true() {
    let legacy = serde_json::json!({
        "name": "human corpse", "class": "Food", "weight": 1450,
        "buc": "Uncursed", "is_container": false, "is_bag_of_holding": false,
        "enchantment": 0, "erosion": 0, "proofed": false, "location": "Limbo",
        "corpse_race": "human", "corpse_age": 0, "rot_threshold": 250
    });
    let mut loaded: ItemRecord = serde_json::from_value(legacy).unwrap();
    assert!(!loaded.corpse_no_revive);
    let value = serde_json::to_value(&loaded).unwrap();
    assert!(value.get("corpse_no_revive").is_none());
    loaded.corpse_no_revive = true;
    let value = serde_json::to_value(&loaded).unwrap();
    assert_eq!(value["corpse_no_revive"], true);
    assert_eq!(serde_json::from_value::<ItemRecord>(value).unwrap(), loaded);
    loaded.corpse_no_revive = false;
    assert!(serde_json::to_value(&loaded)
        .unwrap()
        .get("corpse_no_revive")
        .is_none());
}

#[test]
fn test_spawn_and_retrieve_actor() {
    let mut arena = EntityArena::new();
    let actor = ActorRecord {
        sex: None,
        species: None,
        name: "Agent".into(),
        coord: Coord::new(5, 5).unwrap(),
        hp: 20,
        max_hp: 20,
        ac: 10,
        level: 1,
        speed: 12,
        movement: 0,
        alignment: Alignment::Neutral,
        intrinsics: Intrinsics::default(),
        is_player: true,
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
    let id = arena.spawn_actor(actor);
    assert_eq!(arena.actors.get(id).unwrap().hp, 20);

    arena.destroy_actor(id);
    assert!(arena.actors.get(id).is_none());
}

#[test]
fn test_actor_record_serde_default_is_peaceful() {
    let mut arena = EntityArena::new();
    let actor = ActorRecord {
        sex: None,
        species: None,
        name: "priest".into(),
        coord: Coord::new(5, 5).unwrap(),
        hp: 60,
        max_hp: 60,
        ac: 10,
        level: 12,
        speed: 12,
        movement: 0,
        alignment: Alignment::Neutral,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: true,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    };
    let id = arena.spawn_actor(actor);
    let mut v = serde_json::to_value(arena.actors.get(id).unwrap()).unwrap();
    assert_eq!(v["is_peaceful"], true);
    v.as_object_mut().unwrap().remove("is_peaceful");
    let back: ActorRecord = serde_json::from_value(v).unwrap();
    assert!(!back.is_peaceful);
    assert_eq!(back.name, "priest");
}

#[test]
fn test_actor_record_serde_default_mspec_used() {
    let mut arena = EntityArena::new();
    let id = arena.spawn_actor(ActorRecord {
        sex: None,
        species: None,
        name: "red dragon".into(),
        coord: Coord::new(5, 5).unwrap(),
        hp: 80,
        max_hp: 80,
        ac: -1,
        level: 15,
        speed: 9,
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
        mspec_used: 12,
        malign: 5,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });
    let mut v = serde_json::to_value(arena.actors.get(id).unwrap()).unwrap();
    assert_eq!(v["mspec_used"], 12);
    // A save written before the field existed loads with no cooldown.
    v.as_object_mut().unwrap().remove("mspec_used");
    let back: ActorRecord = serde_json::from_value(v).unwrap();
    assert_eq!(back.mspec_used, 0);
    assert_eq!(back.name, "red dragon");
}

#[test]
fn test_actor_record_serde_default_malign() {
    let mut arena = EntityArena::new();
    let id = arena.spawn_actor(ActorRecord {
        sex: None,
        species: None,
        name: "goblin".into(),
        coord: Coord::new(5, 5).unwrap(),
        hp: 8,
        max_hp: 8,
        ac: 10,
        level: 0,
        speed: 6,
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
        malign: 3,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });
    let mut v = serde_json::to_value(arena.actors.get(id).unwrap()).unwrap();
    assert_eq!(v["malign"], 3);
    // A save written before malign existed loads with default 0.
    v.as_object_mut().unwrap().remove("malign");
    let back: ActorRecord = serde_json::from_value(v).unwrap();
    assert_eq!(back.malign, 0);
    assert_eq!(back.name, "goblin");
}

/// A plain record: the fields of a bare item, no erosion, no quantity beyond one.
pub(super) fn plain(
    name: &str,
    class: ItemClass,
    weight: u32,
    location: ItemLocation,
) -> ItemRecord {
    ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: name.into(),
        class,
        weight,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location,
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
    }
}

#[test]
fn test_container_hierarchy_and_weight() {
    let mut arena = EntityArena::new();
    let dagger = arena.spawn_item(plain("dagger", ItemClass::Weapon, 12, ItemLocation::Limbo));

    let boh = arena.spawn_item(ItemRecord {
        link: 0,
        is_container: true,
        is_bag_of_holding: true,
        ..plain(
            "bag of holding",
            ItemClass::Tool,
            15,
            ItemLocation::Floor(Coord::new(10, 10).unwrap()),
        )
    });

    // Place dagger inside bag
    arena.items.get_mut(dagger).unwrap().location = ItemLocation::InContainer(boh);

    assert_eq!(arena.items_in_container(boh), vec![dagger]);
    assert_eq!(arena.items_at_floor(Coord::new(10, 10).unwrap()), vec![boh]);

    // Inner weight 12 -> (12 + 1) / 2 = 6. Base weight 15 -> total 21.
    assert_eq!(arena.calculate_total_weight(boh), 21);
}

#[test]
fn test_cycle_detection() {
    let mut arena = EntityArena::new();
    let box1 = arena.spawn_item(ItemRecord {
        link: 0,
        is_container: true,
        ..plain("box 1", ItemClass::Tool, 10, ItemLocation::Limbo)
    });
    let box2 = arena.spawn_item(ItemRecord {
        link: 0,
        is_container: true,
        ..plain(
            "box 2",
            ItemClass::Tool,
            10,
            ItemLocation::InContainer(box1),
        )
    });

    assert!(arena.contains_transitive(box1, box2));
    assert!(!arena.contains_transitive(box2, box1));
}
#[test]
fn actor_sex_legacy_wire_omits_unknown_and_round_trips_known() {
    let actor = ActorRecord {
        sex: None,
        species: None,
        name: "priest".into(),
        coord: Coord::new(5, 5).unwrap(),
        hp: 60,
        max_hp: 60,
        ac: 10,
        level: 12,
        speed: 12,
        movement: 0,
        alignment: Alignment::Neutral,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        is_unique: false,
        abilities: Vec::new(),
        is_peaceful: true,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    };
    let old = serde_json::to_value(&actor).unwrap();
    assert!(old.get("sex").is_none());
    let loaded: ActorRecord = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(loaded.sex, None);
    assert_eq!(serde_json::to_value(&loaded).unwrap(), old);
    for sex in [ActorSex::Male, ActorSex::Female, ActorSex::Neuter] {
        let mut known = loaded.clone();
        known.sex = Some(sex);
        let value = serde_json::to_value(&known).unwrap();
        assert_eq!(value["sex"], format!("{sex:?}"));
        assert_eq!(serde_json::from_value::<ActorRecord>(value).unwrap(), known);
    }
}
#[test]
fn saved_monster_traits_absent_literal_wire_is_unchanged() {
    // A complete literal item wire from before saved traits existed.
    let old = serde_json::json!({
        "name": "troll corpse", "class": "Food", "weight": 800,
        "buc": "Uncursed", "is_container": false,
        "is_bag_of_holding": false, "enchantment": 1, "erosion": 0,
        "proofed": false, "location": "Limbo", "corpse_race": null,
        "corpse_age": 23, "rot_threshold": 50, "recharged": 0
    });
    let encoded = serde_json::to_vec(&old).unwrap();
    let item: ItemRecord = serde_json::from_slice(&encoded).unwrap();
    assert!(item.saved_monster_traits.is_none());
    assert_eq!(serde_json::to_value(&item).unwrap(), old);
    assert_eq!(
        serde_json::to_vec(&serde_json::to_value(&item).unwrap()).unwrap(),
        encoded
    );
}

fn a_save<T: serde::Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
    serde_json::from_str(&serde_json::to_string(value).unwrap()).unwrap()
}

#[test]
fn a_save_keeps_the_free_slot_order_for_items() {
    let mut arena = EntityArena::new();
    let floor = ItemLocation::Floor(Coord::new(1, 1).unwrap());
    let ids: Vec<_> = (0..8)
        .map(|n| {
            arena.spawn_item(plain(
                &format!("rock {n}"),
                ItemClass::Gem,
                1,
                floor.clone(),
            ))
        })
        .collect();
    for n in [5, 1, 6, 3, 0] {
        arena.destroy_item(ids[n]);
    }
    let mut continuing = arena.clone();
    let mut loaded = a_save(&arena);
    for n in 0..8 {
        let record = plain(&format!("new {n}"), ItemClass::Gem, 1, floor.clone());
        assert_eq!(
            continuing.spawn_item(record.clone()),
            loaded.spawn_item(record)
        );
    }
    assert!(continuing.items.keys().eq(loaded.items.keys()));
}

#[test]
fn a_save_keeps_the_free_slot_order_for_actors() {
    let mut arena = EntityArena::new();
    let template = |n: usize| ActorRecord {
        sex: None,
        species: None,
        name: format!("monster {n}"),
        coord: Coord::new(2, 2).unwrap(),
        hp: 5,
        max_hp: 5,
        ac: 10,
        level: 1,
        speed: 12,
        movement: 0,
        alignment: Alignment::Neutral,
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
    let ids: Vec<_> = (0..8).map(|n| arena.spawn_actor(template(n))).collect();
    for n in [4, 0, 6, 2] {
        arena.destroy_actor(ids[n]);
    }
    let mut continuing = arena.clone();
    let mut loaded = a_save(&arena);
    for n in 0..8 {
        assert_eq!(
            continuing.spawn_actor(template(n)),
            loaded.spawn_actor(template(n))
        );
    }
    assert!(continuing.actors.keys().eq(loaded.actors.keys()));
}
