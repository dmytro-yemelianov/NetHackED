//! The bill's accessors of the world (C `shk.c`'s `ESHK(shkp)->bill`, the object's `unpaid`):
//! moved out of `world.rs` by X1 so that lane `bill` edits this file.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::ruleset::Ruleset;
use nethacked_data::WornMask;
use nethacked_types::ItemClass;

use super::{
    bill_ledger, validate_bill_object, validate_bill_terms, BillError, BillTerms, BillingState,
    SimulationWorld, WholeDisposal,
};
use crate::item_lifetime::{prepare_disposal, PreparedWholeDisposal};

/// Borrowed level membership shared by native loading and owner admission.
pub(super) struct BillingLevel<'a> {
    pub items: &'a [(ItemId, nethacked_arena::ItemRecord)],
    pub unpaid_items: &'a [(ItemId, u32)],
}

pub(super) fn validate_billing_parts(
    ruleset: &Ruleset,
    items: &nethacked_arena::ItemStorage,
    unpaid_items: &[(ItemId, u32)],
    billing: &BillingState,
    stored_levels: &[BillingLevel<'_>],
) -> Result<(), BillError> {
    let rs = ruleset;
    let validate_object = |object: &nethacked_arena::ItemRecord| {
        let def = match &object.definition {
            Some(identity) => rs.item_for_definition(identity),
            None => rs.item(&object.name),
        }
        .ok_or(BillError::InvalidDefinition)?;
        if def.class != object.class {
            return Err(BillError::InvalidDefinition);
        }
        if object.class != ItemClass::Wand || object.is_container {
            return Err(BillError::UnsupportedBillingScope);
        }
        if object.quantity == 0 {
            return Err(BillError::ZeroQuantity);
        }
        Ok(())
    };
    let mut seen = std::collections::BTreeSet::new();
    for (id, terms) in &billing.live_terms {
        if !seen.insert(*id) {
            return Err(BillError::DuplicateLedger);
        }
        let mut owners = items.get(*id).into_iter().chain(
            stored_levels
                .iter()
                .flat_map(|level| level.items)
                .filter(|(i, _)| i == id)
                .map(|(_, object)| object),
        );
        let object = owners.next().ok_or(BillError::StaleItem)?;
        if owners.next().is_some() {
            return Err(BillError::DuplicateLedger);
        }
        let mut tuples = unpaid_items
            .iter()
            .chain(stored_levels.iter().flat_map(|level| level.unpaid_items))
            .filter(|(i, _)| i == id);
        let (_, base) = tuples.next().ok_or(BillError::InvalidReceipt)?;
        if tuples.next().is_some() {
            return Err(BillError::DuplicateLedger);
        }
        // The tuple and its object must belong to the same level owner.
        if items.contains_key(*id) {
            if !unpaid_items.iter().any(|(i, _)| i == id) {
                return Err(BillError::InvalidReceipt);
            }
        } else if !stored_levels.iter().any(|level| {
            level.items.iter().any(|(i, _)| i == id)
                && level.unpaid_items.iter().any(|(i, _)| i == id)
        }) {
            return Err(BillError::InvalidReceipt);
        }
        validate_object(object)?;
        if items
            .iter()
            .map(|(_, object)| object)
            .chain(
                stored_levels
                    .iter()
                    .flat_map(|level| level.items.iter().map(|(_, object)| object)),
            )
            .any(|object| object.location == ItemLocation::InContainer(*id))
        {
            return Err(BillError::UnsupportedBillingScope);
        }
        validate_bill_terms(terms, object.quantity, *base)?;
    }
    for bill in &billing.consumed {
        if !seen.insert(bill.origin)
            || items.contains_key(bill.origin)
            || stored_levels.iter().any(|level| {
                level.items.iter().any(|(id, _)| *id == bill.origin)
                    || level.unpaid_items.iter().any(|(id, _)| *id == bill.origin)
            })
            || unpaid_items.iter().any(|(id, _)| *id == bill.origin)
        {
            return Err(BillError::DuplicateLedger);
        }
        validate_object(&bill.object)?;
        if bill.object.location != ItemLocation::Limbo {
            return Err(BillError::InvalidReceipt);
        }
        if bill.terms.billed_quantity.is_none() && bill.terms.unit_price.is_none() {
            if bill.terms.creditor.is_some() {
                return Err(BillError::InvalidReceipt);
            }
        } else {
            validate_bill_terms(
                &bill.terms,
                bill.object.quantity,
                bill.terms.legacy_base_cost,
            )?;
        }
    }
    Ok(())
}

impl SimulationWorld {
    /// A piece of stock on a shop floor with its price (the engine's bill of goods until
    /// `mkshobj_at` and `stock_room` port it, L2 and L3: they delete this and `stock_shop`).
    pub(crate) fn shop_goods(&mut self, id: ItemId, cost: u32) {
        self.unpaid_items.push((id, cost));
    }

    /// cost (`oc_cost`), priced through C `get_cost` (`shk.c:2877`) for the current hero.
    pub fn get_unpaid_cost(&self, id: ItemId) -> Option<u32> {
        self.unpaid_items
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, base)| self.shop_buy_price(id, *base))
    }

    /// Check if an item is unpaid store merchandise.
    pub fn is_unpaid(&self, id: ItemId) -> bool {
        self.unpaid_items.iter().any(|(i, _)| *i == id)
    }

    /// Clear unpaid status after purchase.
    pub fn remove_unpaid(&mut self, id: ItemId) {
        let _ = self.try_remove_unpaid(id);
    }

    /// Clearing a frozen or consumed obligation requires the future settlement route.
    pub fn try_remove_unpaid(&mut self, id: ItemId) -> Result<(), BillError> {
        if self.billing.live_terms.iter().any(|(i, _)| *i == id)
            || self.billing.consumed.iter().any(|bill| bill.origin == id)
        {
            return Err(BillError::SettlementDeferred);
        }
        self.unpaid_items.retain(|(i, _)| *i != id);
        Ok(())
    }

    pub(crate) fn billing_settlement_deferred(&self) -> bool {
        !self.billing.live_terms.is_empty() || !self.billing.consumed.is_empty()
    }

    pub(super) fn unknown_bill_terms(base: u32) -> BillTerms {
        crate::billing::unknown_bill_terms(base)
    }

    /// Read-only save preflight. Historical origins/creditors are not live lookups.
    pub(crate) fn validate_billing_snapshot(&self) -> Result<(), BillError> {
        let levels: Vec<_> = self
            .stored_levels
            .iter()
            .map(|(_, level)| BillingLevel {
                items: &level.items,
                unpaid_items: &level.unpaid_items,
            })
            .collect();
        validate_billing_parts(
            &self.ruleset,
            &self.arena.items,
            &self.unpaid_items,
            &self.billing,
            &levels,
        )
    }

    pub(super) fn validate_bill_object(
        &self,
        id: ItemId,
    ) -> Result<&nethacked_arena::ItemRecord, BillError> {
        validate_bill_object(
            id,
            &self.arena.items,
            self.player_id,
            &self.billing,
            &self.ruleset,
        )
    }

    pub(super) fn bill_ledger(
        &self,
        id: ItemId,
    ) -> Result<(Option<u32>, Option<&BillTerms>), BillError> {
        bill_ledger(
            id,
            &self.unpaid_items,
            &self.billing,
            self.stored_levels
                .iter()
                .flat_map(|(_, level)| level.unpaid_items.iter()),
            self.stored_levels
                .iter()
                .any(|(_, level)| level.items.iter().any(|(i, _)| *i == id)),
        )
    }

    pub(super) fn validate_bill_terms(
        terms: &BillTerms,
        quantity: u32,
        base: u32,
    ) -> Result<(), BillError> {
        validate_bill_terms(terms, quantity, base)
    }

    /// Admit prescribed source terms once. This does not calculate historical prices.
    pub fn record_bill_terms(&mut self, id: ItemId, terms: BillTerms) -> Result<(), BillError> {
        let object = self.validate_bill_object(id)?;
        let (base, existing) = self.bill_ledger(id)?;
        let base = base.ok_or(BillError::InvalidReceipt)?;
        if existing.is_some() {
            return Err(BillError::ReceiptAlreadyRecorded);
        }
        Self::validate_bill_terms(&terms, object.quantity, base)?;
        self.billing.live_terms.push((id, terms));
        Ok(())
    }

    pub(super) fn prepare_whole_disposal(
        &self,
        id: ItemId,
    ) -> Result<PreparedWholeDisposal, BillError> {
        let object = self.validate_bill_object(id)?;
        let (base, receipt) = self.bill_ledger(id)?;
        let prepared = prepare_disposal(id, object, base, receipt)?;
        if self.owornmask(id) != WornMask::default()
            || self.dressing().is_some_and(|d| d.item == id)
            || self
                .object_timers
                .entries()
                .iter()
                .any(|timer| match timer.target {
                    crate::object_timers::ObjectTimerTarget::Active(i) => i == id,
                    crate::object_timers::ObjectTimerTarget::Cached { item, .. } => item == id,
                })
        {
            return Err(BillError::LifecycleReferencesPresent);
        }
        Ok(prepared)
    }

    pub(super) fn commit_whole_disposal(
        &mut self,
        prepared: PreparedWholeDisposal,
    ) -> WholeDisposal {
        let origin = prepared.origin;
        let result = if let Some(record) = prepared.into_consumed() {
            self.billing.consumed.push(record);
            WholeDisposal::RetainedBilled { origin }
        } else {
            WholeDisposal::Unbilled { origin }
        };
        self.arena.items.remove(origin);
        self.unpaid_items.retain(|(i, _)| *i != origin);
        self.billing.live_terms.retain(|(i, _)| *i != origin);
        result
    }

    /// Native whole-carried wand fixture route; no lifecycle cleanup or activation.
    pub fn dispose_whole_carried_item(&mut self, id: ItemId) -> Result<WholeDisposal, BillError> {
        let prepared = self.prepare_whole_disposal(id)?;
        Ok(self.commit_whole_disposal(prepared))
    }
}
