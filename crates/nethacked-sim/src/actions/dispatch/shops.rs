//! The commands M5c adds: chatting and the bill's listing. Each reaches the stub of its card
//! (X1) and nothing more until C1 and B1 replace them; running and travel are R1's
//! (`run::cmd`).

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_core::ActionAst;

impl SimulationWorld {
    pub(super) fn dispatch_shops(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::Chat(dir) => self.dotalk(dir, events),
            ActionAst::InventoryBill => {
                // C: invent.c dotypeinv (`Iu`: the unpaid objects)
                let carried = self.invent();
                let _ = self.count_unpaid(&carried);
                if self.hero_rooms.ushops[0] != 0 {
                    let _ = self.doinvbill(0); // invent.c:3838
                }
            }
            other => debug_assert!(false, "{other:?} is not a shop command"),
        }
    }
}
