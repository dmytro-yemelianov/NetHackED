//! One public suit slot, using released C negative-multi/afternmv timing, and
//! one worn-amulet slot (C `uamul`, `W_AMUL`) for the amulet of life saving.
use nethacked_arena::{ActorId, ItemId, ItemLocation, ItemRecord, ItemStorage};
use nethacked_core::{ac::ArmorSlot, energy::NORMAL_SPEED};
use nethacked_data::{ItemDef, ItemKindId, Ruleset};
use nethacked_types::{Buc, ItemClass};
use serde::{Deserialize, Serialize};

use crate::{GameEvent, SimulationWorld};

/// One owner for actual armor slots, the worn amulet and the single dressing
/// callback.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentState {
    #[serde(default)]
    pub armor: Vec<(ArmorSlot, ItemId)>,
    #[serde(default)]
    pub dressing: Option<Dressing>,
    /// C `uamul`. Skipped when empty so payloads without a worn amulet stay
    /// byte-identical (owner decode re-encodes canonically).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amulet: Option<ItemId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dressing {
    pub item: ItemId,
    pub putting_on: bool,
    pub turns_left: u32,
}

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

/// C `Lifesaved` (`youprop.h:387`): the `W_AMUL` extrinsic set by `setworn`
/// from the worn amulet's `oc_oprop` (`worn.c:120-125`). True iff the slot
/// holds an existing item carried by `player`, of record class amulet, whose
/// shared identity is the amulet of life saving. BUC- and form-independent;
/// derived on read, no RNG or time.
pub fn worn_amulet_confers_lifesaving(
    equipment: &EquipmentState,
    items: &ItemStorage,
    rules: &Ruleset,
    player: ActorId,
) -> bool {
    equipment
        .amulet
        .and_then(|id| items.get(id))
        .is_some_and(|item| {
            item.location == ItemLocation::CarriedBy(player)
                && item.class == ItemClass::Amulet
                && is_life_saving_amulet(item, rules)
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
/// owner `execute_dressing`), for a carried item whose record class is amulet.
/// Wear: form (bounded W precheck, `do_wear.c:2438-2441`), already worn
/// (`:2214-2217`), slot full (`:2318-2322`), unsupported kind. Remove: not
/// worn (`:1773-1776`), cursed (`:1912`); no form gate on removal.
pub(crate) fn amulet_dressing_step(
    equipment: &EquipmentState,
    id: ItemId,
    item: &ItemRecord,
    rules: &Ruleset,
    polymorphed: bool,
    putting_on: bool,
) -> AmuletDressing {
    if putting_on {
        if polymorphed {
            AmuletDressing::Refuse("Amulet wearing in this form is not supported.")
        } else if equipment.amulet == Some(id) {
            AmuletDressing::Refuse("You are already wearing that!")
        } else if equipment.amulet.is_some() {
            AmuletDressing::Refuse("You are already wearing an amulet.")
        } else if !is_life_saving_amulet(item, rules) {
            AmuletDressing::Refuse("Wearing that amulet is not supported.")
        } else {
            AmuletDressing::PutOn
        }
    } else if equipment.amulet != Some(id) {
        AmuletDressing::Refuse("You are not wearing that.")
    } else if item.buc == Buc::Cursed {
        AmuletDressing::Refuse("You can't. It is cursed.")
    } else {
        AmuletDressing::TakeOff
    }
}

/// Apply an accepted amulet decision on either route. C `Amulet_on`
/// (`do_wear.c:968-969`) silently drops the weapon/quiver masks before
/// `setworn`; `Amulet_off` clears `W_AMUL` (`:1183`). No dressing record
/// (`oc_delay` 0), no AC change. The caller spends the one action.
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
    /// Read effective properties without changing the independent intrinsic owner.
    pub fn effective_hero_intrinsics(&self) -> nethacked_types::Intrinsics {
        let mut properties = self
            .arena
            .actors
            .get(self.player_id)
            .map(|hero| hero.intrinsics)
            .unwrap_or_default();
        let source = self
            .equipment
            .worn(ArmorSlot::Suit)
            .and_then(|id| self.arena.items.get(id))
            .filter(|item| {
                item.location == ItemLocation::CarriedBy(self.player_id)
                    && item.class == ItemClass::Armor
            })
            .and_then(|item| self.ruleset.item(&item.name))
            .filter(|def| {
                def.armor
                    .as_ref()
                    .is_some_and(|a| a.slot == ArmorSlot::Suit)
            })
            .and_then(|def| def.worn_property);
        properties.fire_resistance |=
            source == Some(nethacked_data::items::WornProperty::FireResistance);
        properties
    }

    /// C `Half_physical_damage` for the hero: items directly carried by the
    /// player actor (`items_carried_by` == C `gi.invent`); see
    /// [`invent_confers_half_physical_damage`].
    pub fn hero_has_half_physical_damage(&self) -> bool {
        invent_confers_half_physical_damage(
            self.arena
                .items_carried_by(self.player_id)
                .into_iter()
                .filter_map(|id| self.arena.items.get(id)),
        )
    }

    /// C `Lifesaved` for the hero; see [`worn_amulet_confers_lifesaving`].
    pub fn hero_is_lifesaved(&self) -> bool {
        worn_amulet_confers_lifesaving(
            &self.equipment,
            &self.arena.items,
            &self.ruleset,
            self.player_id,
        )
    }

    /// Worn suit or worn amulet (see [`EquipmentState::worn_guarded`]).
    pub(crate) fn selected_suit_is_worn(&self, id: ItemId) -> bool {
        self.equipment.worn_guarded(id)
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
                &self.equipment,
                item_id,
                item,
                &self.ruleset,
                self.hero.polymorph.is_some(),
                putting_on,
            );
            if let AmuletDressing::Refuse(text) = decision {
                return vec![GameEvent::LogMessage { text: text.into() }];
            }
            let events = apply_amulet_dressing(
                &mut self.equipment,
                &mut self.wielded_item,
                &mut self.hero.quivered_item,
                item_id,
                putting_on,
            );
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
        let worn = self.equipment.worn(ArmorSlot::Suit);
        if self.equipment.worn(ArmorSlot::Cloak).is_some()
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
            self.equipment.armor.push((ArmorSlot::Suit, item_id));
            // Released C dowear removes W_WEAPONS before setting W_ARM.
            if self.wielded_item == Some(item_id) {
                self.wielded_item = None;
            }
            if self.hero.quivered_item == Some(item_id) {
                self.hero.quivered_item = None;
            }
        }
        self.equipment.dressing = Some(Dressing {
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

    fn finish_dressing(&mut self, events: &mut Vec<GameEvent>) {
        let Some(dressing) = self.equipment.dressing.take() else {
            return;
        };
        if !dressing.putting_on {
            self.equipment.armor.retain(|(_, id)| *id != dressing.item);
        }
        events.push(GameEvent::DressingFinished {
            item: dressing.item,
            putting_on: dressing.putting_on,
        });
        self.recompute_hero_ac();
    }

    pub(crate) fn tick_dressing(&mut self, events: &mut Vec<GameEvent>) {
        let result = crate::passive_dressing::tick(
            &self.equipment,
            &super::command_frame::BorrowedObjects {
                items: &self.arena.items,
                rules: &self.ruleset,
            },
            self.player_id,
            self.arena
                .actors
                .get(self.player_id)
                .is_some_and(|a| !a.is_dead),
            self.divine_protection,
        );
        self.equipment = result.equipment;
        if let Some(ac) = result.ac {
            self.arena.actors[self.player_id].ac = ac;
        }
        events.extend(result.events);
    }

    /// C stop_donning (do_wear.c:1686-1724), called before a theft transfer.
    pub(crate) fn interrupt_dressing(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(dressing) = self.equipment.dressing.take() {
            if dressing.putting_on {
                self.equipment.armor.retain(|(_, id)| *id != dressing.item);
            }
            events.push(GameEvent::DressingInterrupted {
                item: dressing.item,
                putting_on: dressing.putting_on,
            });
            self.recompute_hero_ac();
        }
    }

    /// C cancel_doff/cancel_don: vanished/relocated items cannot be callback targets.
    pub(crate) fn reconcile_equipment(&mut self) {
        self.equipment = super::command_frame::reconcile(
            &self.equipment,
            &super::command_frame::BorrowedObjects {
                items: &self.arena.items,
                rules: &self.ruleset,
            },
            self.player_id,
        );
    }

    /// C dig.c:2164–2167 removes worn references before corpse disposal.
    /// A vanished item must not remain a pending dressing callback target.
    pub(crate) fn remove_destroyed_item_equipment(&mut self, id: ItemId) {
        self.equipment.armor.retain(|(_, item)| *item != id);
        if self
            .equipment
            .dressing
            .as_ref()
            .is_some_and(|d| d.item == id)
        {
            self.equipment.dressing = None;
        }
        self.reconcile_equipment();
        self.recompute_hero_ac();
    }
}
