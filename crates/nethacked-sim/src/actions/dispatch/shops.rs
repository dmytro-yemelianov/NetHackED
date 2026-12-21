//! The commands M5c adds: chatting and the bill's listing. Each reaches the stub of its card
//! (X1) and nothing more until C1 and B1 replace them; running and travel are R1's
//! (`run::cmd`).

use nethacked_core::ActionAst;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    pub(super) fn dispatch_shops(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::Chat(dir) => self.handle_chat(dir, events),
            ActionAst::InventoryBill => {
                // C: invent.c dotypeinv (`Iu`: the unpaid objects)
                let carried = self.invent();
                let _ = self.count_unpaid(&carried);
                let _ = self.doinvbill(0);
            }
            other => debug_assert!(false, "{other:?} is not a shop command"),
        }
    }

    /// C `dochat` (talk.c): the monster in `dir` talks; a shopkeeper's talk is `shk_chat`.
    // not modelled: the rest of `dochat` and `domonnoise` (C1)
    // C: talk.c dochat
    fn handle_chat(&mut self, dir: nethacked_types::Direction, events: &mut Vec<GameEvent>) {
        let (dx, dy) = dir.delta();
        let hero = self.hero_coord();
        let (x, y) = (hero.x as isize + dx, hero.y as isize + dy);
        if x < 0 || y < 0 || (dx, dy) == (0, 0) {
            return;
        }
        let at = Coord::new_unchecked(x as usize, y as usize);
        if let Some(mtmp) = self.mon_at(at) {
            if self.arena.actors[mtmp].mon.isshk {
                self.shk_chat(mtmp, events);
            }
        }
    }
}
