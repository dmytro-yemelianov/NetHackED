//! The species a quest names.

use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The species a quest names (`get_role_quest_config`, C role.c
    /// `urole[]`), also for its nemesis's death in combat.
    pub(crate) fn species_named(&self, name: &str) -> Option<Mndx> {
        let def = self.ruleset.monster(name)?;
        self.ruleset
            .monsters
            .iter()
            .position(|d| d.id == def.id && d.name == def.name)
    }
}
