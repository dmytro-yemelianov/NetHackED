//! Inventory manipulation: PickUp, Container Put & Take.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{strongmonst, throws_rocks};
use nethacked_data::props::intrinsic::I_SPECIAL;
use nethacked_data::{ItemKindId as K, Prop, WornMask};

use super::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::dig::{MAY_DESTROY, MAY_HIT};
use crate::events::GameEvent;
use crate::monmove::carry::form_load;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `weight_cap`'s levitation: not yet that of boots she is still putting
    /// on, and also that of a hero trapped in the floor.
    // C: part of hack.c weight_cap
    fn weight_levitates(&self) -> bool {
        let w = self.uprop(Prop::Levitation);
        let donned = self.worn.dressing.as_ref();
        let boots = donned.is_some_and(|d| d.putting_on && Some(d.item) == self.worn.uarmf);
        let not_yet = if boots { WornMask::W_ARMF.bits() } else { 0 };
        (w.intrinsic != 0 || w.extrinsic & !not_yet != 0) && w.blocked & !I_SPECIAL == 0
    }

    /// C `weight_cap` of her form from `ACURRSTR`, `ACURR(A_CON)`,
    /// levitation, a strong steed and, unless flying, wounded legs (C `EWounded_legs`'
    /// LEFT_SIDE and RIGHT_SIDE).
    // C: hack.c weight_cap
    pub fn hero_weight_capacity(&self) -> u32 {
        let strong = |s| self.mdat(s).is_some_and(strongmonst);
        let carried = self.usteed().is_some_and(strong);
        let levitating = self.weight_levitates() || self.is_airlevel() || carried;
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
    /// pieces of the purse weigh 1, and the boulders of a giant nothing.
    // C: hack.c inv_weight
    pub fn hero_carried_weight(&self) -> u32 {
        let gold = crate::exercise::gold_weight(self.player_gold);
        let all = nethacked_arena::carried_weight(&self.arena.items, self.player_id);
        let all = all.saturating_add(gold);
        if !self.youmonst_data().is_some_and(throws_rocks) {
            return all;
        }
        let boulder = |id: &ItemId| self.otyp(Some(*id)) == Some(K::BOULDER);
        let boulders = self.invent().into_iter().filter(boulder);
        all - boulders.map(|id| self.arena.items[id].weight).sum::<u32>()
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
}
