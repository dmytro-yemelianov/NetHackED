//! Reading a scroll or a book (`r`).

use super::*;

impl SimulationWorld {
    pub(crate) fn handle_read(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let carried = self.invent();
        if idx < carried.len() {
            let item_id = carried[idx];
            let item = self.arena.items.get(item_id).cloned();
            if let Some(item) = item {
                if self.cannot_read_blind(&item, &mut events) {
                    return events; // C ECMD_OK
                }
                if item.class == ItemClass::Scroll {
                    self.read_scroll(item_id, &mut events);
                    self.scheduler.hero_act(NORMAL_SPEED);
                } else if item.class == ItemClass::Spellbook {
                    self.doread_book(item_id, &mut events);
                } else if !self.read_garment(item_id, &mut events) {
                    // not modelled: the other things C reads: fortune cookies, conical
                    // caps, credit cards, cans of grease, markers, coins, the Orb of
                    // Fate, candy bars (M8)
                    events.push(GameEvent::LogMessage {
                        text: self.silly_thing("read", item_id),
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
}
