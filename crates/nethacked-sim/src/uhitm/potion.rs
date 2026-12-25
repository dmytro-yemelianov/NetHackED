//! The hero hits a monster with a potion in her hand (C uhitm.c
//! `hmon_hitmon_potion`).

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::potion::POTHIT_HERO_BASH;
use crate::weapon::WeaponObj;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `hmon_hitmon_potion(hmd, mon, obj)`: the potion breaks on `mon`,
    /// before the damage of the blow, which is 1. Whether that killed `mon`.
    // C: uhitm.c hmon_hitmon_potion
    pub(super) fn hmon_hitmon_potion(
        &mut self,
        mon: ActorId,
        obj: &WeaponObj,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let obj = if self.arena.items[obj.id].quantity > 1 {
            self.splitobj(obj.id, 1)
        } else {
            self.setuwep(None, events);
            obj.id
        };
        self.freeinv(obj, events);
        self.potionhit(mon, obj, POTHIT_HERO_BASH, events);
        self.deadmonster(mon)
    }
}
