//! Inventory manipulation: PickUp, Container Put & Take.

use nethacked_arena::ItemLocation;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::Coord;
use rand::Rng;

use super::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::end::{Killer, MAGICAL_EXPLOSION};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `weight_cap` for the ordinary form from `ACURRSTR`, `ACURR(A_CON)`,
    /// levitation and, unless flying, wounded legs (C `EWounded_legs`'
    /// LEFT_SIDE and RIGHT_SIDE).
    // C: hack.c weight_cap
    pub fn hero_weight_capacity(&self) -> u32 {
        // not modelled: forms (M7), a strong steed (M7), the Plane of Air
        // (M6), and Boots_on's levitation boots while donning (S3)
        let levitating = self.levitation();
        let legs = self.uprop(Prop::WoundedLegs).extrinsic;
        let sides = [WornMask::W_RINGL, WornMask::W_RINGR];
        let wounded = sides.iter().filter(|s| legs & s.0 != 0).count() as u8;
        let wounded = if self.flying() { 0 } else { wounded };
        nethacked_core::inventory::weight_cap(
            self.acurrstr(),
            self.acurr(Attr::Con),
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

    /// C `near_capacity` for the ordinary-form contexts above.
    pub fn hero_encumbrance(&self) -> nethacked_core::inventory::EncumbranceTier {
        nethacked_core::inventory::encumbrance_tier(
            self.hero_carried_weight(),
            self.hero_weight_capacity(),
        )
    }

    /// Builds the C `mbag_explodes` view of an arena item and its recursive
    /// contents. The kind is the object's `otyp`; charges are `enchantment` (`obj->spe`).
    fn bag_check_tree(&self, id: nethacked_arena::ItemId) -> nethacked_core::BagCheckItem {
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

    /// C `do_boh_explosion` (`pickup.c:2517-2532`): each content item is
    /// destroyed with probability 1/13 (`is_boh_item_gone`, `pickup.c:2509`),
    /// otherwise scattered. Scatter is approximated by dropping the item at the
    /// hero's square (no `scatter()` flight/damage model in the sim).
    fn do_boh_explosion(&mut self, bag: nethacked_arena::ItemId) {
        let hero_coord = self.arena.actors.get(self.player_id).map(|p| p.coord);
        for content in self.arena.items_in_container(bag) {
            if self.rn2(13) != 0 {
                if let Some(c) = hero_coord {
                    self.arena.set_location(content, ItemLocation::Floor(c));
                    continue;
                }
            }
            self.destroy_item_tree(content);
        }
    }

    /// Destroys an item and everything inside it.
    fn destroy_item_tree(&mut self, id: nethacked_arena::ItemId) {
        for c in self.arena.items_in_container(id) {
            self.destroy_item_tree(c);
        }
        self.arena.destroy_item(id);
    }

    /// C `in_container`'s refusals of something worn or a welded weapon,
    /// before even checking magic bags.
    // C: pickup.c in_container
    fn stash_refused(&mut self, item_id: nethacked_arena::ItemId) -> Option<Vec<GameEvent>> {
        let mut events = Vec::new();
        if self.selected_suit_is_worn(item_id) {
            events.push(GameEvent::LogMessage {
                text: "You cannot stash something you are wearing.".into(),
            });
        } else if Some(item_id) == self.uwep() && self.welded_learn(self.uwep()) {
            self.weldmsg(self.uwep(), &mut events);
        } else {
            return None;
        }
        Some(events)
    }

    /// `obj` leaves the pack for `container`, and the line of it; an ice box
    /// changes a corpse before it joins a stack there.
    // C: pickup.c in_container
    fn stash(
        &mut self,
        obj: nethacked_arena::ItemId,
        container: nethacked_arena::ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        self.setnotworn(obj);
        let line = self.put_into_line(obj, container);
        let frozen = self.corpse_freeze_snapshot(obj);
        self.freeinv(obj);
        // a moment only: `add_to_container` below gives the number
        self.arena.items[obj].location = ItemLocation::InContainer(container);
        self.apply_corpse_freeze_transitions(frozen);
        self.arena.items[obj].location = ItemLocation::Limbo;
        say(events, &line);
        self.add_to_container(container, obj);
    }

    pub(crate) fn handle_put_in_container(
        &mut self,
        item_index: usize,
        container_index: usize,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if item_index < carried.len() && container_index < carried.len() {
            let item_id = carried[item_index];
            let container_id = carried[container_index];
            // Indexed selection maps to menu_loot's n=1 attempt: even a rejected
            // callback costs time (pickup.c:3365-3376,3391), without bag RNG.
            if let Some(refused) = self.stash_refused(item_id) {
                self.scheduler.hero_act(NORMAL_SPEED);
                return refused;
            }
            if item_id == container_id {
                events.push(GameEvent::LogMessage {
                    text: "You cannot put something inside itself!".into(),
                });
            } else {
                let item = self.arena.items.get(item_id).unwrap().clone();
                let container = self.arena.items.get(container_id).unwrap().clone();
                if !container.is_container {
                    say(&mut events, &self.not_a_container(container_id));
                } else if container.is_bag_of_holding && {
                    // pickup.c:2658: only a BoH checks the inserted object.
                    let tree = self.bag_check_tree(item_id);
                    let rng = &mut self.rng;
                    nethacked_core::mbag_explodes(&tree, 0, &mut |bound| {
                        rng.random_range(0..bound.max(1))
                    })
                } {
                    // Magical container explosion!
                    events.push(GameEvent::LogMessage {
                        text: "The magical energies rupture the fabric of space! The bag explodes with a blinding flash!".into(),
                    });
                    self.setnotworn(item_id);
                    self.setnotworn(container_id);
                    // pickup.c:2667-2668: an inserted BoH scatters its own contents
                    // first, then the outer bag's (pickup.c:2683).
                    if item.is_bag_of_holding {
                        self.do_boh_explosion(item_id);
                    }
                    self.do_boh_explosion(container_id);
                    // The inserted object was never inserted: obfree() deletes it.
                    // obfree deletes contents too; a BoH's were already extracted above.
                    self.destroy_item_tree(item_id);
                    self.arena.destroy_item(container_id);
                    // pickup.c:2693: losehp(d(6, 6), "magical explosion").
                    let damage: u32 = (0..6).map(|_| self.rnd(6)).sum();
                    self.losehp(damage as i32, Killer::an(MAGICAL_EXPLOSION), &mut events);
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else {
                    self.stash(item_id, container_id, &mut events);
                    self.scheduler.hero_act(NORMAL_SPEED);
                }
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: "Invalid item index for container action.".into(),
            });
        }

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
        let carried = self.invent();
        if idx < carried.len() {
            let item_id = carried[idx];
            let Some(item) = self.arena.items.get(item_id) else {
                return events;
            };

            let kind = resolve_item_def(item, &self.ruleset).and_then(|def| def.id);
            let player_coord = self
                .arena
                .actors
                .get(self.player_id)
                .map(|p| p.coord)
                .unwrap_or(Coord::new_unchecked(0, 0));
            let on_vs = self.vibrating_square == Some(player_coord);

            // C: apply.c doapply, the switch on `obj->otyp`
            if kind == Some(K::BELL_OF_OPENING) {
                self.use_bell(item_id, on_vs, &mut events);
            } else if kind == Some(K::CANDELABRUM_OF_INVOCATION) {
                self.use_candelabrum(item_id, on_vs, &mut events);
            } else if matches!(kind, Some(K::TALLOW_CANDLE | K::WAX_CANDLE)) {
                self.use_candle(item_id, &mut events);
            } else if matches!(kind, Some(K::OIL_LAMP | K::MAGIC_LAMP | K::BRASS_LANTERN)) {
                self.use_lamp(item_id, &mut events);
            } else {
                // C: the last line of `doapply` (apply.c); not modelled:
                // the other tools (M7)
                say(
                    &mut events,
                    Messages::dont_know_how_to_use_that(self.locale),
                );
                return events;
            }
            self.scheduler.hero_act(NORMAL_SPEED);
        } else {
            events.push(GameEvent::LogMessage {
                text: "You don't have that item in your pack.".into(),
            });
        }
        events
    }
}
