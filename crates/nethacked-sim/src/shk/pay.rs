//! The stubs of card P1 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until P1 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `shk.c` `money2u` (card P1): a stub until its card replaces it.
    // C: shk.c money2u
    pub fn money2u(&mut self, _mon: ActorId, _amount: i64, _events: &mut Vec<GameEvent>) {
        self.entered_stub("money2u");
    }
}

impl SimulationWorld {
    /// `p`: pay the bill. The engine pays through `ActionAst::Pay`; P1 routes both here.
    /// Until P1 ports it, the hero pays at once for what she carries on the
    /// bill, at its billed price, and it comes off its shopkeeper's bill.
    // C: shk.c dopay
    pub fn dopay(&mut self) -> Vec<GameEvent> {
        self.entered_stub("dopay");
        let mut events = Vec::new();
        let to_pay: Vec<ItemId> = self
            .invent()
            .into_iter()
            .filter(|&o| self.is_unpaid(o))
            .collect();
        let due: i64 = to_pay
            .iter()
            .map(|&o| self.unpaid_cost(o, crate::shk::COST_CONTENTS))
            .sum();
        let due_u32 = u32::try_from(due).unwrap_or(u32::MAX);
        let locale = self.locale;
        if to_pay.is_empty() {
            let text = nethacked_i18n::Messages::no_unpaid_items(locale).into();
            events.push(GameEvent::LogMessage { text });
        } else if self.player_gold < due_u32 {
            let zm = self.currency(due);
            let text =
                nethacked_i18n::Messages::not_enough_gold(due_u32, self.player_gold, &zm, locale);
            events.push(GameEvent::LogMessage { text });
        } else {
            // until P1 ports dopay the gold leaves the purse, not money2mon
            self.player_gold -= due_u32;
            for obj in to_pay {
                let shkp = self.bill_shk_of(obj);
                self.subfrombill_of(obj, shkp);
            }
            let zm = self.currency(due);
            let text = nethacked_i18n::Messages::pay_shopkeeper(due_u32, &zm, locale);
            events.push(GameEvent::LogMessage { text });
            self.scheduler
                .hero_act(nethacked_core::energy::NORMAL_SPEED);
        }
        events
    }
}
