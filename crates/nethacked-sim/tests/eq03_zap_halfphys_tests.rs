//! EQ03-zap-halfphys: C `Half_physical_damage` predicate, `Maybe_Half_Phys`
//! rounding and the exploding-wand `losehp` seam (fixtures F-EQ03-01..11).
//! F-EQ03-14 (differential vs `damage_hero`) lives in-crate in `world.rs`.

use nethacked_arena::{ActorRecord, ItemId, ItemLocation};
use nethacked_data::{create_monster_record, ItemKindId, MonsterSpeciesId};
use nethacked_sim::actions::equipment::{
    invent_confers_half_physical_damage, HALF_PHYSICAL_ARTIFACT_IDS,
};
use nethacked_sim::progress::A_CON;
use nethacked_sim::world::{
    exploding_wand_losehp, maybe_half_phys, KillerFormat, LoseHpOutcome, EXPLODING_WAND_KILLER,
};
use nethacked_sim::{Buc, GameEvent, SimulationWorld, Tile};
use nethacked_types::{Locale, PolymorphForm};

fn world() -> SimulationWorld {
    let mut world = SimulationWorld::new_with_seed(42);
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

fn player(world: &SimulationWorld) -> &ActorRecord {
    world.arena.actors.get(world.player_id).unwrap()
}

/// Unpolymorphed hero whose player actor (the HP authority) is at `hp/max_hp`.
fn set_hp(world: &mut SimulationWorld, hp: i32, max_hp: i32) {
    world.hero.polymorph = None;
    world.hero.base_hp = hp;
    world.hero.base_max_hp = max_hp;
    let pid = world.player_id;
    let actor = world.arena.actors.get_mut(pid).unwrap();
    actor.hp = hp as u32;
    actor.max_hp = max_hp as u32;
}

/// Polymorphed into a goblin (eyed form; never the native dummy id 1); the
/// player actor mirrors the form HP.
fn set_polymorphed(world: &mut SimulationWorld, form: (i32, i32), base: (i32, i32)) {
    world.hero.base_hp = base.0;
    world.hero.base_max_hp = base.1;
    world.hero.polymorph = Some(PolymorphForm {
        monster_id: usize::from(MonsterSpeciesId::GOBLIN.0),
        hp: form.0,
        max_hp: form.1,
        duration: 100,
    });
    let pid = world.player_id;
    let actor = world.arena.actors.get_mut(pid).unwrap();
    actor.hp = form.0 as u32;
    actor.max_hp = form.1 as u32;
}

/// The seam on the world's hero and player actor, under `Locale::En`.
fn losehp(world: &mut SimulationWorld, raw: i32, half: bool) -> (LoseHpOutcome, Vec<GameEvent>) {
    let pid = world.player_id;
    let mut events = Vec::new();
    let actor = world.arena.actors.get_mut(pid).unwrap();
    let outcome = exploding_wand_losehp(&mut world.hero, actor, raw, half, Locale::En, &mut events);
    (outcome, events)
}

fn died() -> LoseHpOutcome {
    LoseHpOutcome::Died {
        killer: "exploding wand".into(),
        format: KillerFormat::KilledByAn,
    }
}

fn log(text: &str) -> GameEvent {
    GameEvent::LogMessage { text: text.into() }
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
    assert!(!world.hero_has_half_physical_damage());
    assert_eq!(maybe_half_phys(9, world.hero_has_half_physical_damage()), 9);
}

#[test]
fn f_eq03_03_carried_sources_confer_half_physical() {
    let mut orb = world();
    carry(&mut orb, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    assert!(orb.hero_has_half_physical_damage());
    assert_eq!(maybe_half_phys(9, orb.hero_has_half_physical_damage()), 5);

    for buc in [Buc::Cursed, Buc::Blessed] {
        let mut key = world();
        let id = carry(&mut key, ItemKindId::ART_MASTER_KEY_OF_THIEVERY, buc);
        assert_eq!(key.arena.items[id].buc, buc);
        assert!(key.hero_has_half_physical_damage(), "{buc:?}");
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
    assert!(!w.hero_has_half_physical_damage());

    // Orb inside a carried bag: container contents are not C gi.invent.
    let mut w = world();
    let sack = carry(&mut w, ItemKindId::SACK, Buc::Uncursed);
    spawn(
        &mut w,
        ItemKindId::ART_ORB_OF_FATE,
        ItemLocation::InContainer(sack),
        Buc::Uncursed,
    );
    assert!(!w.hero_has_half_physical_damage());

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
    assert!(!w.hero_has_half_physical_damage());

    // Plain crystal ball (the Orb's base item) carried.
    let mut w = world();
    let ball = carry(&mut w, ItemKindId::CRYSTAL_BALL, Buc::Uncursed);
    assert_eq!(w.arena.items[ball].artifact_id, None);
    assert!(!w.hero_has_half_physical_damage());

    // HSPDAM-only quest artifacts carried.
    for kind in [
        ItemKindId::ART_EYE_OF_THE_AETHIOPICA,
        ItemKindId::ART_YENDORIAN_EXPRESS_CARD,
    ] {
        let mut w = world();
        let id = carry(&mut w, kind, Buc::Uncursed);
        assert!(w.arena.items[id].artifact_id.is_some(), "{kind:?}");
        assert!(!w.hero_has_half_physical_damage(), "{kind:?}");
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
    assert!(w.hero_has_half_physical_damage());
    w.arena.items[orb].location = ItemLocation::Floor(coord);
    assert!(w.hero_has_half_physical_damage());
    w.arena.items[key].location = ItemLocation::Floor(coord);
    assert!(!w.hero_has_half_physical_damage());

    // Polymorph-independent (predicate read only; no damage applied).
    let mut w = world();
    carry(&mut w, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    set_polymorphed(&mut w, (10, 10), (20, 20));
    assert!(w.hero_has_half_physical_damage());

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

#[test]
fn f_eq03_05_nonfatal_unpolymorphed() {
    let mut w = world();
    w.scheduler.turn = 1;
    set_hp(&mut w, 20, 20);
    let rng = w.rng.clone();
    let scheduler = w.scheduler;

    let (outcome, events) = losehp(&mut w, 5, false);

    assert_eq!(outcome, LoseHpOutcome::Survived);
    assert_eq!(events, Vec::<GameEvent>::new());
    assert_eq!((player(&w).hp, player(&w).max_hp), (15, 20));
    assert!(!player(&w).is_dead);
    assert_eq!(w.rng, rng);
    assert_eq!(w.scheduler.turn, scheduler.turn);
    assert_eq!(w.scheduler.hero_energy, scheduler.hero_energy);
}

#[test]
fn f_eq03_06_fatal_threshold() {
    // HP 5, n 5: dies; actor record forced to 0 (never asserting hero.base_hp).
    let mut w = world();
    set_hp(&mut w, 5, 20);
    let (outcome, events) = losehp(&mut w, 5, false);
    assert_eq!(outcome, died());
    assert_eq!(player(&w).hp, 0);
    assert!(player(&w).is_dead);
    assert_eq!(events, vec![log("You die...")]);
    assert_eq!(
        outcome,
        LoseHpOutcome::Died {
            killer: EXPLODING_WAND_KILLER.into(),
            format: KillerFormat::KilledByAn,
        }
    );

    // HP 6, n 5: survives at 1.
    let mut w = world();
    set_hp(&mut w, 6, 20);
    let (outcome, events) = losehp(&mut w, 5, false);
    assert_eq!(outcome, LoseHpOutcome::Survived);
    assert_eq!(player(&w).hp, 1);
    assert!(!player(&w).is_dead);
    assert_eq!(events, Vec::<GameEvent>::new());

    // HP 5, n 9: C -4 then forced 0.
    let mut w = world();
    set_hp(&mut w, 5, 20);
    let (outcome, events) = losehp(&mut w, 9, false);
    assert_eq!(outcome, died());
    assert_eq!(player(&w).hp, 0);
    assert!(player(&w).is_dead);
    assert_eq!(events, vec![log("You die...")]);
}

#[test]
fn f_eq03_07_half_physical_applies_before_losehp() {
    // Orb carried, HP 5, raw 9 -> n 5 -> dies.
    let mut w = world();
    carry(&mut w, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    set_hp(&mut w, 5, 20);
    let mut events = Vec::new();
    let outcome = w.hero_exploding_wand_losehp(9, &mut events).unwrap();
    assert_eq!(outcome, died());
    assert_eq!(player(&w).hp, 0);
    assert!(player(&w).is_dead);
    assert_eq!(events, vec![log("You die...")]);

    // Orb carried, HP 5, raw 8 -> n 4 -> survives at 1.
    let mut w = world();
    carry(&mut w, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    set_hp(&mut w, 5, 20);
    let mut events = Vec::new();
    let outcome = w.hero_exploding_wand_losehp(8, &mut events).unwrap();
    assert_eq!(outcome, LoseHpOutcome::Survived);
    assert_eq!(player(&w).hp, 1);
    assert!(!player(&w).is_dead);
    assert_eq!(events, Vec::<GameEvent>::new());

    // No Orb, HP 5, raw 8 -> dies.
    let mut w = world();
    set_hp(&mut w, 5, 20);
    let mut events = Vec::new();
    let outcome = w.hero_exploding_wand_losehp(8, &mut events).unwrap();
    assert_eq!(outcome, died());
    assert_eq!(player(&w).hp, 0);
    assert!(player(&w).is_dead);
    assert_eq!(events, vec![log("You die...")]);
}

#[test]
fn f_eq03_08_polymorphed_absorbed() {
    let mut w = world();
    set_polymorphed(&mut w, (10, 10), (20, 20));
    let (outcome, events) = losehp(&mut w, 4, false);
    assert_eq!(outcome, LoseHpOutcome::Survived);
    let form = w.hero.polymorph.as_ref().expect("still polymorphed");
    assert_eq!((form.hp, form.max_hp), (6, 10));
    assert_eq!(w.hero.base_hp, 20);
    assert_eq!((player(&w).hp, player(&w).max_hp), (6, 10));
    assert!(!player(&w).is_dead);
    assert_eq!(events, Vec::<GameEvent>::new());
}

#[test]
fn f_eq03_09_polymorphed_rehumanize_under_s5_guard() {
    let mut w = world();
    // S5 guard by construction: nothing carried (no artifact, amulet, silver
    // or corpse), nothing worn or wielded (M1a no uskin, M1b no two-weapon),
    // not riding. No carried item records remain; `player_gold` is a separate
    // counter that `hero_carried_weight` does not count, so the native carried
    // weight is 0 and `hero_encumbrance` is Unencumbered before and after.
    let pid = w.player_id;
    for id in w.arena.items_carried_by(pid) {
        w.arena.items[id].location = ItemLocation::Limbo;
    }
    w.equipment = Default::default();
    w.wielded_item = None;
    w.hero.mount = None;
    w.hero.afflictions.transient.blinded = 0;
    w.arena.actors.get_mut(pid).unwrap().intrinsics.blind = false;
    set_polymorphed(&mut w, (3, 10), (20, 20));

    assert!(w.arena.items_carried_by(pid).is_empty());
    assert!(w.equipment.armor.is_empty() && w.wielded_item.is_none());
    assert!(w.hero.mount.is_none());
    let coord = w.hero_coord();
    assert!(!matches!(
        w.level.get_tile(coord),
        Tile::Pit { .. } | Tile::Pool { .. } | Tile::Moat | Tile::Lava
    ));
    assert!(!w.level.traps.contains_key(&coord));
    assert!(w.genocide_registry.genocided_species.is_empty());
    assert!(w.genocide_registry.genocided_classes.is_empty());
    // M1c native pin: goblin (id 70) has eyes; hero not blind either way.
    let form = w.hero.polymorph.as_ref().unwrap();
    assert_eq!(form.monster_id, 70);
    let def = w
        .ruleset
        .monsters
        .iter()
        .find(|def| {
            def.id
                .is_some_and(|id| usize::from(id.0) == form.monster_id)
        })
        .expect("goblin definition");
    assert!(!def.has_flag("noeyes"));
    assert_eq!(w.hero.afflictions.transient.blinded, 0);
    assert!(!player(&w).intrinsics.blind);

    let rng = w.rng.clone();
    let (outcome, events) = losehp(&mut w, 5, false);

    assert_eq!(outcome, LoseHpOutcome::Rehumanized);
    assert!(w.hero.polymorph.is_none());
    assert_eq!((player(&w).hp, player(&w).max_hp), (20, 20));
    assert!(!player(&w).is_dead);
    // Existing revert text, bound as the HE07 known mismatch vs C polyman.
    assert_eq!(
        events,
        vec![log(nethacked_i18n::Messages::revert_form(Locale::En))]
    );
    assert!(!events.contains(&log("You die...")));
    assert_eq!(w.rng, rng);
}

#[test]
fn f_eq03_10_no_inferred_lifesave() {
    let mut w = world();
    let amulet = carry(&mut w, ItemKindId::AMULET_OF_LIFE_SAVING, Buc::Uncursed);
    set_hp(&mut w, 3, 20);
    let amulet_before = w.arena.items[amulet].clone();
    let con_before = w.progress.attr_base[A_CON];
    let rng = w.rng.clone();

    let (outcome, events) = losehp(&mut w, 5, false);

    assert_eq!(outcome, died());
    assert_eq!(events, vec![log("You die...")]);
    assert!(!events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("But wait") || text.contains("medallion")
    )));
    assert_eq!(player(&w).hp, 0);
    assert!(player(&w).is_dead);
    assert_eq!(w.arena.items.get(amulet), Some(&amulet_before));
    assert_eq!(w.progress.attr_base[A_CON], con_before);
    assert_eq!(w.rng, rng);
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
    assert!(w.hero_has_half_physical_damage());
    let json = w.to_save_json().unwrap();
    // Derived on read: no new serialized field.
    assert!(!json.contains("half_phys"));
    assert!(!json.contains("half_physical"));
    let loaded = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert!(loaded.hero_has_half_physical_damage());

    // Legacy record without artifact_id keeps only the display name: the
    // predicate never matches names, registration restores the canonical ID.
    let mut legacy = world();
    let orb = carry(&mut legacy, ItemKindId::ART_ORB_OF_FATE, Buc::Uncursed);
    legacy.arena.items[orb].artifact_id = None;
    assert_eq!(legacy.arena.items[orb].name, "The Orb of Fate");
    assert!(!legacy.hero_has_half_physical_damage());
    legacy.register_existing_artifacts();
    assert_eq!(
        legacy.arena.items[orb].artifact_id.as_deref(),
        Some("ART_ORB_OF_FATE")
    );
    assert!(legacy.hero_has_half_physical_damage());

    // Same through a legacy save lacking the field: load re-registers it.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(strip_orb_artifact_id(&mut value), 1);
    let legacy_json = serde_json::to_string(&value).unwrap();
    let loaded =
        SimulationWorld::from_save_json(&legacy_json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert!(loaded.hero_has_half_physical_damage());
}
