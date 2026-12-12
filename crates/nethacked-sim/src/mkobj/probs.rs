//! The object probabilities (C `o_init.c`, `mkobj.c`): the class totals and the
//! gem probabilities that follow the level the hero is on.

use nethacked_types::BranchId;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `oinit` (o_init.c:395): level-dependent initialization, run on every
    /// level arrival. For now it counts its calls (G2 replaces the counter).
    // C: o_init.c oinit
    pub(crate) fn oinit(&mut self) {
        self.objects.oinit_calls += 1;
    }

    /// C `setgemprobs(dlev)` (o_init.c:65): the gem probabilities for a level
    /// (`None` is C's null level, depth 0). Not ported yet (G2).
    // C: o_init.c setgemprobs
    pub fn setgemprobs(&mut self, _level: Option<(BranchId, usize)>) {}

    /// C `init_oclass_probs` (o_init.c:253): each class's total probability.
    /// Not ported yet (G2).
    // C: o_init.c init_oclass_probs
    pub fn init_oclass_probs(&mut self) {}
}
