//! Exclusive borrowed compatibility publication, with all refusals before edits.
//! This adapter borrows participating fields; it never retains a World.
use crate::{
    billing::{
        bill_ledger, validate_bill_object, BillError, BillTerms, BillingState, WholeDisposal,
    },
    item_lifetime::{
        clear_equipment, clear_reference, prepare_disposal, LifetimePort, PreparedWholeDisposal,
    },
    ObjectTimerQueue, ObjectTimerTarget,
};
use nethacked_arena::{ActorId, ItemId, ItemRecord, ItemStorage};
use nethacked_data::ruleset::Ruleset;

/// Stored-level item/unpaid slice pairs.
pub(crate) type CachedBilling<'a> = (&'a [(ItemId, ItemRecord)], &'a [(ItemId, u32)]);
struct BorrowedLifetime<'a> {
    player: ActorId,
    ruleset: &'a Ruleset,
    items: &'a mut ItemStorage,
    equipment: &'a mut super::equipment::EquipmentState,
    wielded: &'a mut Option<ItemId>,
    quivered: &'a mut Option<ItemId>,
    timers: &'a mut ObjectTimerQueue,
    billing: &'a mut BillingState,
    unpaid: &'a mut Vec<(ItemId, u32)>,
    cached: Vec<CachedBilling<'a>>,
}
impl LifetimePort for BorrowedLifetime<'_> {
    type Target = ItemId;
    type Error = BillError;
    fn object(&mut self, target: ItemId) -> Result<Option<ItemRecord>, BillError> {
        Ok(self.items.get(target).cloned())
    }
    fn origin(&self, target: ItemId) -> ItemId {
        target
    }
    fn accounting(
        &mut self,
        target: ItemId,
        object: &ItemRecord,
    ) -> Result<(Option<u32>, Option<BillTerms>), BillError> {
        let current =
            validate_bill_object(target, self.items, self.player, self.billing, self.ruleset)?;
        if current != object {
            return Err(BillError::StaleItem);
        }
        let (base, receipt) = bill_ledger(
            target,
            self.unpaid,
            self.billing,
            self.cached.iter().flat_map(|(_, unpaid)| unpaid.iter()),
            self.cached
                .iter()
                .any(|(items, _)| items.iter().any(|(id, _)| *id == target)),
        )?;
        Ok((base, receipt.cloned()))
    }
    fn publish(
        &mut self,
        target: ItemId,
        prepared: PreparedWholeDisposal,
    ) -> Result<WholeDisposal, BillError> {
        // Preparation completed before any field changes; the borrow is exclusive.
        clear_equipment(self.equipment, self.wielded, target);
        clear_reference(self.quivered, target);
        self.timers.cancel(ObjectTimerTarget::Active(target));
        let result = if let Some(record) = prepared.into_consumed() {
            self.billing.consumed.push(record);
            WholeDisposal::RetainedBilled { origin: target }
        } else {
            WholeDisposal::Unbilled { origin: target }
        };
        self.items.remove(target);
        self.unpaid.retain(|(id, _)| *id != target);
        self.billing.live_terms.retain(|(id, _)| *id != target);
        Ok(result)
    }
}

/// Partitioned twin of [`crate::SimulationWorld::finalize_wand_lifetime`] (world.rs:987-1063)
/// for owner execution, which never reconstructs a World: C zap.c:2677-2679 for an explicitly
/// surviving negative-charge wand. Same decision order: absent identity no-op, object validation,
/// the nonnegative no-op, the definition name, the ledger, the cached-timer refusal, the disposal
/// ticket, then the dust line before publication. Every refusal precedes any event or mutation;
/// no RNG or time. The caller owns the AC recomputation (the World recomputes it when equipment
/// changed).
#[cfg(any(test, feature = "owner-runtime"))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn finalize_working<'a>(
    player: ActorId,
    ruleset: &Ruleset,
    items: &mut ItemStorage,
    equipment: &mut super::equipment::EquipmentState,
    wielded: &mut Option<ItemId>,
    quivered: &mut Option<ItemId>,
    timers: &mut ObjectTimerQueue,
    billing: &mut BillingState,
    unpaid: &mut Vec<(ItemId, u32)>,
    cached: Vec<CachedBilling<'a>>,
    survivor: Option<ItemId>,
    events: &mut Vec<crate::GameEvent>,
) -> Result<Option<WholeDisposal>, BillError> {
    let Some(target) = survivor else {
        return Ok(None);
    };
    // Absent, reused-generation and already-retired identities are no-ops.
    if !items.contains_key(target) {
        return Ok(None);
    }
    let object = validate_bill_object(target, items, player, billing, ruleset)?;
    // A surviving nonnegative-charge wand is unchanged.
    if object.enchantment >= 0 {
        return Ok(None);
    }
    let quantity = object.quantity;
    let name = match &object.definition {
        Some(identity) => ruleset.item_for_definition(identity),
        None => ruleset.item(&object.name),
    }
    .ok_or(BillError::InvalidDefinition)?
    .name
    .clone();
    let (base, receipt) = bill_ledger(
        target,
        unpaid,
        billing,
        cached.iter().flat_map(|(_, unpaid)| unpaid.iter()),
        cached
            .iter()
            .any(|(items, _)| items.iter().any(|(id, _)| *id == target)),
    )?;
    if timers.entries().iter().any(
        |timer| matches!(timer.target, ObjectTimerTarget::Cached { item, .. } if item == target),
    ) {
        return Err(BillError::LifecycleReferencesPresent);
    }
    let prepared = prepare_disposal(target, object, base, receipt)?;
    // zap.c:2678 `Tobjnam(obj, "turn")`: canonical definition name, C
    // makeplural on the leading noun of an " of " compound. English only.
    let text = if quantity == 1 {
        format!("The {name} turns to dust.")
    } else {
        let plural = match name.split_once(" of ") {
            Some((head, tail)) => format!("{head}s of {tail}"),
            None => format!("{name}s"),
        };
        format!("The {plural} turn to dust.")
    };
    events.push(crate::GameEvent::LogMessage { text });
    BorrowedLifetime {
        player,
        ruleset,
        items,
        equipment,
        wielded,
        quivered,
        timers,
        billing,
        unpaid,
        cached,
    }
    .publish(target, prepared)
    .map(Some)
}

/// Read-only whole-retirement preflight for [`retire_working`]: the same
/// object validation, ledger and receipt checks, with no publication.
pub(crate) fn retire_preflight(
    player: ActorId,
    ruleset: &Ruleset,
    items: &ItemStorage,
    billing: &BillingState,
    unpaid: &[(ItemId, u32)],
    cached: &[CachedBilling<'_>],
    target: ItemId,
) -> Result<(), BillError> {
    let object = validate_bill_object(target, items, player, billing, ruleset)?;
    let (base, receipt) = bill_ledger(
        target,
        unpaid,
        billing,
        cached.iter().flat_map(|(_, unpaid)| unpaid.iter()),
        cached
            .iter()
            .any(|(items, _)| items.iter().any(|(id, _)| *id == target)),
    )?;
    prepare_disposal(target, object, base, receipt).map(drop)
}

/// C `useupall` (invent.c:1310-1317) for a backfired wand: the gate-free
/// whole retirement over the reused [`BorrowedLifetime`] port, with any
/// charge sign. Emits no event (no dust); any accounting failure refuses
/// before publication.
#[allow(clippy::too_many_arguments)]
pub(crate) fn retire_working<'a>(
    player: ActorId,
    ruleset: &Ruleset,
    items: &mut ItemStorage,
    equipment: &mut super::equipment::EquipmentState,
    wielded: &mut Option<ItemId>,
    quivered: &mut Option<ItemId>,
    timers: &mut ObjectTimerQueue,
    billing: &mut BillingState,
    unpaid: &mut Vec<(ItemId, u32)>,
    cached: Vec<CachedBilling<'a>>,
    target: ItemId,
) -> Result<WholeDisposal, BillError> {
    let mut port = BorrowedLifetime {
        player,
        ruleset,
        items,
        equipment,
        wielded,
        quivered,
        timers,
        billing,
        unpaid,
        cached,
    };
    let object = port.object(target)?.ok_or(BillError::StaleItem)?;
    let (base, terms) = port.accounting(target, &object)?;
    let prepared = prepare_disposal(port.origin(target), &object, base, terms.as_ref())?;
    port.publish(target, prepared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{actions::equipment::Dressing, GameEvent, ObjectTimerKind, SimulationWorld};
    use nethacked_arena::ItemLocation;
    use nethacked_core::ac::ArmorSlot;
    use nethacked_data::{CharacterConfig, ItemKindId};
    use nethacked_types::{BranchId, Buc, Coord, Direction};

    /// [`finalize_working`] over the World's disjoint fields.
    fn finalize(
        world: &mut SimulationWorld,
        survivor: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> Result<Option<WholeDisposal>, BillError> {
        finalize_working(
            world.player_id,
            &world.ruleset,
            &mut world.arena.items,
            &mut world.equipment,
            &mut world.wielded_item,
            &mut world.hero.quivered_item,
            &mut world.object_timers,
            &mut world.billing,
            &mut world.unpaid_items,
            world
                .stored_levels
                .iter()
                .map(|(_, l)| (l.items.as_slice(), l.unpaid_items.as_slice()))
                .collect(),
            survivor,
            events,
        )
    }
    fn log(text: &str) -> GameEvent {
        GameEvent::LogMessage { text: text.into() }
    }
    fn dust(quantity: u32) -> GameEvent {
        log(if quantity == 1 {
            "The wand of fire turns to dust."
        } else {
            "The wands of fire turn to dust."
        })
    }

    fn fixture() -> SimulationWorld {
        let mut world = SimulationWorld::new_with_character(33, CharacterConfig::default());
        world.arena.items.clear();
        world.unpaid_items.clear();
        world.billing = Default::default();
        world.equipment = Default::default();
        world.object_timers = Default::default();
        world.wielded_item = None;
        world.hero.quivered_item = None;
        world
    }
    fn wand(world: &mut SimulationWorld, quantity: u32, charges: i8) -> ItemId {
        let mut object = world
            .ruleset
            .create_item_record_by_id(
                ItemKindId::WAN_FIRE,
                ItemLocation::CarriedBy(world.player_id),
                Buc::Uncursed,
            )
            .unwrap();
        object.quantity = quantity;
        object.enchantment = charges;
        world.arena.items.insert(object)
    }
    fn attach(world: &mut SimulationWorld, target: ItemId, other: ItemId) {
        world.wielded_item = Some(target);
        world.hero.quivered_item = Some(target);
        world.equipment.armor = vec![(ArmorSlot::Suit, target), (ArmorSlot::Helmet, other)];
        world.equipment.dressing = Some(Dressing {
            item: target,
            putting_on: true,
            turns_left: 3,
        });
        for (target, kind) in [
            (
                ObjectTimerTarget::Active(target),
                ObjectTimerKind::RotCorpse,
            ),
            (
                ObjectTimerTarget::Active(target),
                ObjectTimerKind::ReviveMonster,
            ),
            (ObjectTimerTarget::Active(other), ObjectTimerKind::RotCorpse),
            // A cached timer naming the target is refused by the finalizer
            // (world.rs:1018-1023); the unrelated one survives.
            (cached(other), ObjectTimerKind::RotCorpse),
        ] {
            world
                .object_timers
                .start_at_preserving(target, kind, Some(9), true)
                .unwrap();
        }
    }
    fn cached(item: ItemId) -> ObjectTimerTarget {
        ObjectTimerTarget::Cached {
            branch: BranchId::DungeonsOfDoom,
            depth: 3,
            item,
        }
    }
    fn bytes(world: &SimulationWorld) -> Vec<u8> {
        serde_json::to_vec(world).unwrap()
    }

    #[test]
    fn complete_cleanup_retains_known_unknown_whole_quantity_and_unrelated_state() {
        for quantity in [1, 3] {
            for liability in 0..3 {
                let mut world = fixture();
                let target = wand(&mut world, quantity, -1);
                let other = wand(&mut world, 1, 7);
                if liability != 0 {
                    world.unpaid_items.push((target, 30));
                }
                let terms = crate::billing::BillTerms {
                    billed_quantity: Some(quantity),
                    unit_price: Some(40),
                    creditor: None,
                    legacy_base_cost: 30,
                };
                if liability == 2 {
                    world.record_bill_terms(target, terms.clone()).unwrap();
                }
                attach(&mut world, target, other);
                let unrelated_timers: Vec<_> = world
                    .object_timers
                    .entries()
                    .iter()
                    .copied()
                    .filter(|timer| timer.target != ObjectTimerTarget::Active(target))
                    .collect();
                let scheduler = serde_json::to_vec(&world.scheduler).unwrap();
                let rng = world.rng.get_word_pos();
                let other_object = world.arena.items[other].clone();
                let mut events = Vec::new();
                assert_eq!(
                    finalize(&mut world, Some(target), &mut events).unwrap(),
                    Some(if liability == 0 {
                        WholeDisposal::Unbilled { origin: target }
                    } else {
                        WholeDisposal::RetainedBilled { origin: target }
                    })
                );
                assert_eq!(events, vec![dust(quantity)]);
                assert!(world.arena.items.get(target).is_none());
                assert_eq!(world.arena.items[other], other_object);
                assert_eq!(world.wielded_item, None);
                assert_eq!(world.hero.quivered_item, None);
                assert_eq!(world.equipment.armor, vec![(ArmorSlot::Helmet, other)]);
                assert_eq!(world.equipment.dressing, None);
                assert_eq!(world.object_timers.entries(), unrelated_timers);
                assert_eq!(serde_json::to_vec(&world.scheduler).unwrap(), scheduler);
                assert_eq!(world.rng.get_word_pos(), rng);
                assert!(world.unpaid_items.is_empty());
                assert!(world.billing.live_terms.is_empty());
                assert_eq!(world.billing.consumed.len(), usize::from(liability != 0));
                if liability != 0 {
                    let record = &world.billing.consumed[0];
                    assert_eq!(record.origin, target);
                    assert_eq!(record.object.quantity, quantity);
                    assert_eq!(record.object.location, ItemLocation::Limbo);
                    assert_eq!(
                        record.terms,
                        if liability == 2 {
                            terms
                        } else {
                            crate::billing::unknown_bill_terms(30)
                        }
                    );
                }
                let after = bytes(&world);
                let mut again = Vec::new();
                assert_eq!(
                    finalize(&mut world, Some(target), &mut again).unwrap(),
                    None
                );
                assert!(again.is_empty());
                assert_eq!(bytes(&world), after);
            }
        }
    }

    #[test]
    fn inconsistent_receipt_refuses_before_any_reference_or_timer_cleanup() {
        let mut world = fixture();
        let target = wand(&mut world, 1, -1);
        let other = wand(&mut world, 1, 3);
        world.unpaid_items.push((target, 30));
        world.billing.live_terms.push((
            target,
            crate::billing::BillTerms {
                billed_quantity: Some(3),
                unit_price: Some(40),
                creditor: None,
                legacy_base_cost: 30,
            },
        ));
        attach(&mut world, target, other);
        let before = bytes(&world);
        let mut events = Vec::new();
        assert_eq!(
            finalize(&mut world, Some(target), &mut events),
            Err(BillError::UnsupportedBillingScope)
        );
        assert!(events.is_empty());
        assert_eq!(bytes(&world), before);
    }

    #[test]
    fn cached_timer_reference_refuses_before_any_event_or_cleanup() {
        let mut world = fixture();
        let target = wand(&mut world, 1, -1);
        let other = wand(&mut world, 1, 3);
        attach(&mut world, target, other);
        world
            .object_timers
            .start_at_preserving(cached(target), ObjectTimerKind::RotCorpse, Some(9), true)
            .unwrap();
        let before = bytes(&world);
        let mut events = Vec::new();
        assert_eq!(
            finalize(&mut world, Some(target), &mut events),
            Err(BillError::LifecycleReferencesPresent)
        );
        assert!(events.is_empty());
        assert_eq!(bytes(&world), before);
    }

    #[test]
    fn absent_stale_and_nonnegative_survivors_are_complete_noops() {
        let mut world = fixture();
        let stale = wand(&mut world, 1, -1);
        world.arena.items.remove(stale);
        let current = wand(&mut world, 1, 0);
        assert_ne!(current, stale);
        world.wielded_item = Some(current);
        let before = bytes(&world);
        for survivor in [None, Some(stale), Some(current)] {
            let mut events = Vec::new();
            assert_eq!(finalize(&mut world, survivor, &mut events).unwrap(), None);
            assert!(events.is_empty());
            assert_eq!(bytes(&world), before);
        }
    }

    /// E-TWIN: the borrowed twin (plus the caller-owned AC recomputation)
    /// equals the accepted World finalizer on clones: result, events and
    /// whole-world bytes, across quantity, liability, references, refusals
    /// and no-ops.
    #[test]
    fn e_twin_borrowed_finalizer_matches_the_world_finalizer() {
        let mut cases = 0;
        for quantity in [1, 3] {
            for liability in 0..3 {
                for referenced in [false, true] {
                    for variant in [
                        "eligible",
                        "zero",
                        "positive",
                        "absent",
                        "cached timer",
                        "receipt quantity",
                        "duplicate ledger",
                        "not carried",
                        "unknown definition",
                    ] {
                        let mut world = fixture();
                        let charges = match variant {
                            "zero" => 0,
                            "positive" => 4,
                            _ => -1,
                        };
                        let target = wand(&mut world, quantity, charges);
                        let other = wand(&mut world, 1, 7);
                        if liability != 0 {
                            world.unpaid_items.push((target, 30));
                        }
                        if liability == 2 {
                            world
                                .record_bill_terms(
                                    target,
                                    crate::billing::BillTerms {
                                        billed_quantity: Some(quantity),
                                        unit_price: Some(40),
                                        creditor: None,
                                        legacy_base_cost: 30,
                                    },
                                )
                                .unwrap();
                        }
                        if referenced {
                            attach(&mut world, target, other);
                        }
                        match variant {
                            "absent" => {
                                world.arena.items.remove(target);
                            }
                            "cached timer" => {
                                world
                                    .object_timers
                                    .start_at_preserving(
                                        cached(target),
                                        ObjectTimerKind::ReviveMonster,
                                        Some(9),
                                        true,
                                    )
                                    .unwrap();
                            }
                            "receipt quantity" => {
                                world.unpaid_items.retain(|(id, _)| *id != target);
                                world.billing.live_terms.clear();
                                world.unpaid_items.push((target, 30));
                                world.billing.live_terms.push((
                                    target,
                                    crate::billing::BillTerms {
                                        billed_quantity: Some(quantity + 1),
                                        unit_price: Some(40),
                                        creditor: None,
                                        legacy_base_cost: 30,
                                    },
                                ));
                            }
                            "duplicate ledger" => {
                                world.unpaid_items.push((target, 30));
                                world.unpaid_items.push((target, 30));
                            }
                            "not carried" => {
                                world.arena.items[target].location =
                                    ItemLocation::Floor(Coord::new_unchecked(3, 3));
                            }
                            "unknown definition" => {
                                world.arena.items[target].definition = None;
                                world.arena.items[target].name =
                                    "wand of unknown provenance".into();
                            }
                            _ => {}
                        }
                        world.recompute_hero_ac();
                        let mut twin = world.clone();
                        let (mut events, mut twin_events) = (Vec::new(), Vec::new());
                        let result = world.finalize_wand_lifetime(Some(target), &mut events);
                        let twin_result = finalize(&mut twin, Some(target), &mut twin_events);
                        twin.recompute_hero_ac();
                        let case = format!("q{quantity} l{liability} r{referenced} {variant}");
                        assert_eq!(twin_result, result, "{case}");
                        assert_eq!(twin_events, events, "{case}");
                        assert!(bytes(&twin) == bytes(&world), "{case}");
                        match variant {
                            "eligible" => {
                                assert!(result.unwrap().is_some(), "{case}");
                                assert_eq!(events, vec![dust(quantity)], "{case}");
                            }
                            "zero" | "positive" | "absent" => {
                                assert_eq!(result, Ok(None), "{case}");
                            }
                            _ => assert!(result.is_err(), "{case}"),
                        }
                        cases += 1;
                    }
                }
            }
        }
        assert_eq!(cases, 2 * 3 * 2 * 9);
    }

    #[test]
    fn existing_empty_negative_zap_admits_whole_retirement() {
        let mut world = fixture();
        let target = wand(&mut world, 3, -1);
        world.wielded_item = Some(target);
        let rng = world.rng.get_word_pos();
        let events = super::super::wand_legacy::zap(
            &mut world,
            super::super::wand::Selection::Selected {
                index: 0,
                expected: Some(target),
            },
            Direction::East,
            3,
        );
        // zap.c:2646 then 2677-2679 through the accepted World finalizer.
        assert_eq!(events, vec![log("Nothing happens."), dust(3)]);
        assert!(world.arena.items.get(target).is_none());
        assert_eq!(world.wielded_item, None);
        assert_eq!(world.rng.get_word_pos(), rng);
        assert!(world.billing.consumed.is_empty());
    }
}
