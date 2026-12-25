//! Light that passes (C light.c `show_transient_light`,
//! `transient_light_cleanup`): a camera's flash, a lit lamp in flight.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `show_transient_light(obj, x, y)`: the lit `obj` flies by `at` and
    /// shows what is there; without it a flash lights the square alone.
    // C keeps a light on each square of the flash until the cleanup; here the
    // last one shines, and what the others showed is remembered
    // C: light.c show_transient_light
    #[allow(clippy::ptr_arg)] // the events of its callers' table
    pub(crate) fn show_transient_light(
        &mut self,
        obj: Option<ItemId>,
        at: Coord,
        _events: &mut Vec<GameEvent>,
    ) {
        let was = match obj {
            // no need to temporarily light an already lit spot
            None if self.level.lit_at(at) => return,
            None => {
                self.moveloop.glow.camera_flash = Some(at);
                None
            }
            Some(obj) => {
                let was = self.arena.items[obj].location.clone();
                self.arena.set_location(obj, ItemLocation::Floor(at));
                Some((obj, was))
            }
        };
        self.vision_recalc();
        let radius = obj
            .and_then(|o| self.lamp_light(o))
            .map_or(0, |l| l.1 as i64);
        for mon in self.fmon() {
            let m = &self.arena.actors[mon];
            if dist2(m.coord, at) <= radius * radius && self.canseemon(m) {
                self.arena.actors[mon].mon.mtemplit = true;
            }
        }
        if let Some((obj, was)) = was {
            self.arena.set_location(obj, was);
        }
    }

    /// C `transient_light_cleanup()`: the flash is over, and a monster that
    /// only the passing light showed is remembered as unseen.
    // C: light.c transient_light_cleanup
    #[allow(clippy::ptr_arg)] // the events of its callers' table
    pub(crate) fn transient_light_cleanup(&mut self, _events: &mut Vec<GameEvent>) {
        if self.moveloop.glow.camera_flash.take().is_some() || self.vision.full_recalc {
            self.vision_recalc();
        }
        for mon in self.fmon() {
            if !std::mem::take(&mut self.arena.actors[mon].mon.mtemplit) {
                continue;
            }
            let m = &self.arena.actors[mon];
            let at = m.coord;
            if !self.canspotmon(m) {
                self.map_invisible(at);
            }
        }
    }
}
