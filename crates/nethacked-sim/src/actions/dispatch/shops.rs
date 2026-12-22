//! The commands of shops and talk: `#chat` runs `dotalk`; `Iu` counts the unpaid objects and, in a
//! shop, the used-up ones on the bill (`doinvbill(0)`).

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
