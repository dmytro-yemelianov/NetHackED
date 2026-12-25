//! Item usage: Quaff potions, Read scrolls/spellbooks, Cast spells, Zap wands.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Direction, ItemClass};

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
