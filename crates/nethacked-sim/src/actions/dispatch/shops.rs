//! The commands M5c adds: running, travel, chatting and the bill's listing. Each reaches the
//! stub of its card (X1) and nothing more until R1, C1 and B1 replace them.

use nethacked_core::ActionAst;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    pub(super) fn dispatch_shops(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::Run(dir, mode) => {
                // C: cmd.c rhack (`context.run` set from the key, then `domove`)
                self.move_ctx.run = mode.context_run();
                self.move_ctx.mv = true;
                events.extend(self.domove(dir));
                self.end_running(true);
            }
            ActionAst::Travel(at) => self.start_travel(at, events),
            ActionAst::Retravel => {
                let (x, y) = self.move_ctx.travelcc;
                let at = Coord::new_unchecked(x.max(0) as usize, y.max(0) as usize);
                self.start_travel(at, events);
            }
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

    /// C `dotravel` (cmd.c:5366): the goal is `u.tx`, `u.ty` and the cache `iflags.travelcc`; the
    /// steps are `findtravelpath` (R1).
    // C: cmd.c dotravel
    fn start_travel(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let ctx = &mut self.move_ctx;
        ctx.travelcc = (at.x as i16, at.y as i16);
        (ctx.travel, ctx.travel1, ctx.run, ctx.mv) = (true, true, 8, true);
        self.hero_rooms.tx = at.x as i16;
        self.hero_rooms.ty = at.y as i16;
        let _ = self.findtravelpath(0); // TRAVP_TRAVEL
        let _ = events;
        self.end_running(true);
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
