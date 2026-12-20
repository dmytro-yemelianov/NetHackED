//! The armor being put on or taken off ([`Dressing`], C's `afternmv`),
//! the item identity the wear code reads, and the worn-item guards; the
//! parked owner runtime's older equipment state. The wearing itself is
//! `crate::wear`.
use nethacked_arena::{ItemId, ItemRecord};
#[cfg(feature = "owner-runtime")]
use nethacked_core::ac::ArmorSlot;
#[cfg(feature = "owner-runtime")]
use nethacked_data::ItemKindId;
use nethacked_data::{ItemDef, Ruleset, WornMask};
#[cfg(feature = "owner-runtime")]
use nethacked_types::{Buc, ItemClass};
use serde::{Deserialize, Serialize};

#[cfg(feature = "owner-runtime")]
use crate::GameEvent;
use crate::SimulationWorld;

/// The parked owner runtime's pre-`Worn` equipment: armor slots, the worn
/// amulet and the dressing. The live world keeps [`crate::worn::Worn`].
#[cfg(feature = "owner-runtime")]
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentState {
    #[serde(default)]
    pub armor: Vec<(ArmorSlot, ItemId)>,
    #[serde(default)]
    pub dressing: Option<Dressing>,
    /// C `uamul`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amulet: Option<ItemId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dressing {
    pub item: ItemId,
    pub putting_on: bool,
    pub turns_left: u32,
}

#[cfg(feature = "owner-runtime")]
impl EquipmentState {
    pub fn worn(&self, slot: ArmorSlot) -> Option<ItemId> {
        self.armor
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, id)| *id)
    }

    /// The worn amulet reference (C `uamul`), if any.
    pub fn worn_amulet(&self) -> Option<ItemId> {
        self.amulet
    }

    /// Worn suit or worn amulet: the items the drop, stash, quiver and fire
    /// guards refuse (C `canletgo`, `in_container`, `doquiver_core`).
    pub fn worn_guarded(&self, id: ItemId) -> bool {
        self.worn(ArmorSlot::Suit) == Some(id) || self.amulet == Some(id)
    }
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

#[cfg(feature = "owner-runtime")]
/// Canonical-id identity (C `AMULET_OF_LIFE_SAVING`); never a display name.
fn is_life_saving_amulet(item: &ItemRecord, rules: &Ruleset) -> bool {
    resolve_item_def(item, rules).is_some_and(|def| {
        def.class == ItemClass::Amulet && def.id == Some(ItemKindId::AMULET_OF_LIFE_SAVING)
    })
}

#[cfg(feature = "owner-runtime")]
/// The route-shared amulet Wear/Remove decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AmuletDressing {
    /// No time, no state change, no RNG: exactly one log message.
    Refuse(&'static str),
    PutOn,
    TakeOff,
}

#[cfg(feature = "owner-runtime")]
/// One pure decision for both production routes (legacy `handle_dressing`,
/// owner `execute_dressing`), for a carried item whose record class is
/// amulet; `uamul` is the worn amulet. Wear: form (bounded W precheck,
/// `do_wear.c:2438-2441`), already worn (`:2214-2217`), slot full
/// (`:2318-2322`), unsupported kind. Remove: not worn (`:1773-1776`), cursed
/// (`:1912`); no form gate on removal.
pub(crate) fn amulet_dressing_step(
    uamul: Option<ItemId>,
    id: ItemId,
    item: &ItemRecord,
    rules: &Ruleset,
    polymorphed: bool,
    putting_on: bool,
) -> AmuletDressing {
    if putting_on {
        if polymorphed {
            AmuletDressing::Refuse("Amulet wearing in this form is not supported.")
        } else if uamul == Some(id) {
            AmuletDressing::Refuse("You are already wearing that!")
        } else if uamul.is_some() {
            AmuletDressing::Refuse("You are already wearing an amulet.")
        } else if !is_life_saving_amulet(item, rules) {
            AmuletDressing::Refuse("Wearing that amulet is not supported.")
        } else {
            AmuletDressing::PutOn
        }
    } else if uamul != Some(id) {
        AmuletDressing::Refuse("You are not wearing that.")
    } else if item.buc == Buc::Cursed {
        AmuletDressing::Refuse("You can't. It is cursed.")
    } else {
        AmuletDressing::TakeOff
    }
}

#[cfg(feature = "owner-runtime")]
fn amulet_events(id: ItemId, putting_on: bool) -> Vec<GameEvent> {
    vec![
        GameEvent::DressingStarted {
            item: id,
            putting_on,
        },
        GameEvent::DressingFinished {
            item: id,
            putting_on,
        },
    ]
}

/// The parked owner runtime's amulet application over its pre-`Worn` state
/// (C `Amulet_on`'s `remove_worn_item` for the weapon and quiver, then
/// `setworn`; `Amulet_off`).
#[cfg(feature = "owner-runtime")]
pub(crate) fn apply_amulet_dressing(
    equipment: &mut EquipmentState,
    wielded: &mut Option<ItemId>,
    quivered: &mut Option<ItemId>,
    id: ItemId,
    putting_on: bool,
) -> Vec<GameEvent> {
    if putting_on {
        if *wielded == Some(id) {
            *wielded = None;
        }
        if *quivered == Some(id) {
            *quivered = None;
        }
        equipment.amulet = Some(id);
    } else {
        equipment.amulet = None;
    }
    amulet_events(id, putting_on)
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
