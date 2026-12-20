//! Bounded immutable disposal preparation shared by lifetime owners and adapters.
//! This module accepts one observed object and its selected accounting facts;
//! the caller retains responsibility for authority, references and publication.
use crate::billing::{
    unknown_bill_terms, validate_bill_terms, BillError, BillTerms, ConsumedBillRecord,
};
use nethacked_arena::{ItemId, ItemLocation, ItemRecord, ItemStorage};
use nethacked_data::ruleset::Ruleset;

pub(crate) struct PreparedWholeDisposal {
    pub(crate) origin: ItemId,
    object: ItemRecord,
    terms: Option<BillTerms>,
}

pub(crate) fn prepare_disposal(
    origin: ItemId,
    object: &ItemRecord,
    base: Option<u32>,
    receipt: Option<&BillTerms>,
) -> Result<PreparedWholeDisposal, BillError> {
    if let Some(terms) = receipt {
        validate_bill_terms(
            terms,
            object.quantity,
            base.ok_or(BillError::InvalidReceipt)?,
        )?;
    }
    Ok(PreparedWholeDisposal {
        origin,
        object: object.clone(),
        terms: receipt.cloned().or_else(|| base.map(unknown_bill_terms)),
    })
}

impl PreparedWholeDisposal {
    pub(crate) fn into_consumed(mut self) -> Option<ConsumedBillRecord> {
        let terms = self.terms?;
        self.object.location = ItemLocation::Limbo;
        Some(ConsumedBillRecord {
            origin: self.origin,
            object: self.object,
            terms,
        })
    }
}

/// C `setnotworn` over whichever worn state a disposal's caller holds.
pub(crate) trait Unwear {
    fn setnotworn(&mut self, items: &ItemStorage, rules: &Ruleset, target: ItemId);
}

/// The world's worn slots and the hero's properties, borrowed apart.
pub(crate) struct WornRefs<'a> {
    pub(crate) worn: &'a mut crate::worn::Worn,
    pub(crate) props: &'a mut crate::props::HeroProps,
    /// C `Role_if(PM_WIZARD)`.
    pub(crate) wizard: bool,
    /// The properties the unworn items gave, for the caller's
    /// `monstunseesu_prop` once the world is whole again (F149).
    pub(crate) lost: Vec<nethacked_data::Prop>,
}

impl<'a> WornRefs<'a> {
    /// The worn slots and properties, with nothing lost yet.
    pub(crate) fn new(
        worn: &'a mut crate::worn::Worn,
        props: &'a mut crate::props::HeroProps,
        wizard: bool,
    ) -> Self {
        let lost = Vec::new();
        Self {
            worn,
            props,
            wizard,
            lost,
        }
    }
}

impl Unwear for WornRefs<'_> {
    // C: worn.c setnotworn
    fn setnotworn(&mut self, items: &ItemStorage, rules: &Ruleset, target: ItemId) {
        let lost = crate::worn::WornParts {
            worn: &mut *self.worn,
            props: &mut *self.props,
            items,
            rules,
            wizard: self.wizard,
        }
        .setnotworn(target);
        self.lost.extend(lost);
    }
}

/// Finite lifetime capability: one object, its accounting, one publication.
/// Native publication uses a sealed owner batch; compatibility publication uses
/// an exclusive borrow. Neither backend changes the shared decision ordering.
pub(crate) trait LifetimePort {
    type Target: Copy + Eq;
    type Error: From<BillError>;
    fn object(&mut self, target: Self::Target) -> Result<Option<ItemRecord>, Self::Error>;
    fn origin(&self, target: Self::Target) -> ItemId;
    fn accounting(
        &mut self,
        target: Self::Target,
        object: &ItemRecord,
    ) -> Result<(Option<u32>, Option<BillTerms>), Self::Error>;
    fn publish(
        &mut self,
        target: Self::Target,
        prepared: PreparedWholeDisposal,
    ) -> Result<crate::billing::WholeDisposal, Self::Error>;
}
