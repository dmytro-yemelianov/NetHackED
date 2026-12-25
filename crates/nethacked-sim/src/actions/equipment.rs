//! The armor being put on or taken off ([`Dressing`], C's `afternmv`),
//! the item identity the wear code reads, and the worn-item guards; the
//! parked owner runtime's older equipment state. The wearing itself is
//! `crate::wear`.
use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::{ItemDef, Ruleset};
use serde::{Deserialize, Serialize};

use crate::SimulationWorld;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dressing {
    pub item: ItemId,
    pub putting_on: bool,
    pub turns_left: u32,
}

/// Shared item identity: the persisted definition when present, else the name
/// (the `world.rs` billing-validation pattern). A custom definition resolves
/// only to a pack-added kind, never to a vanilla canonical id.
pub(crate) fn resolve_item_def<'a>(item: &ItemRecord, rules: &'a Ruleset) -> Option<&'a ItemDef> {
    match &item.definition {
        Some(definition) => rules.item_for_definition(definition),
        None => rules.item(&item.name),
    }
}

impl SimulationWorld {
    /// C dig.c:2164–2167 removes worn references before corpse disposal
    /// (C `setnotworn`). A vanished item must not remain a dressing target.
    /// C's `obfree` and `setnotworn` leave the AC as it was: `find_ac` runs
    /// once a hero turn (allmain.c:453, `end_hero_action`).
    pub(crate) fn remove_destroyed_item_equipment(&mut self, id: ItemId) {
        self.setnotworn(id);
        self.reconcile_worn();
    }
}
