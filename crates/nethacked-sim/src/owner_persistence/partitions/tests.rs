//! Tests of the native partitions (split out of `partitions.rs`).

use super::*;
use crate::owner_persistence::PreparedNativeImport;
use crate::world::BillTerms;
use nethacked_arena::ItemLocation;
use nethacked_data::MonsterSpeciesId;
use rand::RngCore;

fn fixture() -> (NativePartitions, Arc<Ruleset>, RulesetRef) {
    let mut w = SimulationWorld::new_with_seed(804);
    w.hero.skills.skills.clear();
    w.player_gold = 171;
    w.player_nutrition = 613;
    w.player_luck = -3;
    w.priest_cheapskate = 7;
    w.max_event_log_len = Some(43);
    let name = &w
        .ruleset
        .monster_by_id(MonsterSpeciesId::HUMAN)
        .unwrap()
        .name;
    let item = w
        .ruleset
        .create_corpse_record(name, ItemLocation::CarriedBy(w.player_id))
        .unwrap();
    // Vacant generations in both arenas must survive separate codecs.
    let dead_item = w.arena.spawn_item(item.clone());
    w.arena.items.remove(dead_item);
    let live_item = w.arena.spawn_item(item.clone());
    let dead_item = w.arena.spawn_item(item.clone());
    w.arena.items.remove(dead_item);
    let actor = w.arena.actors[w.player_id].clone();
    let dead_actor = w.arena.spawn_actor(actor);
    w.arena.actors.remove(dead_actor);
    let wand = w
        .ruleset
        .create_item_record(
            "wand of fire",
            ItemLocation::CarriedBy(w.player_id),
            nethacked_types::Buc::Uncursed,
        )
        .unwrap();
    let billed_item = w.arena.spawn_item(wand);
    w.unpaid_items.push((billed_item, 19));
    w.record_bill_terms(
        billed_item,
        BillTerms {
            billed_quantity: Some(1),
            unit_price: Some(19),
            creditor: None,
            legacy_base_cost: 19,
        },
    )
    .unwrap();
    for depth in [9, 3] {
        w.stored_levels.push((
            (w.current_branch, depth),
            StoredLevel {
                level: w.level.clone(),
                items: vec![(live_item, item.clone())],
                monsters: vec![(w.player_id, w.arena.actors[w.player_id].clone())],
                unpaid_items: vec![],
            },
        ));
    }
    w.start_object_timer(
        crate::ObjectTimerTarget::Active(live_item),
        crate::ObjectTimerKind::RotCorpse,
        77,
    )
    .unwrap();
    let ruleset = w.ruleset.clone();
    let reference = w.ruleset_ref.clone();
    let json = w.to_save_json().unwrap();
    let parts = PreparedNativeImport::bounded(&json, json.len(), ruleset.clone(), &reference)
        .unwrap()
        .partition()
        .unwrap();
    (parts, ruleset, reference)
}

#[test]
fn nine_independent_codecs_preserve_native_state_order_and_allocation() {
    let (parts, ruleset, reference) = fixture();
    let before = parts
        .clone()
        .into_native(ruleset.clone(), &reference)
        .unwrap();
    let wire = before.to_save_json().unwrap();
    // Native serialization is the oracle for allocator-state continuation.
    let mut expected: SimulationWorld = serde_json::from_str(&wire).unwrap();
    macro_rules! codec {
        ($field:ident) => {
            serde_json::from_slice(
                &serde_json::to_vec(&serde_json::to_value(&parts.$field).unwrap()).unwrap(),
            )
            .unwrap()
        };
    }
    let decoded = NativePartitions {
        geography: codec!(geography),
        objects: codec!(objects),
        actors: codec!(actors),
        hero: codec!(hero),
        equipment: codec!(equipment),
        billing: codec!(billing),
        clock: codec!(clock),
        random: codec!(random),
        session: codec!(session),
    };
    let mut restored = decoded.into_native(ruleset, &reference).unwrap();
    assert_eq!(
        serde_json::to_value(&restored).unwrap(),
        serde_json::to_value(&expected).unwrap()
    );
    assert_eq!(restored.to_save_json().unwrap(), wire);
    assert_eq!(restored.outstanding_bills(), before.outstanding_bills());
    assert_eq!(restored.rng.next_u64(), expected.rng.next_u64());
    assert_eq!(
        restored
            .stored_levels
            .iter()
            .map(|(key, _)| *key)
            .collect::<Vec<_>>(),
        before
            .stored_levels
            .iter()
            .map(|(key, _)| *key)
            .collect::<Vec<_>>()
    );
    let item = before.arena.items.values().next().unwrap().clone();
    let actor = before.arena.actors[before.player_id].clone();
    assert_eq!(
        restored.arena.spawn_item(item.clone()),
        expected.arena.spawn_item(item)
    );
    assert_eq!(
        restored.arena.spawn_actor(actor.clone()),
        expected.arena.spawn_actor(actor)
    );
}

#[test]
fn owner_payloads_reject_foreign_fields_and_incomplete_cached_routing() {
    let (parts, ruleset, reference) = fixture();
    let mut payload = serde_json::to_value(&parts.objects).unwrap();
    payload["player_gold"] = serde_json::json!(123);
    assert!(serde_json::from_value::<ObjectsState>(payload).is_err());
    let mut truncated = parts.clone();
    truncated.objects.stored_items.pop();
    assert!(truncated.into_native(ruleset.clone(), &reference).is_err());
    let mut foreign = reference.clone();
    foreign.id.push_str("-foreign");
    assert!(matches!(
        parts.into_native(ruleset, &foreign),
        Err(LoadError::RulesetMismatch { .. })
    ));
}
