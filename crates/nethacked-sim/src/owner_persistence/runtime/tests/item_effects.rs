use super::super::*;
use crate::owner_persistence::runtime::item_effects::{self, ItemEffectAction};
use crate::{ActionAst, GameEvent};
use nethacked_arena::{ActorId, ItemLocation};
use nethacked_core::buc::WaterType;
use nethacked_core::engraving::EngravingMedium;
use nethacked_types::{Buc, Coord, Direction, Tile};
use rand::SeedableRng;

fn clean_world(seed: u64) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(seed);
    w.arena.actors.retain(|id, _| id == w.player_id);
    w.arena.items = Default::default();
    w.equipment = Default::default();
    w.wielded_item = None;
    w.hero.quivered_item = None;
    w.unpaid_items.clear();
    w.hero.skills.skills.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[w.player_id].coord = Coord::new_unchecked(10, 10);
    w.arena.actors[w.player_id].level = 10;
    w.arena.actors[w.player_id].hp = 50;
    w.arena.actors[w.player_id].max_hp = 50;
    w.arena.actors[w.player_id].ac = 10;
    w.depth = 5;
    w.scheduler.turn = 100;
    w.scheduler.hero_energy = 12;
    w.scheduler.hero_speed = 12;
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    w
}

fn config(w: &SimulationWorld) -> OwnerBridgeConfig {
    OwnerBridgeConfig::new(w.ruleset.clone(), w.ruleset_ref.clone())
        .unwrap()
        .with_item_effects()
}

fn install_bridge(w: &SimulationWorld) -> OwnerBridge {
    OwnerBridge::install(NativePartitions::from_native(w.clone()), config(w)).unwrap()
}

fn carry(w: &mut SimulationWorld, name: &str, buc: Buc) -> ItemId {
    let item = w
        .ruleset
        .create_item_record(name, ItemLocation::CarriedBy(w.player_id), buc)
        .unwrap();
    w.arena.spawn_item(item)
}

fn spawn_goblin(w: &mut SimulationWorld, coord: Coord) -> ActorId {
    let mut goblin = w
        .ruleset
        .create_monster_record("goblin", coord, &mut w.rng)
        .unwrap();
    goblin.hp = 20;
    goblin.max_hp = 20;
    goblin.movement = 12;
    w.arena.spawn_actor(goblin)
}

#[test]
fn item_effects_manifest_bounds_and_profiles() {
    for item_effects in [false, true] {
        let w = SimulationWorld::new_with_seed(721);
        let mut c = OwnerBridgeConfig::new(w.ruleset.clone(), w.ruleset_ref.clone())
            .unwrap()
            .with_timer_ticks();
        if item_effects {
            c = c.with_item_effects();
        }
        assert_eq!(profile_caller(&c).dependencies.len(), 64);
        assert_eq!(profile_provider(&c).exports.len(), 64);
        OwnerBridge::install(NativePartitions::from_native(w), c).unwrap();
    }

    // Microkernel transport manifests fit well within 64-port bounds
    assert!(item_effects::READS.len() + item_effects::WRITES.len() + 2 <= 64);
    assert_eq!(
        item_effects::READS.len() + item_effects::WRITES.len() + 2,
        19
    );
}

#[test]
fn item_effects_authentic_stale_refused() {
    let mut w = clean_world(804);
    carry(&mut w, "potion of healing", Buc::Uncursed);
    let bridge = install_bridge(&w);
    let mut req = bridge
        .prepare_item_effect(ItemEffectAction::Quaff(0))
        .unwrap();

    // Tampering with witness stamp triggers authentic stale refusal check
    req.guards[0].generation = req.guards[0].generation.wrapping_add(1);
    let err = bridge.execute_item_effect(req);
    assert!(matches!(
        err,
        Err(OwnerBridgeError::Owner(owners::Error::Stale))
    ));
    assert!(item_effects::stale_refusals() >= 1);
}

#[test]
fn item_effects_wrong_authority_refused() {
    let mut w = clean_world(804);
    carry(&mut w, "potion of healing", Buc::Uncursed);
    let bridge = install_bridge(&w);
    let req = bridge
        .prepare_item_effect(ItemEffectAction::Quaff(0))
        .unwrap();

    item_effects::trigger_wrong_resource(true);
    let res = bridge.execute_item_effect(req.clone());
    item_effects::trigger_wrong_resource(false);

    assert!(res.is_err());

    // State remains uncorrupted and request can still be executed successfully with valid authority
    let reply = bridge.execute_item_effect(req).unwrap();
    assert!(reply.spent_time);
}

#[test]
fn item_effects_zero_rounds_when_hero_dead() {
    let mut w = clean_world(804);
    w.arena.actors[w.player_id].is_dead = true;
    w.arena.actors[w.player_id].hp = 0;
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Quaff(0)).unwrap();
    assert!(!reply.spent_time);
    assert_eq!(reply.rounds, 0);
    assert!(reply.events.is_empty());
}

#[test]
fn item_effects_dip_dilutes_potion() {
    let mut w = clean_world(804);
    let potion = carry(&mut w, "potion of extra healing", Buc::Cursed);
    let bridge = install_bridge(&w);

    let reply = bridge
        .step_item_effect(ItemEffectAction::Dip {
            item_index: 0,
            into_water: WaterType::Plain,
        })
        .unwrap();
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("dip the potion of healing into the water")
    )));

    let parts = bridge.partitions().unwrap();
    let item = parts.objects.items.get(potion).unwrap();
    // C dipin: plain water dilutes extra healing and lifts the curse.
    assert_eq!(item.name, "potion of healing");
    assert_eq!(item.buc, Buc::Uncursed);
}

#[test]
fn item_effects_dip_missing_item_refused() {
    let w = clean_world(804);
    let bridge = install_bridge(&w);

    let reply = bridge
        .step_item_effect(ItemEffectAction::Dip {
            item_index: 3,
            into_water: WaterType::Plain,
        })
        .unwrap();
    assert!(!reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("don't have that item to dip")
    )));
}

#[test]
fn item_effects_quaff_healing_restores_hp() {
    let mut w = clean_world(804);
    w.arena.actors[w.player_id].hp = 30;
    let potion = carry(&mut w, "potion of healing", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Quaff(0)).unwrap();
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("feel much better")
    )));

    let parts = bridge.partitions().unwrap();
    assert!(parts.objects.items.get(potion).is_none());
    // Quaff heals 10 (30 -> 40); the turn loop's natural regeneration adds 1.
    assert_eq!(parts.actors.actors[w.player_id].hp, 41);
}

#[test]
fn item_effects_quaff_non_potion_refused() {
    let mut w = clean_world(804);
    let rock = carry(&mut w, "rock", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Quaff(0)).unwrap();
    assert!(!reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("only quaff potions")
    )));

    let parts = bridge.partitions().unwrap();
    assert!(parts.objects.items.get(rock).is_some());
}

#[test]
fn item_effects_read_scroll_destroys_it() {
    let mut w = clean_world(804);
    let scroll = carry(&mut w, "scroll of identify", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Read(0)).unwrap();
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("Knowledge fills your mind")
    )));

    let parts = bridge.partitions().unwrap();
    assert!(parts.objects.items.get(scroll).is_none());
}

#[test]
fn item_effects_read_non_scroll_refused() {
    let mut w = clean_world(804);
    let rock = carry(&mut w, "rock", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Read(0)).unwrap();
    assert!(!reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("only read scrolls or spellbooks")
    )));

    let parts = bridge.partitions().unwrap();
    assert!(parts.objects.items.get(rock).is_some());
}

#[test]
fn item_effects_eat_food_ration_gains_nutrition() {
    let mut w = clean_world(804);
    w.player_nutrition = 100;
    let ration = carry(&mut w, "food ration", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Eat(0)).unwrap();
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("eat the food ration")
    )));

    let parts = bridge.partitions().unwrap();
    assert!(parts.objects.items.get(ration).is_none());
    // oc_nutrition 800 on top of 100, less the turn loop's metabolic tick.
    assert!(parts.hero.player_nutrition > 800);
}

#[test]
fn item_effects_eat_inedible_refused() {
    let mut w = clean_world(804);
    let rock = carry(&mut w, "rock", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Eat(0)).unwrap();
    assert!(!reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("not edible")
    )));

    let parts = bridge.partitions().unwrap();
    assert!(parts.objects.items.get(rock).is_some());
}

#[test]
fn item_effects_rub_magic_lamp_summons_djinni() {
    let mut w = clean_world(804);
    let lamp = carry(&mut w, "magic lamp", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Rub(0)).unwrap();
    assert!(reply.spent_time);
    assert!(!reply.events.is_empty());

    let parts = bridge.partitions().unwrap();
    // The lamp survives the rub (rub_lamp keeps it at this charge level).
    assert!(parts.objects.items.get(lamp).is_some());
}

#[test]
fn item_effects_rub_missing_item_refused() {
    let w = clean_world(804);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Rub(1)).unwrap();
    assert!(!reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("don't have that item to rub")
    )));
}

#[test]
fn item_effects_apply_lights_lamp() {
    let mut w = clean_world(804);
    let lamp = carry(&mut w, "oil lamp", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Apply(0)).unwrap();
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("You light the oil lamp")
    )));

    let parts = bridge.partitions().unwrap();
    assert_eq!(parts.objects.items.get(lamp).unwrap().enchantment, 1);
}

#[test]
fn item_effects_apply_unknown_item_refused() {
    let mut w = clean_world(804);
    let horn = carry(&mut w, "unicorn horn", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply = bridge.step_item_effect(ItemEffectAction::Apply(0)).unwrap();
    assert!(!reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("don't know how to apply the unicorn horn")
    )));

    let parts = bridge.partitions().unwrap();
    assert!(parts.objects.items.get(horn).is_some());
}

#[test]
fn item_effects_engrave_writes_on_floor() {
    let w = clean_world(804);
    let bridge = install_bridge(&w);

    let reply = bridge
        .step_item_effect(ItemEffectAction::Engrave {
            text: "Elbereth".into(),
            medium: EngravingMedium::Burned,
        })
        .unwrap();
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::EngravingAdded { coord, text }
            if *coord == Coord::new_unchecked(10, 10) && text == "Elbereth"
    )));

    let parts = bridge.partitions().unwrap();
    let engraving = parts
        .geography
        .level
        .get_engraving(Coord::new_unchecked(10, 10))
        .unwrap();
    assert_eq!(engraving.text, "Elbereth");
}

#[test]
fn item_effects_zap_wand_of_fire_hits_monster() {
    let mut w = clean_world(804);
    carry(&mut w, "wand of fire", Buc::Uncursed);
    let goblin = spawn_goblin(&mut w, Coord::new_unchecked(11, 10));
    let bridge = install_bridge(&w);

    let reply = bridge
        .step_item_effect(ItemEffectAction::ZapWand {
            dir: Direction::East,
            energy: 6,
        })
        .unwrap();
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::AttackLanded { target, .. } if *target == goblin
    )));

    let parts = bridge.partitions().unwrap();
    assert!(parts.actors.actors[goblin].hp < 20);
}

#[test]
fn item_effects_zap_selected_wand_uses_index() {
    let mut w = clean_world(804);
    carry(&mut w, "rock", Buc::Uncursed);
    let wand = carry(&mut w, "wand of fire", Buc::Uncursed);
    let goblin = spawn_goblin(&mut w, Coord::new_unchecked(11, 10));
    let bridge = install_bridge(&w);

    let reply = bridge
        .step_item_effect(ItemEffectAction::ZapSelectedWand {
            item_index: 1,
            expected_item: Some(wand),
            dir: Direction::East,
            energy: 6,
        })
        .unwrap();
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::AttackLanded { target, .. } if *target == goblin
    )));
}

#[test]
fn item_effects_zap_selected_wrong_expectation_refused() {
    let mut w = clean_world(804);
    let wand = carry(&mut w, "wand of fire", Buc::Uncursed);
    let other = carry(&mut w, "wand of cold", Buc::Uncursed);
    let bridge = install_bridge(&w);

    // The expected handle does not match the carried slot: no zap, no time.
    let reply = bridge
        .step_item_effect(ItemEffectAction::ZapSelectedWand {
            item_index: 0,
            expected_item: Some(other),
            dir: Direction::East,
            energy: 6,
        })
        .unwrap();
    assert!(!reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("don't have that object")
    )));

    let parts = bridge.partitions().unwrap();
    assert!(parts.objects.items.get(wand).is_some());
}

#[test]
fn item_effects_reload_and_continuation() {
    let mut w = clean_world(804);
    w.arena.actors[w.player_id].hp = 30;
    let potion = carry(&mut w, "potion of healing", Buc::Uncursed);
    let bridge = install_bridge(&w);

    let reply1 = bridge.step_item_effect(ItemEffectAction::Quaff(0)).unwrap();
    assert!(reply1.spent_time);

    // Save
    let wire = bridge.capture().unwrap();

    // Reconstruct into fresh bridge
    let reloaded = OwnerBridge::reconstruct(&wire, config(&w)).unwrap();

    // Continue with an engrave on the reloaded bridge
    let reply2 = reloaded
        .step_item_effect(ItemEffectAction::Engrave {
            text: "X".into(),
            medium: EngravingMedium::Burned,
        })
        .unwrap();
    assert!(reply2.spent_time);

    let parts = reloaded.partitions().unwrap();
    assert_eq!(parts.clock.scheduler.turn, 102);
    assert!(parts.objects.items.get(potion).is_none());
    // Quaff healed 10 (30 -> 40) plus one natural regeneration tick.
    assert_eq!(parts.actors.actors[w.player_id].hp, 41);
    assert!(parts
        .geography
        .level
        .get_engraving(Coord::new_unchecked(10, 10))
        .is_some());
}

// ---------------------------------------------------------------------------
// Legacy-oracle parity: the bridge must reproduce the native
// `step_player_action` bit-for-bit — event stream, full world state and RNG
// stream. The one documented exception is the session event log: legacy
// `record_events` appends to it, while the item-effects transport keeps
// Session read-only, so the field is normalised before comparing save
// snapshots.
// ---------------------------------------------------------------------------

fn oracle_json(w: &SimulationWorld) -> serde_json::Value {
    let mut v: serde_json::Value = serde_json::from_str(&w.to_save_json().unwrap()).unwrap();
    if let Some(obj) = v.as_object_mut() {
        obj.insert("event_log".into(), serde_json::Value::Array(vec![]));
    }
    v
}

fn run_item_effect_oracle(
    w: &SimulationWorld,
    ast: ActionAst,
    action: ItemEffectAction,
) -> (item_effects::ItemEffectsReply, SimulationWorld) {
    let mut legacy = w.clone();
    let bridge = install_bridge(w);
    let events = legacy.step_player_action(ast);
    let reply = bridge.step_item_effect(action).unwrap();
    assert_eq!(reply.events, events, "event stream diverged from legacy");
    let after = bridge.export_native().unwrap();
    assert_eq!(
        oracle_json(&after),
        oracle_json(&legacy),
        "post-action world state diverged from legacy"
    );
    (reply, legacy)
}

#[test]
fn item_effects_oracle_dip_matches_legacy() {
    let mut w = clean_world(804);
    carry(&mut w, "potion of extra healing", Buc::Cursed);
    let (reply, _) = run_item_effect_oracle(
        &w,
        ActionAst::Dip {
            item_index: 0,
            into_water: WaterType::Plain,
        },
        ItemEffectAction::Dip {
            item_index: 0,
            into_water: WaterType::Plain,
        },
    );
    assert!(reply.spent_time);
}

#[test]
fn item_effects_oracle_quaff_matches_legacy() {
    let mut w = clean_world(804);
    w.arena.actors[w.player_id].hp = 30;
    carry(&mut w, "potion of healing", Buc::Uncursed);
    // A neighbour with movement budget exercises the turn loop's monster ticks.
    spawn_goblin(&mut w, Coord::new_unchecked(12, 10));
    let (reply, legacy) =
        run_item_effect_oracle(&w, ActionAst::Quaff(0), ItemEffectAction::Quaff(0));
    assert!(reply.spent_time);
    assert_eq!(legacy.arena.actors[legacy.player_id].hp, 40);
}

#[test]
fn item_effects_oracle_read_matches_legacy() {
    let mut w = clean_world(804);
    carry(&mut w, "scroll of remove curse", Buc::Uncursed);
    carry(&mut w, "dagger", Buc::Cursed);
    let (reply, legacy) = run_item_effect_oracle(&w, ActionAst::Read(0), ItemEffectAction::Read(0));
    assert!(reply.spent_time);
    // The uncurse scroll lifts the dagger's curse.
    let dagger = legacy
        .arena
        .items
        .values()
        .find(|it| it.name == "dagger")
        .unwrap();
    assert_eq!(dagger.buc, Buc::Uncursed);
}

#[test]
fn item_effects_oracle_eat_matches_legacy() {
    let mut w = clean_world(804);
    w.player_nutrition = 100;
    carry(&mut w, "food ration", Buc::Uncursed);
    let (reply, legacy) = run_item_effect_oracle(&w, ActionAst::Eat(0), ItemEffectAction::Eat(0));
    assert!(reply.spent_time);
    assert!(legacy.player_nutrition > 800);
}

#[test]
fn item_effects_oracle_rub_matches_legacy() {
    let mut w = clean_world(804);
    carry(&mut w, "magic lamp", Buc::Uncursed);
    let (reply, _) = run_item_effect_oracle(&w, ActionAst::Rub(0), ItemEffectAction::Rub(0));
    assert!(reply.spent_time);
}

#[test]
fn item_effects_oracle_apply_matches_legacy() {
    let mut w = clean_world(804);
    carry(&mut w, "oil lamp", Buc::Uncursed);
    let (reply, legacy) =
        run_item_effect_oracle(&w, ActionAst::Apply(0), ItemEffectAction::Apply(0));
    assert!(reply.spent_time);
    let lamp = legacy
        .arena
        .items
        .values()
        .find(|it| it.name == "oil lamp")
        .unwrap();
    assert_eq!(lamp.enchantment, 1);
}

#[test]
fn item_effects_oracle_engrave_matches_legacy() {
    let w = clean_world(804);
    let (reply, legacy) = run_item_effect_oracle(
        &w,
        ActionAst::Engrave {
            text: "Elbereth".into(),
            medium: EngravingMedium::Burned,
        },
        ItemEffectAction::Engrave {
            text: "Elbereth".into(),
            medium: EngravingMedium::Burned,
        },
    );
    assert!(reply.spent_time);
    assert!(legacy
        .level
        .get_engraving(Coord::new_unchecked(10, 10))
        .is_some());
}

#[test]
fn item_effects_oracle_zap_matches_legacy() {
    let mut w = clean_world(804);
    carry(&mut w, "wand of fire", Buc::Uncursed);
    let goblin = spawn_goblin(&mut w, Coord::new_unchecked(11, 10));
    let (reply, legacy) = run_item_effect_oracle(
        &w,
        ActionAst::ZapWand {
            dir: Direction::East,
            energy: 6,
        },
        ItemEffectAction::ZapWand {
            dir: Direction::East,
            energy: 6,
        },
    );
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::AttackLanded { target, .. } if *target == goblin
    )));
    assert!(legacy.arena.actors[goblin].hp < 20);
}

#[test]
fn item_effects_oracle_zap_selected_matches_legacy() {
    let mut w = clean_world(804);
    carry(&mut w, "rock", Buc::Uncursed);
    let wand = carry(&mut w, "wand of fire", Buc::Uncursed);
    let goblin = spawn_goblin(&mut w, Coord::new_unchecked(11, 10));
    let (reply, _) = run_item_effect_oracle(
        &w,
        ActionAst::ZapSelectedWand {
            item_index: 1,
            expected_item: Some(wand),
            dir: Direction::East,
            energy: 6,
        },
        ItemEffectAction::ZapSelectedWand {
            item_index: 1,
            expected_item: Some(wand),
            dir: Direction::East,
            energy: 6,
        },
    );
    assert!(reply.spent_time);
    assert!(reply.events.iter().any(|e| matches!(
        e,
        GameEvent::AttackLanded { target, .. } if *target == goblin
    )));
}

#[test]
fn item_effects_oracle_helpless_substitutes_wait_matches_legacy() {
    let mut w = clean_world(804);
    w.hero.afflictions.transient.helpless = 2;
    let potion = carry(&mut w, "potion of healing", Buc::Uncursed);

    // C multi < 0: the quaff degenerates to a stationary wait; the potion
    // stays in the pack and no quaff event is emitted.
    let (reply, legacy) =
        run_item_effect_oracle(&w, ActionAst::Quaff(0), ItemEffectAction::Quaff(0));
    assert!(reply.spent_time);
    assert!(!reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("quaff")
    )));
    assert!(legacy.arena.items.get(potion).is_some());
}

#[test]
fn item_effects_oracle_prayer_timeout_ticks_only_when_time_spent() {
    // No time spent: the legacy `if spent_time` guard leaves the timeout alone.
    let mut w = clean_world(804);
    w.divine_state.prayer_timeout = 5;
    let mut legacy = w.clone();
    let bridge = install_bridge(&w);
    let events = legacy.step_player_action(ActionAst::Quaff(0));
    let reply = bridge.step_item_effect(ItemEffectAction::Quaff(0)).unwrap();
    assert!(!reply.spent_time);
    assert_eq!(reply.events, events);
    let after = bridge.export_native().unwrap();
    assert_eq!(oracle_json(&after), oracle_json(&legacy));
    assert_eq!(after.divine_state.prayer_timeout, 5);

    // Time spent: the timeout ticks down exactly once.
    let mut w = clean_world(804);
    w.divine_state.prayer_timeout = 5;
    carry(&mut w, "potion of healing", Buc::Uncursed);
    let mut legacy = w.clone();
    let bridge = install_bridge(&w);
    let events = legacy.step_player_action(ActionAst::Quaff(0));
    let reply = bridge.step_item_effect(ItemEffectAction::Quaff(0)).unwrap();
    assert!(reply.spent_time);
    assert_eq!(reply.events, events);
    let after = bridge.export_native().unwrap();
    assert_eq!(oracle_json(&after), oracle_json(&legacy));
    assert_eq!(after.divine_state.prayer_timeout, 4);
}

// ---------------------------------------------------------------------------
// F-B1PRE-13: the facade item-effects zap reproduces the legacy cursed wand
// backfire (and the Rust-only preflight refusal) bit-for-bit through the
// unchanged 8-candidate batch.
// ---------------------------------------------------------------------------

/// Recorded literals (tests/b1_pre_backfire_tests.rs): gate 0, faces
/// [1, 2, 6], exercise roll 0 / 1.
const B1_FACES_1_2_6: [u64; 2] = [43_693, 165_475];

fn b1_world() -> SimulationWorld {
    let mut w = clean_world(804);
    let pid = w.player_id;
    w.locale = nethacked_types::Locale::En;
    w.billing = Default::default();
    w.object_timers = Default::default();
    w.hero.mount = None;
    w.hero.polymorph = None;
    w.hero.base_hp = 50;
    w.hero.base_max_hp = 50;
    w.arena.actors[pid].hp = 50;
    w.arena.actors[pid].max_hp = 50;
    // maybe_wail is not modelled: turn <= 50.
    w.scheduler.turn = 1;
    w.progress.attr_base[crate::progress::A_STR] = 16;
    w.progress.attr_base[crate::progress::A_CON] = 16;
    w.progress.attr_exercise = [0; 6];
    w
}

fn b1_wand(w: &mut SimulationWorld, buc: Buc, spe: i8) -> ItemId {
    let id = carry(w, "wand of fire", buc);
    w.arena.items[id].enchantment = spe;
    id
}

/// Pins the last reported tier and a seed whose gate draw is the backfire
/// roll (`from` is a recorded literal or 0).
fn b1_ready(w: &mut SimulationWorld, from: u64, dice: usize, accept: impl Fn(&[u32], u32) -> bool) {
    use crate::actions::wand::ports::WandDraw;
    use rand::Rng;
    w.progress.last_reported_encumbrance = w.hero_encumbrance();
    w.rng = (from..from + 2_000_000)
        .map(rand_chacha::ChaCha8Rng::seed_from_u64)
        .find(|rng| {
            let mut rng = rng.clone();
            if WandDraw::Below(100).sample(&mut rng) != 0 {
                return false;
            }
            let faces: Vec<u32> = (0..dice)
                .map(|_| WandDraw::SignedDie(6).sample(&mut rng))
                .collect();
            accept(&faces, rng.random_range(0..2u32))
        })
        .expect("bounded seed search");
}

fn b1_zap(w: &SimulationWorld) -> (item_effects::ItemEffectsReply, SimulationWorld) {
    run_item_effect_oracle(
        w,
        ActionAst::ZapWand {
            dir: Direction::East,
            energy: 6,
        },
        ItemEffectAction::ZapWand {
            dir: Direction::East,
            energy: 6,
        },
    )
}

fn b1_log(text: &str) -> GameEvent {
    GameEvent::LogMessage { text: text.into() }
}

#[test]
fn f_b1_pre_13_facade_positive_backfire_both_rolls_matches_legacy() {
    for roll in [0u32, 1] {
        let mut w = b1_world();
        let id = b1_wand(&mut w, Buc::Cursed, 2);
        b1_ready(&mut w, B1_FACES_1_2_6[roll as usize], 3, |faces, r| {
            faces == [1, 2, 6] && r == roll
        });
        let (reply, legacy) = b1_zap(&w);
        assert!(reply.spent_time);
        assert_eq!(
            reply.events[0],
            b1_log("The wand of fire suddenly explodes!")
        );
        assert!(legacy.arena.items.get(id).is_none());
        assert_eq!(legacy.hero.base_hp, 41);
        assert_eq!(
            legacy.progress.attr_exercise[crate::progress::A_STR],
            -(roll as i8)
        );
    }
}

#[test]
fn f_b1_pre_13_facade_hero_rows_carry_first_non_default_aexe() {
    let mut w = b1_world();
    b1_wand(&mut w, Buc::Cursed, 2);
    b1_ready(&mut w, B1_FACES_1_2_6[1], 3, |faces, r| {
        faces == [1, 2, 6] && r == 1
    });
    assert_eq!(w.progress.attr_exercise, [0; 6]);
    let bridge = install_bridge(&w);
    bridge
        .step_item_effect(ItemEffectAction::ZapWand {
            dir: Direction::East,
            energy: 6,
        })
        .unwrap();
    // The committed Hero owner row persists the non-default AEXE through a
    // capture/reconstruct round trip.
    let wire = bridge.capture().unwrap();
    let reloaded = OwnerBridge::reconstruct(&wire, config(&w)).unwrap();
    let parts = reloaded.partitions().unwrap();
    assert_eq!(
        parts.hero.progress.attr_exercise[crate::progress::A_STR],
        -1
    );
    assert_eq!(
        parts.hero.progress,
        bridge.partitions().unwrap().hero.progress
    );
}

#[test]
fn f_b1_pre_13_facade_fatal_backfire_matches_legacy() {
    let mut w = b1_world();
    let pid = w.player_id;
    let id = b1_wand(&mut w, Buc::Cursed, 1);
    w.hero.base_hp = 2;
    w.arena.actors[pid].hp = 2;
    b1_ready(&mut w, 0, 2, |_, _| true);
    let (reply, legacy) = b1_zap(&w);
    assert!(!reply.spent_time);
    assert_eq!(
        reply.events,
        vec![
            b1_log("The wand of fire suddenly explodes!"),
            b1_log("You die...")
        ]
    );
    assert!(legacy.arena.actors[pid].is_dead);
    assert_eq!(legacy.arena.items[id].enchantment, 0);
}

#[test]
fn f_b1_pre_13_facade_rehumanize_matches_legacy() {
    let mut w = b1_world();
    let pid = w.player_id;
    // EQ03 S5 guard: only the wand carried, nothing worn or wielded, not
    // riding, eyed form, not blind, plain room floor without traps.
    let id = b1_wand(&mut w, Buc::Cursed, 1);
    w.hero.afflictions.transient.blinded = 0;
    w.arena.actors[pid].intrinsics.blind = false;
    w.hero.base_hp = 20;
    w.hero.base_max_hp = 20;
    w.hero.polymorph = Some(nethacked_types::PolymorphForm {
        monster_id: usize::from(nethacked_data::MonsterSpeciesId::GOBLIN.0),
        hp: 1,
        max_hp: 10,
        duration: 100,
    });
    w.arena.actors[pid].hp = 1;
    w.arena.actors[pid].max_hp = 10;
    assert_eq!(w.arena.items_carried_by(pid), vec![id]);
    b1_ready(&mut w, 0, 2, |_, _| true);
    let (reply, legacy) = b1_zap(&w);
    assert!(reply.spent_time);
    assert_eq!(
        reply.events[..2],
        [
            b1_log("The wand of fire suddenly explodes!"),
            b1_log(nethacked_i18n::Messages::revert_form(
                nethacked_types::Locale::En
            ))
        ]
    );
    assert!(legacy.hero.polymorph.is_none());
    assert_eq!(legacy.hero.base_hp, 20);
}

#[test]
fn f_b1_pre_13_facade_encumbrance_report_matches_legacy() {
    use nethacked_core::inventory::EncumbranceTier;
    let mut w = b1_world();
    let load = carry(&mut w, "dagger", Buc::Uncursed);
    w.arena.items[load].weight = w.hero_weight_capacity();
    b1_wand(&mut w, Buc::Cursed, 1);
    b1_ready(&mut w, 0, 2, |_, _| true);
    assert_eq!(
        w.progress.last_reported_encumbrance,
        EncumbranceTier::Burdened
    );
    let (reply, legacy) = b1_zap(&w);
    assert_eq!(
        reply.events[..2],
        [
            b1_log("The wand of fire suddenly explodes!"),
            b1_log("Your movements are now unencumbered.")
        ]
    );
    assert_eq!(
        legacy.progress.last_reported_encumbrance,
        EncumbranceTier::Unencumbered
    );
}

#[test]
fn f_b1_pre_13_facade_billed_retirement_matches_legacy() {
    let mut w = b1_world();
    let id = b1_wand(&mut w, Buc::Cursed, 2);
    w.unpaid_items.push((id, 30));
    w.record_bill_terms(
        id,
        crate::billing::BillTerms {
            billed_quantity: Some(1),
            unit_price: Some(40),
            creditor: None,
            legacy_base_cost: 30,
        },
    )
    .unwrap();
    w.wielded_item = Some(id);
    w.hero.quivered_item = Some(id);
    w.start_object_timer(
        crate::ObjectTimerTarget::Active(id),
        crate::ObjectTimerKind::RotCorpse,
        9,
    )
    .unwrap();
    b1_ready(&mut w, 0, 3, |_, _| true);
    let (reply, legacy) = b1_zap(&w);
    assert!(reply.spent_time);
    assert!(!reply.events.iter().any(|e| matches!(
        e,
        GameEvent::LogMessage { text } if text.contains("dust")
    )));
    assert!(legacy.arena.items.get(id).is_none());
    assert_eq!(legacy.billing.consumed.len(), 1);
    assert!(legacy.unpaid_items.is_empty());
    assert_eq!(
        (legacy.wielded_item, legacy.hero.quivered_item),
        (None, None)
    );
    assert!(legacy.object_timers.entries().is_empty());
}

#[test]
fn f_b1_pre_13_facade_preflight_refusal_matches_legacy() {
    for duplicate in [false, true] {
        let mut w = b1_world();
        let id = b1_wand(&mut w, Buc::Cursed, 2);
        if duplicate {
            w.unpaid_items.push((id, 30));
            w.unpaid_items.push((id, 30));
        } else {
            w.arena.items[id].definition = None;
            w.arena.items[id].name = "wand of unknown provenance".into();
        }
        b1_ready(&mut w, 0, 0, |_, _| true);
        let rng = w.rng.clone();
        let (reply, legacy) = b1_zap(&w);
        assert!(!reply.spent_time);
        assert_eq!(
            reply.events,
            vec![b1_log(
                "You cannot zap that wand: its accounting is inconsistent."
            )]
        );
        assert_eq!(legacy.arena.items[id].enchantment, 2);
        assert_eq!(legacy.rng, rng);
    }
}

#[test]
fn f_b1_pre_13_facade_hero_rows_carry_non_default_tier() {
    use nethacked_core::inventory::EncumbranceTier;
    let mut w = b1_world();
    // Burdened with the wand (907) and without it (900): capacity 850.
    let load = carry(&mut w, "dagger", Buc::Uncursed);
    w.arena.items[load].weight = 900;
    b1_wand(&mut w, Buc::Cursed, 1);
    b1_ready(&mut w, 0, 2, |_, _| true);
    assert_eq!(w.hero_encumbrance(), EncumbranceTier::Burdened);
    // Stale non-default last report: the post-retirement callback reports
    // the decrease and stores Burdened.
    w.progress.last_reported_encumbrance = EncumbranceTier::Stressed;
    let (reply, legacy) = b1_zap(&w);
    assert_eq!(
        reply.events[..2],
        [
            b1_log("The wand of fire suddenly explodes!"),
            b1_log("Your movements are only slowed slightly by your load.")
        ]
    );
    assert_eq!(
        legacy.progress.last_reported_encumbrance,
        EncumbranceTier::Burdened
    );

    // The committed Hero owner row carries the non-default tier through a
    // capture/reconstruct round trip.
    let bridge = install_bridge(&w);
    bridge
        .step_item_effect(ItemEffectAction::ZapWand {
            dir: Direction::East,
            energy: 6,
        })
        .unwrap();
    let wire = bridge.capture().unwrap();
    let reloaded = OwnerBridge::reconstruct(&wire, config(&w)).unwrap();
    let progress = reloaded.partitions().unwrap().hero.progress;
    assert_eq!(
        progress.last_reported_encumbrance,
        legacy.progress.last_reported_encumbrance
    );
    assert_eq!(progress, legacy.progress);
    // skip_serializing_if (progress.rs:61): present because non-default.
    let row = serde_json::to_value(&progress).unwrap();
    assert_eq!(row["last_reported_encumbrance"], "Burdened");
}

// ---------------------------------------------------------------------------
// F-PRE-02/04/05/10 (P11a-P1-PRE-API1): the facade item-effects zap
// reproduces the legacy capacity refusal and unpaid usage fee bit-for-bit,
// and the Billing owner row carries the usage debit.
// ---------------------------------------------------------------------------

const PRE_CAPACITY: &str = "You can't do that while carrying so much stuff.";

/// `b1_world` with the hero at (10,10) inside a shop (5,5)-(17,15) whose
/// live peaceful shopkeeper stands at (7,10), off the East beam; Wis 10.
fn pre_shop_world() -> (SimulationWorld, ActorId) {
    let mut w = b1_world();
    w.progress.attr_base[crate::progress::A_WIS] = 10;
    w.level.rooms.push(nethacked_dungeon::room::Room::new(
        nethacked_dungeon::room::Rect::new(5, 5, 12, 10),
        nethacked_dungeon::RoomType::Shop,
    ));
    let mut keeper = w
        .ruleset
        .create_monster_record_by_id(
            nethacked_data::MonsterSpeciesId::SHOPKEEPER,
            Coord::new_unchecked(7, 10),
            &mut w.rng,
        )
        .unwrap();
    keeper.is_peaceful = true;
    let keeper = w.arena.spawn_actor(keeper);
    (w, keeper)
}

/// A wand of fire with `spe` charges, unpaid at its catalog base cost.
fn pre_unpaid(w: &mut SimulationWorld, buc: Buc, spe: i8) -> ItemId {
    let id = b1_wand(w, buc, spe);
    let base = w
        .ruleset
        .item_by_id(nethacked_data::ItemKindId::WAN_FIRE)
        .unwrap()
        .cost;
    w.unpaid_items.push((id, base));
    w.progress.last_reported_encumbrance = w.hero_encumbrance();
    id
}

/// First seed whose fee-path draws ([3, 3, 19]) satisfy `accept` (the
/// "Hey!" and "Ahem." flags and the RNG after them).
fn pre_seed(
    accept: impl Fn(bool, bool, &mut rand_chacha::ChaCha8Rng) -> bool,
) -> rand_chacha::ChaCha8Rng {
    use crate::actions::wand::ports::WandDraw;
    (0u64..100_000)
        .map(rand_chacha::ChaCha8Rng::seed_from_u64)
        .find(|rng| {
            let mut rng = rng.clone();
            let hey = WandDraw::Below(3).sample(&mut rng) == 0;
            let ahem = WandDraw::Below(3).sample(&mut rng) == 0;
            WandDraw::Below(19).sample(&mut rng);
            accept(hey, ahem, &mut rng)
        })
        .expect("bounded seed search")
}

fn pre_debit(w: &SimulationWorld, keeper: ActorId, amount: u64) -> crate::billing::UsageDebit {
    crate::billing::UsageDebit {
        creditor: crate::billing::BillCreditor {
            branch: w.current_branch,
            depth: w.depth,
            shopkeeper: keeper,
        },
        amount,
    }
}

#[test]
fn f_pre_02_facade_capacity_refusal_matches_legacy() {
    use nethacked_core::inventory::EncumbranceTier;
    for (num, den, tier) in [
        (11u32, 4u32, EncumbranceTier::Overtaxed),
        (4, 1, EncumbranceTier::Overloaded),
    ] {
        let (mut w, _) = pre_shop_world();
        let id = pre_unpaid(&mut w, Buc::Cursed, 1);
        let load = carry(&mut w, "dagger", Buc::Uncursed);
        w.arena.items[load].weight = w.hero_weight_capacity() * num / den;
        assert_eq!(w.hero_encumbrance(), tier);
        let rng = w.rng.clone();
        for (ast, action) in [
            (
                ActionAst::ZapWand {
                    dir: Direction::East,
                    energy: 6,
                },
                ItemEffectAction::ZapWand {
                    dir: Direction::East,
                    energy: 6,
                },
            ),
            (
                ActionAst::ZapSelectedWand {
                    item_index: u32::MAX,
                    expected_item: Some(id),
                    dir: Direction::East,
                    energy: 6,
                },
                ItemEffectAction::ZapSelectedWand {
                    item_index: u32::MAX,
                    expected_item: Some(id),
                    dir: Direction::East,
                    energy: 6,
                },
            ),
        ] {
            let (reply, legacy) = run_item_effect_oracle(&w, ast, action);
            assert!(!reply.spent_time);
            assert_eq!(reply.events, vec![b1_log(PRE_CAPACITY)]);
            assert_eq!(legacy.rng, rng);
            assert!(legacy.billing.usage_debits.is_empty());
            assert_eq!(legacy.arena.items[id].enchantment, 1);
        }
    }
}

#[test]
fn f_pre_04_facade_usage_fee_matches_legacy() {
    for hey in [false, true] {
        for ahem in [false, true] {
            let (mut w, keeper) = pre_shop_world();
            let id = pre_unpaid(&mut w, Buc::Uncursed, 1);
            w.rng = pre_seed(|h, a, _| h == hey && a == ahem);
            let (reply, legacy) = b1_zap(&w);
            assert!(reply.spent_time);
            let text = format!(
                "\"{}{}Usage fee, 233 zorkmids.\"",
                if hey { "Hey!  " } else { "" },
                if ahem { "Ahem.  " } else { "" }
            );
            assert_eq!(reply.events[0], b1_log(&text));
            assert!(matches!(reply.events[1], GameEvent::BeamPropagated { .. }));
            assert_eq!(
                legacy.billing.usage_debits,
                vec![pre_debit(&w, keeper, 233)]
            );
            assert_eq!(legacy.unpaid_items, w.unpaid_items);
            assert_eq!(legacy.arena.items[id].enchantment, 0);
        }
    }
    // Cursed: [3, 3, 19, 100]; the debit survives the billed retirement.
    let (mut w, keeper) = pre_shop_world();
    let id = pre_unpaid(&mut w, Buc::Cursed, 1);
    w.rng = pre_seed(|_, _, after| {
        crate::actions::wand::ports::WandDraw::Below(100).sample(after) == 0
    });
    let (reply, legacy) = b1_zap(&w);
    assert!(reply.spent_time);
    assert_eq!(
        reply.events[1],
        b1_log("The wand of fire suddenly explodes!")
    );
    assert!(legacy.arena.items.get(id).is_none());
    assert_eq!(legacy.billing.consumed.len(), 1);
    assert!(legacy.unpaid_items.is_empty());
    assert_eq!(
        legacy.billing.usage_debits,
        vec![pre_debit(&w, keeper, 233)]
    );
}

#[test]
fn f_pre_04_facade_hallucinated_currency_matches_legacy() {
    // [3, 3, 21, 19]: the currency roll (invent.c:1550) after both prefixes.
    let mut words = std::collections::BTreeSet::new();
    for seed in 0..8u64 {
        let (mut w, keeper) = pre_shop_world();
        pre_unpaid(&mut w, Buc::Uncursed, 1);
        w.hero.afflictions.transient.hallucinating = 30;
        w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let (reply, legacy) = b1_zap(&w);
        assert!(reply.spent_time);
        let GameEvent::LogMessage { text } = &reply.events[0] else {
            panic!("{:?}", reply.events);
        };
        let word = text
            .split_once("Usage fee, 233 ")
            .and_then(|(_, tail)| tail.strip_suffix(".\""))
            .expect("usage fee line");
        words.insert(word.to_string());
        assert_eq!(
            legacy.billing.usage_debits,
            vec![pre_debit(&w, keeper, 233)]
        );
    }
    assert!(words.len() > 1, "{words:?}");
}

#[test]
fn f_pre_05_facade_quarter_and_zero_fees_match_legacy() {
    // spe 3: 233 / 4.
    let (mut w, keeper) = pre_shop_world();
    pre_unpaid(&mut w, Buc::Uncursed, 3);
    w.rng = pre_seed(|hey, ahem, _| !hey && !ahem);
    let (reply, legacy) = b1_zap(&w);
    assert_eq!(reply.events[0], b1_log("\"Usage fee, 58 zorkmids.\""));
    assert_eq!(legacy.billing.usage_debits, vec![pre_debit(&w, keeper, 58)]);
    // Zero fee (base 1, spe 3): no line, draw or debit.
    let (mut w, _) = pre_shop_world();
    let id = pre_unpaid(&mut w, Buc::Uncursed, 3);
    w.unpaid_items = vec![(id, 1)];
    let (reply, legacy) = b1_zap(&w);
    assert!(matches!(reply.events[0], GameEvent::BeamPropagated { .. }));
    assert!(legacy.billing.usage_debits.is_empty());
}

#[test]
fn f_pre_10_facade_owner_row_carries_the_usage_debit() {
    let (mut w, keeper) = pre_shop_world();
    pre_unpaid(&mut w, Buc::Uncursed, 1);
    let free = w.clone();
    w.rng = pre_seed(|_, _, _| true);
    let bridge = install_bridge(&w);
    bridge
        .step_item_effect(ItemEffectAction::ZapWand {
            dir: Direction::East,
            energy: 6,
        })
        .unwrap();
    let wire = bridge.capture().unwrap();
    let reloaded = OwnerBridge::reconstruct(&wire, config(&w)).unwrap();
    let billing = reloaded.partitions().unwrap().billing.billing;
    assert_eq!(billing.usage_debits, vec![pre_debit(&w, keeper, 233)]);
    assert_eq!(billing, bridge.partitions().unwrap().billing.billing);
    assert_eq!(
        reloaded.export_native().unwrap().billing.usage_debits,
        billing.usage_debits
    );
    // Fee-free (no shop): the committed row has no usage_debits key.
    let mut free = free;
    free.level.rooms.clear();
    let bridge = install_bridge(&free);
    bridge
        .step_item_effect(ItemEffectAction::ZapWand {
            dir: Direction::East,
            energy: 6,
        })
        .unwrap();
    let wire = bridge.capture().unwrap();
    let reloaded = OwnerBridge::reconstruct(&wire, config(&free)).unwrap();
    let row = serde_json::to_value(reloaded.partitions().unwrap().billing.billing).unwrap();
    assert!(row.get("usage_debits").is_none(), "{row}");
}

// ---------------------------------------------------------------------------
// P11a-C1-IN1 (F05, F06, F09, F10-zero): the facade item-effects zap applies
// the source signed charge law and the borrowed LIFE dust twin bit-for-bit
// like the legacy route (World finalizer), with RNG equality and a
// capture/reconstruct round trip of the committed rows.
// ---------------------------------------------------------------------------

const IN1_NOTHING: &str = "Nothing happens.";
const IN1_WREST: &str = "You wrest one last charge from the worn-out wand.";

/// First seed from `from` accepted by an independent `random_range` oracle
/// over the action-owned draws ([121], then [100] and d6 when reached).
fn in1_seed(
    from: u64,
    accept: impl Fn(&mut rand_chacha::ChaCha8Rng) -> bool,
) -> rand_chacha::ChaCha8Rng {
    (from..from + 5_000_000)
        .map(rand_chacha::ChaCha8Rng::seed_from_u64)
        .find(|rng| accept(&mut rng.clone()))
        .expect("bounded seed search")
}

/// The oracle (legacy vs facade), then the committed rows of a second facade
/// run through capture/reconstruct equal the legacy world, RNG included.
fn in1_zap(
    w: &SimulationWorld,
    selected: Option<ItemId>,
) -> (item_effects::ItemEffectsReply, SimulationWorld) {
    let (ast, action) = match selected {
        None => (
            ActionAst::ZapWand {
                dir: Direction::East,
                energy: 6,
            },
            ItemEffectAction::ZapWand {
                dir: Direction::East,
                energy: 6,
            },
        ),
        Some(id) => {
            let index = w
                .arena
                .items_carried_by(w.player_id)
                .iter()
                .position(|&item| item == id)
                .unwrap() as u32;
            (
                ActionAst::ZapSelectedWand {
                    item_index: index,
                    expected_item: Some(id),
                    dir: Direction::East,
                    energy: 6,
                },
                ItemEffectAction::ZapSelectedWand {
                    item_index: index,
                    expected_item: Some(id),
                    dir: Direction::East,
                    energy: 6,
                },
            )
        }
    };
    let (reply, legacy) = run_item_effect_oracle(w, ast, action.clone());
    let bridge = install_bridge(w);
    assert_eq!(
        bridge.step_item_effect(action).unwrap().events,
        reply.events
    );
    let reloaded = OwnerBridge::reconstruct(&bridge.capture().unwrap(), config(w)).unwrap();
    let after = reloaded.export_native().unwrap();
    assert_eq!(oracle_json(&after), oracle_json(&legacy));
    assert_eq!(after.rng, legacy.rng);
    (reply, legacy)
}

fn in1_dusts(events: &[GameEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("dust")))
        .count()
}

#[test]
fn in1_f05_facade_negative_dust_matches_legacy() {
    for (spe, buc, quantity, selected, billed) in [
        (-1i8, Buc::Uncursed, 1u32, false, false),
        (-1, Buc::Cursed, 3, true, true),
        (-128, Buc::Blessed, 3, false, true),
        (-128, Buc::Cursed, 1, true, false),
    ] {
        let case = format!("spe {spe} {buc:?} q{quantity} selected {selected} billed {billed}");
        let mut w = b1_world();
        // Fresh arena: carried order is spawn order; ZapWand takes the first.
        let (chosen, other) = if selected {
            let other = b1_wand(&mut w, Buc::Uncursed, 4);
            (b1_wand(&mut w, buc, spe), other)
        } else {
            let chosen = b1_wand(&mut w, buc, spe);
            (chosen, b1_wand(&mut w, Buc::Uncursed, 4))
        };
        w.arena.items[chosen].quantity = quantity;
        if billed {
            w.unpaid_items.push((chosen, 30));
            w.record_bill_terms(
                chosen,
                crate::billing::BillTerms {
                    billed_quantity: Some(quantity),
                    unit_price: Some(40),
                    creditor: None,
                    legacy_base_cost: 30,
                },
            )
            .unwrap();
        }
        w.wielded_item = Some(chosen);
        w.hero.quivered_item = Some(chosen);
        w.progress.last_reported_encumbrance = w.hero_encumbrance();
        let rng = w.rng.clone();
        let (reply, legacy) = in1_zap(&w, selected.then_some(chosen));
        assert!(reply.spent_time, "{case}");
        let dust = if quantity == 1 {
            "The wand of fire turns to dust."
        } else {
            "The wands of fire turn to dust."
        };
        assert_eq!(
            reply.events[..2],
            [b1_log(IN1_NOTHING), b1_log(dust)],
            "{case}"
        );
        assert_eq!(in1_dusts(&reply.events), 1, "{case}");
        assert!(legacy.arena.items.get(chosen).is_none(), "{case}");
        assert_eq!(legacy.arena.items[other].enchantment, 4, "{case}");
        assert_eq!(
            (legacy.wielded_item, legacy.hero.quivered_item),
            (None, None)
        );
        assert!(legacy.unpaid_items.is_empty(), "{case}");
        assert_eq!(legacy.billing.consumed.len(), usize::from(billed), "{case}");
        if billed {
            assert_eq!(legacy.billing.consumed[0].object.quantity, quantity);
        }
        // No action-owned draw: a Wait twin without the wand is identical.
        let mut twin = w.clone();
        twin.arena.items.remove(chosen);
        twin.unpaid_items.clear();
        twin.billing = legacy.billing.clone();
        twin.wielded_item = None;
        twin.hero.quivered_item = None;
        assert_eq!(twin.rng, rng);
        let twin_events = twin.step_player_action(ActionAst::Wait);
        assert_eq!(reply.events[2..], twin_events[..], "{case}");
        assert_eq!(oracle_json(&legacy), oracle_json(&twin), "{case}");
    }
}

#[test]
fn in1_f06_facade_zero_failed_wrest_spends_one_draw_like_legacy() {
    use rand::Rng;
    for (buc, draw, selected) in [
        (Buc::Uncursed, 1u32, true),
        (Buc::Cursed, 120, false),
        (Buc::Cursed, 1, true),
        (Buc::Uncursed, 120, false),
    ] {
        let case = format!("{buc:?} draw {draw} selected {selected}");
        let mut w = b1_world();
        let id = b1_wand(&mut w, buc, 0);
        w.progress.last_reported_encumbrance = w.hero_encumbrance();
        w.rng = in1_seed(0, |rng| rng.random_range(0..121u32) == draw);
        let (reply, legacy) = in1_zap(&w, selected.then_some(id));
        assert!(reply.spent_time, "{case}");
        assert_eq!(reply.events[0], b1_log(IN1_NOTHING), "{case}");
        assert_eq!(legacy.arena.items[id].enchantment, 0, "{case}");
        // No backfire draw: a Wait twin advanced by exactly the wrest draw.
        let mut twin = w.clone();
        let _ = twin.rng.random_range(0..121u32);
        let twin_events = twin.step_player_action(ActionAst::Wait);
        assert_eq!(reply.events[1..], twin_events[..], "{case}");
        assert_eq!(oracle_json(&legacy), oracle_json(&twin), "{case}");
        assert_eq!(legacy.rng, twin.rng, "{case}");
    }
}

#[test]
fn in1_f10_facade_zero_cursed_wrest_without_backfire_dusts_like_legacy() {
    use rand::Rng;
    let mut w = b1_world();
    let id = b1_wand(&mut w, Buc::Cursed, 0);
    w.progress.last_reported_encumbrance = w.hero_encumbrance();
    // [121 -> 0, 100 -> nonzero].
    w.rng = in1_seed(0, |rng| {
        rng.random_range(0..121u32) == 0 && rng.random_range(0..100u32) != 0
    });
    let (reply, legacy) = in1_zap(&w, None);
    assert!(reply.spent_time);
    assert_eq!(reply.events[0], b1_log(IN1_WREST));
    assert!(matches!(reply.events[1], GameEvent::BeamPropagated { .. }));
    assert_eq!(reply.events[2], b1_log("The wand of fire turns to dust."));
    assert_eq!(in1_dusts(&reply.events), 1);
    assert!(legacy.arena.items.get(id).is_none());
}

#[test]
fn in1_f09_facade_zero_cursed_wrest_backfire_matches_legacy() {
    use rand::Rng;
    let mut w = b1_world();
    let id = b1_wand(&mut w, Buc::Cursed, 0);
    w.progress.last_reported_encumbrance = w.hero_encumbrance();
    // [121 -> 0, 100 -> 0, d(1, 6) -> 6]; from the b1_pre recorded literal.
    w.rng = in1_seed(98_634, |rng| {
        rng.random_range(0..121u32) == 0
            && rng.random_range(0..100u32) == 0
            && rng.random_range(1..=6i32) == 6
    });
    let (reply, legacy) = in1_zap(&w, Some(id));
    assert!(reply.spent_time);
    assert_eq!(
        reply.events[..2],
        [
            b1_log(IN1_WREST),
            b1_log("The wand of fire suddenly explodes!")
        ]
    );
    assert_eq!(in1_dusts(&reply.events), 0);
    assert!(!reply
        .events
        .iter()
        .any(|e| matches!(e, GameEvent::BeamPropagated { .. })));
    assert!(legacy.arena.items.get(id).is_none());
    assert_eq!(legacy.hero.base_hp, 44);
}
