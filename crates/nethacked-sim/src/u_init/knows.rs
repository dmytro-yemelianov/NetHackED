//! The hero's starting knowledge (C `u_init.c` `knows_object`, `knows_class`,
//! the calls at the end of `u_init_role` and `u_init_race`) and the kit's
//! discoveries. The bodies are the `ident` lane's (I2); until then they change
//! nothing.

use nethacked_arena::ItemId;
use nethacked_data::RoleId;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The role's starting knowledge: the knowledge lines of C `u_init_role`
    /// (u_init.c:637). Not ported yet (I2).
    // C: u_init.c u_init_role
    pub(crate) fn knows_role(&mut self, _role: RoleId) {}

    /// The race's starting knowledge: the knowledge lines of C `u_init_race`
    /// (u_init.c:792). Not ported yet (I2).
    // C: u_init.c u_init_race
    pub(crate) fn knows_race(&mut self) {}

    /// What `ini_inv_use_obj` discovers of a kit object (u_init.c). Not ported yet (I2).
    // C: u_init.c ini_inv_use_obj
    pub(crate) fn discover_kit_object(&mut self, _id: ItemId) {}
}
