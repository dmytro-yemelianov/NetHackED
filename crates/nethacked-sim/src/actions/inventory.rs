//! Inventory manipulation: PickUp, Container Put & Take.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use super::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::dig::{MAY_DESTROY, MAY_HIT};
use crate::events::GameEvent;
use crate::identify::is_container;
use crate::monmove::carry::form_load;
use crate::music::is_instrument;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `weight_cap` of her form from `ACURRSTR`, `ACURR(A_CON)`,
    /// levitation and, unless flying, wounded legs (C `EWounded_legs`'
    /// LEFT_SIDE and RIGHT_SIDE).
    // C: hack.c weight_cap
    pub fn hero_weight_capacity(&self) -> u32 {
        // not modelled: a strong steed (M7c), and
        // `Boots_on`'s levitation boots while donning (M7)
        let levitating = self.levitation() || self.is_airlevel();
        let legs = self.uprop(Prop::WoundedLegs).extrinsic;
        let sides = [WornMask::W_RINGL, WornMask::W_RINGR];
        let wounded = sides.iter().filter(|s| legs & s.0 != 0).count() as u8;
        let wounded = if self.flying() { 0 } else { wounded };
        let form = self.youmonst_data().filter(|_| self.hero.upolyd());
        nethacked_core::form_weight_cap(
            self.acurrstr(),
            self.acurr(Attr::Con),
            |cap| form.map_or(cap, |mdat| form_load(mdat, cap)),
            levitating,
            wounded,
        )
    }

    /// Owned arena roots include their recursively weighted contents exactly
    /// once. Item weights already include stack quantities. A hundred gold
    /// pieces of the purse weigh 1.
    // C: hack.c inv_weight
    pub fn hero_carried_weight(&self) -> u32 {
        let gold = crate::exercise::gold_weight(self.player_gold);
        nethacked_arena::carried_weight(&self.arena.items, self.player_id).saturating_add(gold)
    }

    /// C `near_capacity`.
    pub fn hero_encumbrance(&self) -> nethacked_core::inventory::EncumbranceTier {
        nethacked_core::inventory::encumbrance_tier(
            self.hero_carried_weight(),
            self.hero_weight_capacity(),
        )
    }

    /// C `calc_capacity(xtra_wt)`: the encumbrance with `xtra_wt` more
    /// carried.
    // C: hack.c calc_capacity
    pub(crate) fn calc_capacity(&self, xtra_wt: i64) -> nethacked_core::inventory::EncumbranceTier {
        let wc = self.hero_weight_capacity();
        let wt = self.inv_weight() + xtra_wt + i64::from(wc);
        nethacked_core::inventory::encumbrance_tier(wt.max(0) as u32, wc)
    }

    /// Builds the C `mbag_explodes` view of an arena item and its recursive
    /// contents. The kind is the object's `otyp`; charges are `enchantment` (`obj->spe`).
    pub(crate) fn bag_check_tree(
        &self,
        id: nethacked_arena::ItemId,
    ) -> nethacked_core::BagCheckItem {
        use nethacked_core::{BagCheckItem, BagCheckKind};
        let rec = self.arena.items.get(id);
        let otyp = rec
            .and_then(|r| resolve_item_def(r, &self.ruleset))
            .and_then(|def| def.id);
        let kind = match rec {
            Some(r) if r.is_bag_of_holding => BagCheckKind::BagOfHolding,
            Some(r) if otyp == Some(K::WAN_CANCELLATION) => BagCheckKind::WandOfCancellation {
                charges: i32::from(r.enchantment),
            },
            Some(r) if otyp == Some(K::BAG_OF_TRICKS) => BagCheckKind::BagOfTricks {
                charges: i32::from(r.enchantment),
            },
            _ => BagCheckKind::Other,
        };
        BagCheckItem {
            kind,
            children: self
                .arena
                .items_in_container(id)
                .into_iter()
                .map(|c| self.bag_check_tree(c))
                .collect(),
        }
    }

    /// C `do_boh_explosion(boh, on_floor)` of a carried bag: what was in it is
    /// gone or flies about.
    // not modelled: mbag_item_gone's price of a shop's things (M8)
    // C: pickup.c do_boh_explosion
    pub(crate) fn do_boh_explosion(&mut self, bag: ItemId, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        self.arena.items[bag].obj.in_use = true;
        for otmp in self.arena.items_in_container(bag) {
            if self.rn2(13) == 0 {
                self.obfree(otmp); // is_boh_item_gone
            } else {
                let _ = self.scatter(here, 4, MAY_HIT | MAY_DESTROY, Some(otmp), events);
            }
        }
    }

    /// The command that puts the carried object `item_index` into the
    /// carried container `container_index`: C `menu_loot`'s put-in of one
    /// object, which takes the turn even when `in_container` refuses it
    /// (pickup.c:3365-3376,3391).
    // not modelled here: the menu's take-out (`out_container`, the command
    // `TakeFromContainer`), and a count's `splitobj` and `unsplitobj`: the
    // command puts a whole stack (M8)
    // C: pickup.c menu_loot
    pub(crate) fn handle_put_in_container(
        &mut self,
        item_index: usize,
        container_index: usize,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        let (Some(&obj), Some(&container)) =
            (carried.get(item_index), carried.get(container_index))
        else {
            say(&mut events, "Invalid item index for container action.");
            return events;
        };
        if !self.arena.items[container].is_container {
            // the engine's refusal: C's menu offers containers only
            say(&mut events, &self.not_a_container(container));
            return events;
        }
        let _ = self.in_container(obj, container, &mut events);
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    pub(crate) fn handle_take_from_container(
        &mut self,
        container_index: usize,
        item_index: usize,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if container_index < carried.len() {
            let container_id = carried[container_index];
            let in_container = self.arena.items_in_container(container_id);
            if item_index < in_container.len() {
                let item_id = in_container[item_index];
                self.lift_out(item_id, container_id, &mut events);
            } else {
                events.push(GameEvent::LogMessage {
                    text: "There is no such item in that container.".into(),
                });
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: "Invalid container index.".into(),
            });
        }

        events
    }

    /// Whether `Apply` lights or snuffs this item: the lamps, the candles and the candelabrum
    /// (C apply.c doapply, light.c).
    pub fn is_lightable(&self, item: &nethacked_arena::ItemRecord) -> bool {
        matches!(
            self.otyp_of(item),
            Some(
                K::OIL_LAMP
                    | K::MAGIC_LAMP
                    | K::BRASS_LANTERN
                    | K::TALLOW_CANDLE
                    | K::WAX_CANDLE
                    | K::CANDELABRUM_OF_INVOCATION
            )
        )
    }

    pub(crate) fn handle_apply(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(&item_id) = self.invent().get(idx) else {
            events.push(GameEvent::LogMessage {
                text: "You don't have that item in your pack.".into(),
            });
            return events;
        };
        // evading your grasp costs a turn; just be grateful that you don't
        // drop it as well
        let held = self.retouch_object(&mut Some(item_id), false, &mut events);
        let took = held && self.apply_tool(item_id, &mut events);
        if !held || self.applied(item_id, took, &mut events) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
        events
    }

    /// `doapply`'s switch on `obj->otyp`: whether the time is spent now. It is
    /// not while she is asked: the answer spends it.
    // part of C `doapply` (apply.c)
    fn apply_tool(&mut self, item_id: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let Some(item) = self.arena.items.get(item_id) else {
            return false;
        };
        let kind = resolve_item_def(item, &self.ruleset).and_then(|def| def.id);
        let here = self.hero_coord();
        // C: On_stairs too, for the bell (apply.c:1209) and the candles (:1361)
        let on_vs = self.invocation_pos(here) && self.stairway_at(here).is_none();
        match kind {
            _ if item.class == ItemClass::Wand => {
                return self.do_break_wand(item_id, events) != 0;
            }
            Some(K::MIRROR) => return self.use_mirror(item_id) != 0,
            Some(K::BELL_OF_OPENING) => self.use_bell(item_id, on_vs, events),
            Some(K::CANDELABRUM_OF_INVOCATION) => self.use_candelabrum(item_id, on_vs, events),
            Some(K::TALLOW_CANDLE | K::WAX_CANDLE) => return self.use_candle(item_id, events),
            Some(k) if is_instrument(k) => return self.do_play_instrument(item_id, events),
            Some(K::OIL_LAMP | K::MAGIC_LAMP | K::BRASS_LANTERN) => self.use_lamp(item_id, events),
            Some(K::MAGIC_MARKER) => return self.dowrite(item_id, events),
            _ if self.is_pick(item_id) || self.is_axe(item_id) => {
                return self.use_pick_axe(item_id, events);
            }
            Some(K::SKELETON_KEY | K::LOCK_PICK | K::CREDIT_CARD) => {
                // she is asked for a direction
                let at = nethacked_types::Coord::new_unchecked(0, 0);
                return self.pick_lock(item_id, at, None, events) != 0;
            }
            Some(k) if k != K::BAG_OF_TRICKS && is_container(k) => {
                self.apply_container(item_id, events);
                return false;
            }
            _ => {
                // C: the last line of `doapply` (apply.c); not modelled:
                // the other tools (M7)
                say(events, Messages::dont_know_how_to_use_that(self.locale));
                return false;
            }
        }
        true
    }
}
