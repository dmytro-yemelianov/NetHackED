//! What a monster carries (G2; C steal.c `mpickobj`).

use nethacked_arena::{ActorId, HowLost, ItemId, ItemLocation};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mpickobj(mon, obj)` (steal.c): the monster `mon`, no pet, takes
    /// `obj`. If the hero does not see it with her eyes, she loses track of
    /// what she knew of `obj`. True when the object merged into a stack the
    /// monster carries (and is gone). Stub (G2): today's, moved from
    /// `throw/unicorn.rs`.
    // C: steal.c mpickobj, mkobj.c add_to_minv
    pub fn mpickobj(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("mpickobj");
        // not modelled: a shop's bill and no_charge, a light source in an engulfer,
        // carry_obj_effects, and u.ustuck, whom she feels (M5)
        if !self.canseemon(&self.arena.actors[mon]) {
            self.unknow_object(obj);
        }
        let item = &mut self.arena.items[obj];
        item.obj.how_lost = match item.obj.how_lost {
            HowLost::Thrown => HowLost::Stolen,
            HowLost::Dropped => HowLost::None,
            other => other,
        };
        for otmp in self.arena.items_carried_by(mon) {
            if self.merged(otmp, obj, events) {
                return true;
            }
        }
        self.arena.items[obj].location = ItemLocation::CarriedBy(mon);
        false
    }
}
