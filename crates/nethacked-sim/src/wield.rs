//! Wielding and readying (C `wield.c`).

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_types::SlotId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `w`: wield the carried item at `idx`.
    // C: wield.c dowield
    pub(crate) fn wield(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.arena.items_carried_by(self.player_id);
        if idx < carried.len() {
            let item_id = carried[idx];
            self.set_uwep(Some(item_id));
            let name = self
                .arena
                .items
                .get(item_id)
                .map(|i| i.name.clone())
                .unwrap_or_default();
            events.push(GameEvent::ItemWielded {
                actor: self.player_id,
                item: item_id,
            });
            events.push(GameEvent::LogMessage {
                text: format!("You wield the {name}."),
            });
            self.scheduler.hero_act(NORMAL_SPEED);
        } else {
            events.push(GameEvent::LogMessage {
                text: "You don't have that item to wield.".into(),
            });
        }

        events
    }

    /// `Q`: ready the carried item `idx` in the quiver.
    // C: wield.c dowieldquiver
    pub fn quiver(&mut self, idx: SlotId) -> Vec<GameEvent> {
        let mut events = Vec::new();
        // C doquiver_core/wield.c:565-567 refuses worn armor with ECMD_OK.
        if self.selected_suit_is_worn(idx) {
            return vec![GameEvent::LogMessage {
                text: "You cannot ready that!".into(),
            }];
        }
        self.scheduler.hero_act(NORMAL_SPEED);

        // Check if item exists in arena and is carried by player
        let items = self.arena.items_carried_by(self.player_id);
        if items.contains(&idx) {
            self.set_uquiver(Some(idx));
            let item_name = self
                .arena
                .items
                .get(idx)
                .map(|i| i.name.as_str())
                .unwrap_or("item");
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::quiver_success(item_name, self.locale),
            });
        }
        events
    }

    /// `w -`: empty the hands. Not yet: no time passes.
    // C: wield.c dowield
    pub(crate) fn wield_hands(&mut self) -> Vec<GameEvent> {
        self.not_yet()
    }

    /// `w` of part of a stack. Not yet: no time passes.
    // C: wield.c dowield
    pub(crate) fn wield_count(&mut self, _item: usize, _count: u32) -> Vec<GameEvent> {
        self.not_yet()
    }

    /// `Q -`: empty the quiver. Not yet: no time passes.
    // C: wield.c dowieldquiver
    pub(crate) fn quiver_empty(&mut self) -> Vec<GameEvent> {
        self.not_yet()
    }

    /// `Q` of part of a stack. Not yet: no time passes.
    // C: wield.c dowieldquiver
    pub(crate) fn quiver_count(&mut self, _item: SlotId, _count: u32) -> Vec<GameEvent> {
        self.not_yet()
    }

    /// `x`: swap the wielded and the alternate weapon. Not yet: no time passes.
    // C: wield.c doswapweapon
    pub(crate) fn swap_weapon(&mut self) -> Vec<GameEvent> {
        self.not_yet()
    }

    /// `X`: two-weapon combat. Not yet: no time passes.
    // C: wield.c dotwoweapon
    pub(crate) fn two_weapon(&mut self) -> Vec<GameEvent> {
        self.not_yet()
    }
}
