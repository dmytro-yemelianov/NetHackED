//! The stubs of card R1 of M7b: the card's port replaces each.

use crate::SimulationWorld;

impl SimulationWorld {
    // C: role.c randrole
    pub(crate) fn randrole(&mut self, _for_display: bool) -> i32 {
        self.entered_stub("randrole");
        0
    }

    // C: u_init.c skills_for_role
    pub(crate) fn skills_for_role(&mut self) {
        self.entered_stub("skills_for_role");
    }

    // C: u_init.c u_init_carry_attr_boost
    pub(crate) fn u_init_carry_attr_boost(&mut self) {
        self.entered_stub("u_init_carry_attr_boost");
    }

    // C: attrib.c vary_init_attr
    pub(crate) fn vary_init_attr(&mut self) {
        self.entered_stub("vary_init_attr");
    }
}
