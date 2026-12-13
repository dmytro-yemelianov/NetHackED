//! A mimic's disguise (C2; C makemon.c `set_mimic_sym`).

use nethacked_arena::ActorId;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `set_mimic_sym(mon)` (makemon.c): the shape a mimic takes
    /// (`m_ap_type`, `mappearance`). Stub (C2): nothing.
    // C: makemon.c set_mimic_sym
    pub fn set_mimic_sym(&mut self, _mon: ActorId) {
        self.entered_stub("set_mimic_sym");
    }
}
