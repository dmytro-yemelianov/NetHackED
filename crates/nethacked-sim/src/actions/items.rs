//! Item usage: Quaff potions, Read scrolls/spellbooks, Cast spells, Zap wands, Dip in water.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::{buc::WaterType, energy::NORMAL_SPEED};
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Direction, ItemClass};

use super::equipment::resolve_item_def;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

mod charging;
mod read;

/// Lowercase, trim and drop a leading article from a wish query.
pub fn normalize_wish_name(query: &str) -> String {
    let lower = query.trim().to_lowercase();
    for article in ["a ", "an ", "the "] {
        if let Some(rest) = lower.strip_prefix(article) {
            return rest.trim().to_string();
        }
    }
    lower
}

impl SimulationWorld {
    /// Draws one C enchant roll from `self.rng` in the range of `draw`
    /// (`rn2(n)`: `0..n`, `rnd(n)`: `1..=n`); no draw yields 0.
    pub(crate) fn draw_enchant(&mut self, draw: nethacked_core::EnchantDraw) -> u32 {
        match draw {
            nethacked_core::EnchantDraw::None => 0,
            nethacked_core::EnchantDraw::Rn2(n) => self.rn2(n.max(1)),
            nethacked_core::EnchantDraw::Rnd(n) => self.rnd(n.max(1)),
        }
    }

    /// The dip of a named object or of her hands (`item_index` `None`) into a
    /// carried potion or, with no potion, what is underfoot.
    // not ported: potion_dip but for water, and dipping her hands (Q1)
    // C: part of potion.c dodip
    pub(crate) fn dodip(
        &mut self,
        item_index: Option<usize>,
        potion: Option<usize>,
        menu: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(item_index) = item_index else {
            return;
        };
        let Some(potion) = potion else {
            return self.dodip_here(item_index, menu, events);
        };
        if let Some(water) = self.water_of(potion) {
            events.extend(self.handle_dip(item_index, water));
        }
    }

    /// The water the carried potion at `index` holds, if it is water.
    fn water_of(&self, index: usize) -> Option<WaterType> {
        let id = *self.invent().get(index)?;
        if self.otyp(id) != Some(K::POT_WATER) {
            return None;
        }
        Some(match self.arena.items[id].buc {
            Buc::Blessed => WaterType::Holy,
            Buc::Cursed => WaterType::Unholy,
            Buc::Uncursed => WaterType::Plain,
        })
    }

    // not ported: H2Opotion_dip's useup of the potion (Q1)
    pub(crate) fn handle_dip(
        &mut self,
        item_index: usize,
        into_water: WaterType,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if item_index < carried.len() {
            let item_id = carried[item_index];
            if self.arena.items.contains_key(item_id) {
                self.dip_into_water(item_id, into_water, &mut events);
                self.scheduler.hero_act(NORMAL_SPEED);
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: "You don't have that item to dip.".into(),
            });
        }
        events
    }

    pub fn handle_dip_potion(&mut self, reagent_idx: usize, target_idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if reagent_idx < carried.len() && target_idx < carried.len() && reagent_idx != target_idx {
            let reagent_id = carried[reagent_idx];
            let target_id = carried[target_idx];
            let (reagent, target) = (self.otyp(reagent_id), self.otyp(target_id));

            if self.arena.items.get(reagent_id).is_some()
                && self.arena.items.get(target_id).is_some()
            {
                if let Some(result) = nethacked_data::mix_alchemy(reagent, target)
                    .and_then(|kind| self.ruleset.item_by_id(kind))
                    .map(|def| def.name.clone())
                {
                    self.potions_mix(target_id, reagent_id, &result, &mut events);
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else {
                    say(&mut events, Messages::interesting(self.locale));
                }
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: "Invalid items to mix.".into(),
            });
        }
        events
    }

    pub(crate) fn handle_quaff(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if idx < carried.len() {
            let item_id = carried[idx];
            let item = self.arena.items.get(item_id).cloned();
            if let Some(item) = item {
                if item.class == ItemClass::Potion {
                    self.useup(item_id); // C potion.c dodrink
                    let kind = self.otyp_of(&item);
                    // The old Rust law: every healing potion gives 10 HP (C potion.c
                    // peffect_healing, extra_healing and full_healing are not ported)
                    if matches!(
                        kind,
                        Some(K::POT_HEALING | K::POT_EXTRA_HEALING | K::POT_FULL_HEALING)
                    ) {
                        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                            p.hp = (p.hp + 10).min(p.max_hp);
                        }
                        events.push(GameEvent::LogMessage {
                            text: "You quaff the potion. You feel much better!".into(),
                        });
                    } else if kind == Some(K::POT_ACID) {
                        self.peffect_acid(item.buc, &mut events);
                    } else {
                        self.dopotion(&item, &mut events);
                    }
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else {
                    events.push(GameEvent::LogMessage {
                        text: self.silly_thing("drink", item_id),
                    });
                }
            }
        } else {
            events.push(GameEvent::LogMessage {
                text: Messages::no_such_object(self.locale).into(),
            });
        }
        events
    }

    /// The genocided monsters of the level die, as C's `mondead` has it: what
    /// they carried falls, and a hero held by one is free.
    // not modelled: the shape changers and the eggs of the species (M7)
    // C: part of kill_genocided_monsters (mon.c)
    fn wipe_genocided_from_floor(&mut self, events: &mut Vec<GameEvent>) {
        for aid in self.fmon() {
            let m = &self.arena.actors[aid];
            if !m.is_dead && self.actor_is_genocided(&m.name) {
                self.mondead(aid, events);
            }
        }
    }

    pub(crate) fn handle_zap_wand(&mut self, dir: Direction) -> Vec<GameEvent> {
        self.handle_zap(super::wand::Selection::First, dir)
    }

    pub(crate) fn handle_zap_selected_wand(
        &mut self,
        item_index: u32,
        expected_item: Option<ItemId>,
        dir: Direction,
    ) -> Vec<GameEvent> {
        let index = item_index;
        let expected = expected_item;
        self.handle_zap(super::wand::Selection::Selected { index, expected }, dir)
    }
}

/// C `otyp == FAKE_AMULET_OF_YENDOR`, the plastic imitation.
pub fn is_fake_amulet(item: &nethacked_arena::ItemRecord) -> bool {
    matches!(&item.definition,
        Some(nethacked_types::ItemDefinition::Vanilla(symbol)) if symbol == K::FAKE_AMULET_OF_YENDOR.c_name())
}

/// True only for the genuine Amulet of Yendor (not the wished-for plastic imitation).
pub fn is_real_amulet(item: &nethacked_arena::ItemRecord) -> bool {
    // C `otyp == AMULET_OF_YENDOR`; the plastic one is FAKE_AMULET_OF_YENDOR
    matches!(&item.definition,
        Some(nethacked_types::ItemDefinition::Vanilla(symbol)) if symbol == K::AMULET_OF_YENDOR.c_name())
}
