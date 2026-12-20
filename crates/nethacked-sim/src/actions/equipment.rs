//! The armor being put on or taken off ([`Dressing`], C's `afternmv`),
//! the item identity the wear code reads, and the worn-item guards; the
//! parked owner runtime's older equipment state. The wearing itself is
//! `crate::wear`.
use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::{ItemDef, Ruleset, WornMask};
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

/// Canonical artifact IDs whose `cspfx` carries `SPFX_HPHDAM` (`artilist.h:281`,
/// `:299`): the only C sources of the `W_ART` half-physical extrinsic.
pub const HALF_PHYSICAL_ARTIFACT_IDS: [&str; 2] = ["ART_MASTER_KEY_OF_THIEVERY", "ART_ORB_OF_FATE"];

/// C `Half_physical_damage` (`youprop.h:339-341`) over the hero's top-level
/// inventory (C `gi.invent`, container contents excluded): `EHalf` holds when
/// some item's canonical [`ItemRecord::artifact_id`] is a carried-`cspfx`
/// `SPFX_HPHDAM` artifact (`addinv_core1`/`freeinv_core`, `invent.c:991/1383`).
/// BUC- and form-independent; display names are never matched. `HHalf` has no
/// sim writer (wizard-mode `#wizintrinsic` only), so it is bounded false.
/// Derived on read, so removing one of two carried sources keeps the other.
pub fn invent_confers_half_physical_damage<'a>(
    invent: impl IntoIterator<Item = &'a ItemRecord>,
) -> bool {
    invent.into_iter().any(|item| {
        item.artifact_id
            .as_deref()
            .is_some_and(|id| HALF_PHYSICAL_ARTIFACT_IDS.contains(&id))
    })
}

impl SimulationWorld {
    /// Worn armor or accessories: the items the drop, stash, quiver and fire
    /// guards refuse (C `canletgo`, `in_container`, `doquiver_core`:
    /// `owornmask & (W_ARMOR | W_ACCESSORY)`).
    pub(crate) fn selected_suit_is_worn(&self, id: ItemId) -> bool {
        self.owornmask(id)
            .intersects(WornMask::W_ARMOR | WornMask::W_ACCESSORY)
    }

    /// C dig.c:2164–2167 removes worn references before corpse disposal
    /// (C `setnotworn`). A vanished item must not remain a dressing target.
    /// C's `obfree` and `setnotworn` leave the AC as it was: `find_ac` runs
    /// once a hero turn (allmain.c:453, `end_hero_action`).
    pub(crate) fn remove_destroyed_item_equipment(&mut self, id: ItemId) {
        self.setnotworn(id);
        self.reconcile_worn();
    }
}
