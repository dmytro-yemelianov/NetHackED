//! Putting on and taking off a suit, with C's negative-multi/afternmv timing,
//! and the worn amulet (C `uamul`, `W_AMUL`), over the worn slots of
//! [`crate::worn::Worn`].
use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::{ac::ArmorSlot, energy::NORMAL_SPEED};
use nethacked_data::{ItemDef, ItemKindId, Ruleset, WornMask};
use nethacked_types::{Buc, ItemClass};
use serde::{Deserialize, Serialize};

use crate::{GameEvent, SimulationWorld};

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

/// Canonical-id identity (C `AMULET_OF_LIFE_SAVING`); never a display name.
fn is_life_saving_amulet(item: &ItemRecord, rules: &Ruleset) -> bool {
    resolve_item_def(item, rules).is_some_and(|def| {
        def.class == ItemClass::Amulet && def.id == Some(ItemKindId::AMULET_OF_LIFE_SAVING)
    })
}

/// The route-shared amulet Wear/Remove decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AmuletDressing {
    /// No time, no state change, no RNG: exactly one log message.
    Refuse(&'static str),
    PutOn,
    TakeOff,
}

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
    /// Worn suit or worn amulet: the items the drop, stash, quiver and fire
    /// guards refuse (C `canletgo`, `in_container`, `doquiver_core` refuse
    /// any `W_ARMOR | W_ACCESSORY` item; S3 widens it).
    pub(crate) fn selected_suit_is_worn(&self, id: ItemId) -> bool {
        self.worn_in(ArmorSlot::Suit) == Some(id) || self.uamul() == Some(id)
    }

    /// C `Amulet_on` (`remove_worn_item`, then `setworn(amul, W_AMUL)`) or
    /// `Amulet_off` (`setworn(NULL, W_AMUL)`). No dressing record
    /// (`oc_delay` 0), no AC change. The caller spends the one action.
    // C: do_wear.c Amulet_on, Amulet_off
    fn amulet_dressing(&mut self, id: ItemId, putting_on: bool) -> Vec<GameEvent> {
        if putting_on {
            // not modelled: remove_worn_item's uwepgone and untwoweapon texts (M3, K2)
            self.setnotworn(id);
            self.setworn(Some(id), WornMask::W_AMUL);
        } else {
            self.setworn(None, WornMask::W_AMUL);
        }
        amulet_events(id, putting_on)
    }

    pub(crate) fn handle_dressing(&mut self, index: usize, putting_on: bool) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(item_id) = self
            .arena
            .items_carried_by(self.player_id)
            .get(index)
            .copied()
        else {
            return vec![GameEvent::LogMessage {
                text: "You don't have that item.".into(),
            }];
        };
        let item = self.arena.items.get(item_id).unwrap();
        let Some(def) = self.ruleset.item(&item.name) else {
            return events;
        };
        // Amulets precede the suit gates (and so the suit form check).
        if item.class == ItemClass::Amulet {
            let decision = amulet_dressing_step(
                self.uamul(),
                item_id,
                item,
                &self.ruleset,
                self.hero.polymorph.is_some(),
                putting_on,
            );
            if let AmuletDressing::Refuse(text) = decision {
                return vec![GameEvent::LogMessage { text: text.into() }];
            }
            let events = self.amulet_dressing(item_id, putting_on);
            self.scheduler.hero_act(NORMAL_SPEED);
            return events;
        }
        // Eligibility and delay are owned facts, never display-name guesses.
        if item.class != ItemClass::Armor
            || !def
                .armor
                .as_ref()
                .is_some_and(|a| a.slot == ArmorSlot::Suit)
        {
            return vec![GameEvent::LogMessage {
                text: "This action requires a suit of armor.".into(),
            }];
        }
        // Form fitting/racial exceptions need the effective-form equipment path.
        if self.hero.polymorph.is_some() {
            return vec![GameEvent::LogMessage {
                text: "Suit dressing in this form is not supported.".into(),
            }];
        }
        let worn = self.worn_in(ArmorSlot::Suit);
        if self.worn_in(ArmorSlot::Cloak).is_some()
            || (putting_on && worn.is_some())
            || (!putting_on && worn != Some(item_id))
        {
            return vec![GameEvent::LogMessage {
                text: "You cannot wear or remove that suit now.".into(),
            }];
        }
        // C select_off's basic curse check returns without setting takeoff.mask;
        // armor_or_accessory_off then returns ECMD_OK, spending no turn.
        if !putting_on && item.buc == Buc::Cursed {
            return vec![GameEvent::LogMessage {
                text: "You can't. It is cursed.".into(),
            }];
        }
        let delay = def.oc_delay;
        if putting_on {
            // Released C dowear removes W_WEAPONS before setting W_ARM.
            if self.owornmask(item_id).intersects(WornMask::W_WEAPONS) {
                self.setnotworn(item_id);
            }
            self.setworn(Some(item_id), WornMask::W_ARM);
        }
        self.worn.dressing = Some(Dressing {
            item: item_id,
            putting_on,
            turns_left: delay,
        });
        events.push(GameEvent::DressingStarted {
            item: item_id,
            putting_on,
        });
        if delay == 0 {
            self.finish_dressing(&mut events);
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    /// The dressing's last turn: a suit taken off leaves its slot
    /// (C `Armor_off`'s `setworn(NULL, W_ARM)`), then `find_ac`.
    fn finish_dressing(&mut self, events: &mut Vec<GameEvent>) {
        let Some(dressing) = self.worn.dressing.take() else {
            return;
        };
        if !dressing.putting_on {
            self.setnotworn(dressing.item);
        }
        events.push(GameEvent::DressingFinished {
            item: dressing.item,
            putting_on: dressing.putting_on,
        });
        self.find_ac();
    }

    /// One turn of the dressing: worn state reconciled first, then the
    /// countdown; the hero's death stops it.
    pub(crate) fn tick_dressing(&mut self, events: &mut Vec<GameEvent>) {
        self.reconcile_worn();
        let alive = self
            .arena
            .actors
            .get(self.player_id)
            .is_some_and(|a| !a.is_dead);
        if !alive {
            self.worn.dressing = None;
            return;
        }
        let Some(d) = self.worn.dressing.as_mut() else {
            return;
        };
        d.turns_left = d.turns_left.saturating_sub(1);
        if d.turns_left == 0 {
            self.finish_dressing(events);
        }
    }

    /// C stop_donning (do_wear.c:1686-1724), called before a theft transfer.
    pub(crate) fn interrupt_dressing(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(dressing) = self.worn.dressing.take() {
            if dressing.putting_on {
                self.setnotworn(dressing.item);
            }
            events.push(GameEvent::DressingInterrupted {
                item: dressing.item,
                putting_on: dressing.putting_on,
            });
            self.find_ac();
        }
    }

    /// C dig.c:2164–2167 removes worn references before corpse disposal
    /// (C `setnotworn`). A vanished item must not remain a dressing target.
    pub(crate) fn remove_destroyed_item_equipment(&mut self, id: ItemId) {
        self.setnotworn(id);
        self.reconcile_worn();
        self.find_ac();
    }
}
