//! P11a-C1-LIFE-API1 fixtures: the public World wand-lifetime finalizer.
//! Explicit survivor/generation/signed-negative admission, bounded dust text,
//! matching-only reference/timer cleanup, private bill commit, and atomic
//! preflight refusals. No wand activation, settlement or continuation.
use nethacked_arena::{ItemId, ItemLocation};

use nethacked_data::{CharacterConfig, ItemKindId as I};
use nethacked_sim::actions::equipment::Dressing;
use nethacked_sim::world::{
    BillCreditor, BillError, BillTerms, BillValuation, StoredLevel, WholeDisposal,
};
use nethacked_sim::{GameEvent, ObjectTimerKind, ObjectTimerTarget, SimulationWorld, WornMask};
use nethacked_types::{BranchId, Buc, Coord, Tile};
use rand::RngCore;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn world() -> SimulationWorld {
    let mut w = one_hero::with(33, CharacterConfig::default());
    w.arena.actors.retain(|id, _| id == w.player_id);
    w.arena.items.clear();
    w.unpaid_items.clear();
    w.billing = Default::default();
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.object_timers = Default::default();
    w.set_oc_name_known(I::WAN_FIRE, true);
    w.set_uwep(None);
    w.set_uquiver(None);
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[w.player_id].coord = Coord::new_unchecked(20, 10);
    w.arena.actors[w.player_id].hp = 1000;
    w.arena.actors[w.player_id].max_hp = 1000;
    w.scheduler.hero_energy = 12;
    w.scheduler.hero_speed = 12;
    w
}

fn wand(w: &mut SimulationWorld, q: u32, enchantment: i8) -> ItemId {
    let mut object = w
        .ruleset
        .create_item_record_by_id(
            I::WAN_FIRE,
            ItemLocation::CarriedBy(w.player_id),
            Buc::Uncursed,
        )
        .unwrap();
    object.quantity = q;
    object.weight = q * 7;
    object.enchantment = enchantment;
    w.arena.spawn_item(object)
}

fn terms(w: &SimulationWorld, q: u32) -> BillTerms {
    BillTerms {
        billed_quantity: Some(q),
        unit_price: Some(40),
        legacy_base_cost: 30,
        creditor: Some(BillCreditor {
            branch: w.current_branch,
            depth: w.depth,
            shopkeeper: w.player_id,
        }),
    }
}

fn raw(w: &SimulationWorld) -> Vec<u8> {
    serde_json::to_vec(&serde_json::to_value(w).unwrap()).unwrap()
}

// A refused operation changes no observable state, save bytes or RNG draw.
fn atomic<T>(w: &mut SimulationWorld, operation: impl FnOnce(&mut SimulationWorld) -> T) -> T {
    let before = raw(w);
    let saved = w.to_save_json().unwrap();
    let next = w.rng.clone().next_u64();
    let result = operation(w);
    assert_eq!(raw(w), before);
    assert_eq!(w.to_save_json().unwrap(), saved);
    assert_eq!(w.rng.clone().next_u64(), next);
    result
}

fn dust_event(q: u32) -> GameEvent {
    GameEvent::LogMessage {
        text: if q == 1 {
            "The wand of fire turns to dust.".into()
        } else {
            "The wands of fire turn to dust.".into()
        },
    }
}

fn life_case(q: u32, billed: bool) {
    let mut w = world();
    let id = wand(&mut w, q, -1);
    // The dust text uses the canonical definition name, not the display name.
    w.arena.items[id].name = "renamed display".into();
    let receipt = terms(&w, q);
    if billed {
        w.unpaid_items.push((id, 30));
        w.record_bill_terms(id, receipt.clone()).unwrap();
    }
    // An unrelated billed wand must survive untouched.
    let other = wand(&mut w, 1, 5);
    w.unpaid_items.push((other, 30));
    let other_terms = terms(&w, 1);
    w.record_bill_terms(other, other_terms.clone()).unwrap();
    let mut snapshot = w.arena.items[id].clone();
    snapshot.location = ItemLocation::Limbo;
    let rng = w.rng.clone();
    let scheduler = serde_json::to_value(w.scheduler).unwrap();
    let turn = w.scheduler.turn;
    let mut events = Vec::new();
    assert_eq!(
        w.finalize_wand_lifetime(Some(id), &mut events),
        Ok(Some(if billed {
            WholeDisposal::RetainedBilled { origin: id }
        } else {
            WholeDisposal::Unbilled { origin: id }
        }))
    );
    // Exact bounded dust text; dust precedes terminal removal.
    assert_eq!(events, vec![dust_event(q)]);
    // The entire generation disappears, never q3 -> q2.
    assert!(w.arena.items.get(id).is_none());
    assert!(!w.arena.items_carried_by(w.player_id).contains(&id));
    assert!(!w.is_unpaid(id));
    assert!(w.billing.live_terms.iter().all(|(i, _)| *i != id));
    // No RNG, clock or scheduler spending.
    assert_eq!(w.rng, rng);
    assert_eq!(serde_json::to_value(w.scheduler).unwrap(), scheduler);
    assert_eq!(w.scheduler.turn, turn);
    if billed {
        // Exactly one consumed Limbo object retains original quantity and terms.
        assert_eq!(w.billing.consumed.len(), 1);
        let record = &w.billing.consumed[0];
        assert_eq!(record.origin, id);
        assert_eq!(record.object, snapshot);
        assert_eq!(record.terms, receipt);
        // Outstanding liability is unchanged and useup=true.
        let views = w.outstanding_bills();
        assert_eq!(views.len(), 2);
        let view = views.iter().find(|v| v.origin == id).unwrap();
        assert!(view.outstanding && view.useup);
        assert_eq!(view.object.as_ref(), Some(&snapshot));
        assert_eq!(view.terms, receipt);
        assert_eq!(
            view.valuation,
            BillValuation::Known {
                total: 40 * u64::from(q)
            }
        );
    } else {
        // Unbilled retirement creates no consumed bill or liability.
        assert!(w.billing.consumed.is_empty());
        assert_eq!(w.outstanding_bills().len(), 1);
    }
    // The unrelated bill is preserved.
    assert!(w.arena.items.get(other).is_some());
    assert!(w.is_unpaid(other));
    assert_eq!(w.billing.live_terms, vec![(other, other_terms)]);
    let other_view = w
        .outstanding_bills()
        .into_iter()
        .find(|v| v.origin == other)
        .unwrap();
    assert!(other_view.outstanding && !other_view.useup);
}

#[test]
fn life_q1_billed() {
    life_case(1, true);
}

#[test]
fn life_q1_unbilled() {
    life_case(1, false);
}

#[test]
fn life_q3_billed() {
    life_case(3, true);
}

#[test]
fn life_q3_unbilled() {
    life_case(3, false);
}

#[test]
fn life_nonnegative_survival() {
    for q in [1, 3] {
        for billed in [false, true] {
            for enchantment in [0, 1, 127] {
                let mut w = world();
                let id = wand(&mut w, q, enchantment);
                if billed {
                    w.unpaid_items.push((id, 30));
                    w.record_bill_terms(id, terms(&w, q)).unwrap();
                }
                let before = raw(&w);
                let saved = w.to_save_json().unwrap();
                let rng = w.rng.clone();
                let mut events = Vec::new();
                // A valid surviving nonnegative-charge wand is unchanged.
                assert_eq!(w.finalize_wand_lifetime(Some(id), &mut events), Ok(None));
                assert!(events.is_empty());
                assert_eq!(raw(&w), before);
                assert_eq!(w.to_save_json().unwrap(), saved);
                assert_eq!(w.rng, rng);
                assert!(w.billing.consumed.is_empty());
                assert!(w.arena.items.get(id).is_some());
                if billed {
                    // No dust, cleanup or bill conversion.
                    assert_eq!(w.billing.live_terms.len(), 1);
                    assert!(w.is_unpaid(id));
                }
            }
        }
    }
    // The negative boundary -128 follows the signed retirement predicate
    // without wrapping or charge mutation.
    let mut w = world();
    let id = wand(&mut w, 1, -128);
    w.unpaid_items.push((id, 30));
    w.record_bill_terms(id, terms(&w, 1)).unwrap();
    let mut events = Vec::new();
    assert_eq!(
        w.finalize_wand_lifetime(Some(id), &mut events),
        Ok(Some(WholeDisposal::RetainedBilled { origin: id }))
    );
    assert_eq!(events, vec![dust_event(1)]);
    assert!(w.arena.items.get(id).is_none());
    assert_eq!(w.billing.consumed.len(), 1);
    assert_eq!(w.billing.consumed[0].object.enchantment, -128);
    assert_eq!(w.billing.consumed[0].object.quantity, 1);
}

#[test]
fn life_cleared_partial_same_generation() {
    let mut w = world();
    let id = wand(&mut w, 3, -1);
    // Effect fixture: q3 -> q2 partial destruction while the original
    // generation remains present and negative.
    w.arena.items[id].quantity = 2;
    w.arena.items[id].weight = 2 * 7;
    let before = raw(&w);
    let mut events = Vec::new();
    // The effect cleared its survivor result: LIFE changes nothing.
    assert_eq!(w.finalize_wand_lifetime(None, &mut events), Ok(None));
    assert!(events.is_empty());
    assert_eq!(raw(&w), before);
    assert_eq!(w.arena.items[id].quantity, 2);
    assert_eq!(w.arena.items[id].enchantment, -1);
}

#[test]
fn life_absent_reused_duplicate() {
    // None is a complete no-op.
    let mut w = world();
    let before = raw(&w);
    let mut events = Vec::new();
    assert_eq!(w.finalize_wand_lifetime(None, &mut events), Ok(None));
    assert!(events.is_empty());
    assert_eq!(raw(&w), before);

    // Absent identity and replacement in a reused slot with a different
    // generation: no event, cleanup, receipt or liability.
    let stale = wand(&mut w, 1, -1);
    w.arena.items.remove(stale);
    let replacement = wand(&mut w, 1, -1);
    assert_ne!(replacement, stale);
    let before = raw(&w);
    let mut events = Vec::new();
    assert_eq!(w.finalize_wand_lifetime(Some(stale), &mut events), Ok(None));
    assert!(events.is_empty());
    assert_eq!(raw(&w), before);
    assert!(w.arena.items.get(replacement).is_some());

    // Repeated call after billed retirement.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    w.unpaid_items.push((id, 30));
    w.record_bill_terms(id, terms(&w, 1)).unwrap();
    let mut events = Vec::new();
    assert_eq!(
        w.finalize_wand_lifetime(Some(id), &mut events),
        Ok(Some(WholeDisposal::RetainedBilled { origin: id }))
    );
    assert_eq!(events.len(), 1);
    let before = raw(&w);
    let mut events = Vec::new();
    assert_eq!(w.finalize_wand_lifetime(Some(id), &mut events), Ok(None));
    assert!(events.is_empty());
    assert_eq!(raw(&w), before);
    assert_eq!(w.billing.consumed.len(), 1);

    // Repeated call after unbilled retirement.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    let mut events = Vec::new();
    assert_eq!(
        w.finalize_wand_lifetime(Some(id), &mut events),
        Ok(Some(WholeDisposal::Unbilled { origin: id }))
    );
    let before = raw(&w);
    let mut events = Vec::new();
    assert_eq!(w.finalize_wand_lifetime(Some(id), &mut events), Ok(None));
    assert!(events.is_empty());
    assert_eq!(raw(&w), before);
    assert!(w.billing.consumed.is_empty());
}

#[test]
fn life_matching_references_and_timers() {
    let mut w = world();
    let target = wand(&mut w, 1, -1);
    // An unrelated legitimate armor item must survive untouched.
    let other = w
        .ruleset
        .create_item_record_by_id(
            I::GRAY_DRAGON_SCALE_MAIL,
            ItemLocation::CarriedBy(w.player_id),
            Buc::Uncursed,
        )
        .unwrap();
    let other = w.arena.spawn_item(other);
    let other_record = w.arena.items[other].clone();
    w.set_uwep(Some(target));
    w.set_uquiver(Some(target));
    w.setworn(Some(target), WornMask::W_ARM);
    w.setworn(Some(other), WornMask::W_ARMH);
    w.set_dressing(Some(Dressing {
        item: target,
        putting_on: true,
        turns_left: 3,
    }));
    w.start_object_timer(
        ObjectTimerTarget::Active(target),
        ObjectTimerKind::RotCorpse,
        9,
    )
    .unwrap();
    w.start_object_timer(
        ObjectTimerTarget::Active(target),
        ObjectTimerKind::ReviveMonster,
        8,
    )
    .unwrap();
    w.start_object_timer(
        ObjectTimerTarget::Active(other),
        ObjectTimerKind::RotCorpse,
        7,
    )
    .unwrap();
    let expected_timers: Vec<_> = w
        .object_timers
        .entries()
        .iter()
        .copied()
        .filter(|timer| timer.target != ObjectTimerTarget::Active(target))
        .collect();
    let max_serial = w
        .object_timers
        .entries()
        .iter()
        .map(|timer| timer.serial)
        .max()
        .unwrap();
    let rng = w.rng.clone();
    let scheduler = serde_json::to_value(w.scheduler).unwrap();
    // A sentinel AC proves recomputation happens exactly when equipment changes.
    w.arena.actors[w.player_id].ac = 999;
    let mut events = Vec::new();
    assert_eq!(
        w.finalize_wand_lifetime(Some(target), &mut events),
        Ok(Some(WholeDisposal::Unbilled { origin: target }))
    );
    assert_eq!(events, vec![dust_event(1)]);
    // Matching wield/quiver cleared; synthetic armor/dressing cleared by
    // matching identity only.
    assert_eq!(w.uwep(), None);
    assert_eq!(w.uquiver(), None);
    let armor: Vec<_> = w.worn().armor().collect();
    assert_eq!(armor, vec![(WornMask::W_ARMH, other)]);
    assert_eq!(w.dressing(), None);
    // AC recomputed from the surviving equipment.
    assert_eq!(w.arena.actors[w.player_id].ac, w.compute_hero_ac());
    assert_ne!(w.arena.actors[w.player_id].ac, 999);
    // All matching active timers cancelled without callbacks; unrelated
    // timers keep their ordering and serials.
    assert_eq!(w.object_timers.entries(), expected_timers.as_slice());
    // RNG, clock and scheduler unchanged.
    assert_eq!(w.rng, rng);
    assert_eq!(serde_json::to_value(w.scheduler).unwrap(), scheduler);
    // The timer insertion counter is preserved: the next serial continues.
    let serial = w
        .start_object_timer(
            ObjectTimerTarget::Active(other),
            ObjectTimerKind::ReviveMonster,
            5,
        )
        .unwrap();
    assert_eq!(serial, max_serial + 1);
    // The unrelated legitimate armor is untouched.
    assert_eq!(w.arena.items[other], other_record);

    // Wield/quiver-only cleanup leaves unaffected AC untouched.
    let mut w = world();
    let target = wand(&mut w, 1, -1);
    w.set_uwep(Some(target));
    w.set_uquiver(Some(target));
    w.start_object_timer(
        ObjectTimerTarget::Active(target),
        ObjectTimerKind::RotCorpse,
        9,
    )
    .unwrap();
    w.arena.actors[w.player_id].ac = 999;
    let mut events = Vec::new();
    assert_eq!(
        w.finalize_wand_lifetime(Some(target), &mut events),
        Ok(Some(WholeDisposal::Unbilled { origin: target }))
    );
    assert_eq!(w.uwep(), None);
    assert_eq!(w.uquiver(), None);
    assert!(w.object_timers.entries().is_empty());
    assert_eq!(w.arena.actors[w.player_id].ac, 999);
}

#[test]
fn life_legitimate_nonwand_rejection() {
    // A real armor/dressing item is rejected unchanged: scope rejection, not
    // retirement semantics.
    let mut w = world();
    let armor = w
        .ruleset
        .create_item_record_by_id(
            I::GRAY_DRAGON_SCALE_MAIL,
            ItemLocation::CarriedBy(w.player_id),
            Buc::Uncursed,
        )
        .unwrap();
    let armor = w.arena.spawn_item(armor);
    let before = raw(&w);
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w
            .finalize_wand_lifetime(Some(armor), &mut events)),
        Err(BillError::UnsupportedBillingScope)
    );
    assert!(events.is_empty());
    assert_eq!(raw(&w), before);

    // A corpse is rejected unchanged.
    let mut w = world();
    let corpse = w
        .ruleset
        .create_item_record_by_id(
            I::CORPSE,
            ItemLocation::CarriedBy(w.player_id),
            Buc::Uncursed,
        )
        .unwrap();
    let corpse = w.arena.spawn_item(corpse);
    let before = raw(&w);
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w
            .finalize_wand_lifetime(Some(corpse), &mut events)),
        Err(BillError::UnsupportedBillingScope)
    );
    assert!(events.is_empty());
    assert_eq!(raw(&w), before);
}

fn cached_level_with(w: &mut SimulationWorld, id: ItemId) {
    let item = w.arena.items[id].clone();
    w.stored_levels.push((
        (BranchId::DungeonsOfDoom, 3),
        StoredLevel {
            level: w.level.clone(),
            monsters: vec![],
            items: vec![(id, item)],
            unpaid_items: vec![],
        },
    ));
}

// A cached timer whose stored object was later removed: cached ownership is
// ambiguous even though the active arena still carries the wand.
fn stale_cached_timer(w: &mut SimulationWorld, id: ItemId) {
    cached_level_with(w, id);
    w.start_object_timer(
        ObjectTimerTarget::Cached {
            branch: BranchId::DungeonsOfDoom,
            depth: 3,
            item: id,
        },
        ObjectTimerKind::RotCorpse,
        9,
    )
    .unwrap();
    w.stored_levels[0].1.items.retain(|(i, _)| *i != id);
}

#[test]
fn life_atomic_preflight() {
    // Matching cached object ownership fails before dust and cleanup.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    cached_level_with(&mut w, id);
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w.finalize_wand_lifetime(Some(id), &mut events)),
        Err(BillError::DuplicateLedger)
    );
    assert!(events.is_empty());

    // Cached unpaid ambiguity fails before dust and cleanup.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    w.stored_levels.push((
        (BranchId::DungeonsOfDoom, 3),
        StoredLevel {
            level: w.level.clone(),
            monsters: vec![],
            items: vec![],
            unpaid_items: vec![(id, 30)],
        },
    ));
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w.finalize_wand_lifetime(Some(id), &mut events)),
        Err(BillError::InvalidReceipt)
    );
    assert!(events.is_empty());

    // A matching cached timer fails before dust and cleanup.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    stale_cached_timer(&mut w, id);
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w.finalize_wand_lifetime(Some(id), &mut events)),
        Err(BillError::LifecycleReferencesPresent)
    );
    assert!(events.is_empty());

    // Duplicate ledger fails before dust and cleanup.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    w.unpaid_items.push((id, 30));
    w.unpaid_items.push((id, 30));
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w.finalize_wand_lifetime(Some(id), &mut events)),
        Err(BillError::DuplicateLedger)
    );
    assert!(events.is_empty());

    // Invalid terms fail before dust and cleanup.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    w.unpaid_items.push((id, 30));
    w.billing.live_terms.push((
        id,
        BillTerms {
            billed_quantity: Some(1),
            unit_price: Some(40),
            creditor: None,
            legacy_base_cost: 31,
        },
    ));
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w.finalize_wand_lifetime(Some(id), &mut events)),
        Err(BillError::InvalidReceipt)
    );
    assert!(events.is_empty());

    // Invalid definition fails before dust and cleanup.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    w.arena.items[id].definition = None;
    w.arena.items[id].name = "no such item".into();
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w.finalize_wand_lifetime(Some(id), &mut events)),
        Err(BillError::InvalidDefinition)
    );
    assert!(events.is_empty());

    // Zero quantity fails before dust and cleanup.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    w.arena.items[id].quantity = 0;
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w.finalize_wand_lifetime(Some(id), &mut events)),
        Err(BillError::ZeroQuantity)
    );
    assert!(events.is_empty());

    // A container fails before dust and cleanup.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    w.arena.items[id].is_container = true;
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w.finalize_wand_lifetime(Some(id), &mut events)),
        Err(BillError::UnsupportedBillingScope)
    );
    assert!(events.is_empty());

    // A non-carried object fails before dust and cleanup.
    let mut w = world();
    let id = wand(&mut w, 1, -1);
    w.arena.items[id].location = ItemLocation::Floor(Coord::new_unchecked(5, 5));
    let mut events = Vec::new();
    assert_eq!(
        atomic(&mut w, |w| w.finalize_wand_lifetime(Some(id), &mut events)),
        Err(BillError::NotCarried)
    );
    assert!(events.is_empty());
}

#[test]
fn life_public_disposal_reference_rejection() {
    // The existing public route still rejects matching references atomically;
    // private LIFE admission does not weaken it.
    for case in [
        "wield",
        "quiver",
        "armor",
        "dressing",
        "active_timer",
        "cached_timer",
    ] {
        let mut w = world();
        let id = wand(&mut w, 1, -1);
        match case {
            "wield" => w.set_uwep(Some(id)),
            "quiver" => w.set_uquiver(Some(id)),
            "armor" => w.setworn(Some(id), WornMask::W_ARM),
            "dressing" => {
                w.set_dressing(Some(Dressing {
                    item: id,
                    putting_on: true,
                    turns_left: 3,
                }));
            }
            "active_timer" => {
                w.start_object_timer(ObjectTimerTarget::Active(id), ObjectTimerKind::RotCorpse, 9)
                    .unwrap();
            }
            "cached_timer" => stale_cached_timer(&mut w, id),
            _ => unreachable!(),
        }
        assert_eq!(
            atomic(&mut w, |w| w.dispose_whole_carried_item(id)),
            Err(BillError::LifecycleReferencesPresent),
            "case {case}"
        );
    }
}
