//! A monster's species (C mondata.c `set_mon_data`).

use nethacked_arena::ActorId;

use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `set_mon_data(mon, ptr)`: `mon` becomes of species `ptr`. What C
    /// reads from `mon->data` the engine keeps in the record: the name, the
    /// armor class, the speed, the alignment, the resistances and the
    /// abilities. A slower form keeps its share of the unused movement.
    // C: mondata.c set_mon_data
    pub fn set_mon_data(&mut self, mon: ActorId, ptr: Mndx) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let def = &rules.monsters[ptr];
        let a = &mut self.arena.actors[mon];
        let old_speed = rules.monster_for_actor(a).map_or(0, |d| d.speed);
        let base = def.create_record_with_hp(a.coord, a.hp, a.max_hp, a.level);
        (a.name, a.species) = (base.name, base.species);
        (a.ac, a.speed, a.alignment) = (base.ac, base.speed, base.alignment);
        (a.intrinsics, a.is_unique, a.abilities) =
            (base.intrinsics, base.is_unique, base.abilities);
        // prorate unused movement if new form is slower
        let new_speed = def.speed;
        if a.movement != 0 && new_speed < old_speed {
            a.movement = a.movement * new_speed / old_speed;
        }
    }
}
