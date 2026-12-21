//! Shop economy and store payment handling.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::{ItemKindId as K, Material};
use serde::{Deserialize, Serialize};

use super::equipment::resolve_item_def;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// Hero charisma used for shop prices. The simulation has no attribute model, so a single
/// documented default stands in for `ACURR(A_CHA)` (C starting CHA is role-dependent and
/// rolled; 10 is a typical value and falls in the `8-10` band, buy x4/3, `shk.c:2963`).
pub const DEFAULT_CHARISMA: i32 = 10;

/// C's `shkp->m_id`, by which shopkeepers differ in what they offer for what
/// the hero does not know: the engine's monsters have no `m_id` (M5c).
const SHK_M_ID: u32 = 1;

/// The two real gems one of which a glass gem is priced as, from
/// `FIRST_GLASS_GEM` on.
// C: shk.c get_cost
const PASSES_FOR: [[K; 2]; 9] = [
    [K::DIAMOND, K::OPAL],
    [K::SAPPHIRE, K::AQUAMARINE],
    [K::RUBY, K::JASPER],
    [K::AMBER, K::TOPAZ],
    [K::JACINTH, K::AGATE],
    [K::CITRINE, K::CHRYSOBERYL],
    [K::BLACK_OPAL, K::JET],
    [K::EMERALD, K::JADE],
    [K::AMETHYST, K::FLUORITE],
];

/// Modular economy ledger tracking unpaid shop merchandise and valuation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EconomyLedger {
    pub unpaid_items: Vec<(ItemId, u32)>,
}

impl EconomyLedger {
    /// Create a new, empty unpaid items ledger.
    pub fn new() -> Self {
        Self {
            unpaid_items: Vec::new(),
        }
    }

    /// Create a ledger wrapping existing items.
    pub fn with_items(unpaid_items: Vec<(ItemId, u32)>) -> Self {
        Self { unpaid_items }
    }

    /// Check if an item is unpaid store merchandise.
    pub fn is_unpaid(&self, id: ItemId) -> bool {
        self.unpaid_items.iter().any(|(i, _)| *i == id)
    }

    /// Get the unpaid base cost recorded for an item.
    pub fn get_unpaid_base_cost(&self, id: ItemId) -> Option<u32> {
        self.unpaid_items
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, cost)| *cost)
    }

    /// Remove an item from the unpaid ledger.
    pub fn remove_unpaid(&mut self, id: ItemId) {
        self.unpaid_items.retain(|(i, _)| *i != id);
    }

    /// Record a new unpaid item and its base cost.
    pub fn record_unpaid(&mut self, id: ItemId, base_cost: u32) {
        self.unpaid_items.push((id, base_cost));
    }

    /// Clear all entries from the ledger.
    pub fn clear(&mut self) {
        self.unpaid_items.clear();
    }
}

impl SimulationWorld {
    /// C `shk.c:2947-2951` dunce/tourist surcharge for the hero. Worn slots are not
    /// modelled, so a carried "dunce cap" stands in for a worn one (as carried armor does
    /// for `some_armor`); shirts are not in the item catalog, so the visible-shirt case is
    /// never true.
    pub(crate) fn hero_dunce_or_tourist(&self) -> bool {
        // C shk.c get_cost: `uarmh && uarmh->otyp == DUNCE_CAP`, worn, not carried
        let dunce_cap = self.wears_dunce_cap();
        let ulevel = self
            .arena
            .actors
            .get(self.player_id)
            .map(|p| p.level)
            .unwrap_or(1);
        nethacked_core::dunce_or_tourist_surcharge(
            dunce_cap,
            self.role_is(nethacked_data::RoleId::Tourist),
            ulevel,
            false,
        )
    }

    /// The type of `id` while the hero does not know it.
    fn unknown_type(&self, id: ItemId) -> Option<K> {
        let otyp = self.otyp(id)?;
        (!self.dknown(id) || !self.oc_name_known(otyp)).then_some(otyp)
    }

    /// What C charges for a glass gem the hero does not know: the price of a
    /// real one, the same for a whole game. C takes it from `ubirthday`, which
    /// the engine has not; its own number of a game is the seed.
    // C: shk.c get_cost
    fn glass_price(&self, otyp: K) -> Option<u32> {
        let first = K::WORTHLESS_WHITE_GLASS.obj_index().0;
        let n = otyp.obj_index().0;
        let [one, other] = *PASSES_FOR.get(usize::from(n.checked_sub(first)?))?;
        let n = u64::from(otyp.obj_index().c_otyp());
        let real = if self.seed % n >= n / 2 { one } else { other };
        self.ruleset.item_by_id(real).map(|gem| gem.cost)
    }

    /// Price the shopkeeper charges for the item `id` of base cost `base` (C `shk.c:2877`
    /// `get_cost`). Artifact pricing and the angry-shopkeeper surcharge are not applied.
    pub(crate) fn shop_buy_price(&self, id: ItemId, base: u32) -> u32 {
        let unknown = self.unknown_type(id);
        let glass = unknown.and_then(|otyp| self.glass_price(otyp));
        // 0: a record without its number yet (`next_ident` gives none)
        let o_id = self.arena.items.get(id).map_or(0, |item| item.obj.o_id);
        let unid = unknown.is_some() && o_id != 0;
        nethacked_core::buy_price(
            glass.unwrap_or(base),
            DEFAULT_CHARISMA,
            self.hero_dunce_or_tourist(),
            nethacked_core::oid_price_adjustment(unid, glass.is_some(), o_id),
            false,
            false,
        )
    }

    /// Price the shopkeeper offers for one of the item `id` of base cost `base` (C
    /// `shk.c:3148` `set_cost`).
    pub(crate) fn shop_sell_price(&self, id: ItemId, base: u32) -> u32 {
        let unknown = self.unknown_type(id);
        let gem = unknown.filter(|otyp| *otyp >= K::DILITHIUM_CRYSTAL);
        let stone = |otyp: &K| {
            matches!(
                self.oc_material(*otyp),
                Material::Gemstone | Material::Glass
            )
        };
        if let Some(otyp) = gem.filter(stone) {
            // different shop keepers give different prices
            let nth = otyp.obj_index().0 - K::DILITHIUM_CRYSTAL.obj_index().0;
            return u32::from(nth) % (6 - SHK_M_ID % 3) + 3;
        }
        let lowball = nethacked_core::shk_sell_lowball(unknown.is_some(), gem.is_some(), SHK_M_ID);
        nethacked_core::sell_price(base, self.hero_dunce_or_tourist(), lowball)
    }

    pub(crate) fn handle_pay(&mut self) -> Vec<GameEvent> {
        if self.billing_settlement_deferred() {
            return Vec::new();
        }
        let mut events = Vec::new();
        let carried = self.invent();
        let mut total_due = 0u32;
        let mut to_pay = Vec::new();

        for &item_id in &carried {
            if let Some(cost) = self.get_unpaid_cost(item_id) {
                total_due += cost;
                to_pay.push(item_id);
            }
        }

        if to_pay.is_empty() {
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::no_unpaid_items(self.locale).into(),
            });
        } else if self.player_gold < total_due {
            let zm = self.currency(total_due.into());
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::not_enough_gold(
                    total_due,
                    self.player_gold,
                    &zm,
                    self.locale,
                ),
            });
        } else {
            self.player_gold -= total_due;
            for id in to_pay {
                self.remove_unpaid(id);
            }
            let zm = self.currency(total_due.into());
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::pay_shopkeeper(total_due, &zm, self.locale),
            });
            self.scheduler.hero_act(NORMAL_SPEED);
        }

        events
    }

    pub fn handle_price_check(&mut self, item_index: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if item_index >= carried.len() {
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::no_item_to_appraise(self.locale).into(),
            });
            return events;
        }

        let has_shopkeeper = self
            .arena
            .actors
            .values()
            .any(|a| a.name == "shopkeeper" && !a.is_dead);
        if !has_shopkeeper {
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::no_shopkeeper_to_appraise(self.locale).into(),
            });
            return events;
        }

        let item_id = carried[item_index];
        let name = self.cxname_observe(item_id);
        if let Some(item) = self.arena.items.get(item_id) {
            let base_cost = resolve_item_def(item, &self.ruleset).map_or(20, |it| it.cost);
            let buy = self.shop_buy_price(item_id, base_cost);
            let sell = self.shop_sell_price(item_id, base_cost);
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::price_appraisal(&name, sell, buy, self.locale),
            });
            self.scheduler.hero_act(NORMAL_SPEED);
        }

        events
    }
}
