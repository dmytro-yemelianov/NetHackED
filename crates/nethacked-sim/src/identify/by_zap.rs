//! What a zap that needs no direction teaches.

use nethacked_arena::ItemId;

use crate::end::more_experienced;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The end of `zapnodir`, after an effect that gives a seen wand away.
    // C: part of zapnodir (zap.c)
    pub(crate) fn zapnodir_learns(&mut self, obj: ItemId) {
        let Some(otyp) = self.otyp(obj).filter(|_| self.dknown(obj)) else {
            return;
        };
        if !self.oc_name_known(otyp) {
            more_experienced(&mut self.progress, 0, 10);
        }
        self.learnwand(obj);
    }
}
