//! Erosion, proofing and grease of a new object (C `mkobj_erosions`).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;

use super::Birthplace;
use crate::world::SimulationWorld;

/// C's worst erosion of one kind.
const MAX_ERODE: u8 = 3;

impl SimulationWorld {
    /// C `may_generate_eroded(otmp)`: nothing of the hero's first inventory,
    /// nor what cannot erode, nor a monster's part, nor an artifact.
    // C: mkobj.c may_generate_eroded
    fn may_generate_eroded(&self, id: ItemId, place: Birthplace) -> bool {
        if self.scheduler.turn <= 1 && !place.in_mklev {
            return false;
        }
        let otyp = self.otyp(id);
        let item = &self.arena.items[id];
        let damage = self.damageable(item.class, otyp);
        !item.proofed
            && self.erosion_matters(item.class, otyp)
            && (damage.first || damage.second)
            && !matches!(otyp, Some(K::WORM_TOOTH | K::UNICORN_HORN))
            && item.artifact_id.is_none()
    }

    /// C `mkobj_erosions(otmp)`: a small chance of proofing or of erosion
    /// of either kind, and a smaller one of grease.
    // C: mkobj.c mkobj_erosions
    pub(super) fn mkobj_erosions(&mut self, id: ItemId, place: Birthplace) {
        if !self.may_generate_eroded(id, place) {
            return;
        }
        if self.rn2(100) == 0 {
            self.arena.items[id].proofed = true;
        } else {
            let damage = self.damageable(self.arena.items[id].class, self.otyp(id));
            if self.rn2(80) == 0 && damage.first {
                self.arena.items[id].erosion = self.erosion_roll();
            }
            if self.rn2(80) == 0 && damage.second {
                self.arena.items[id].obj.oeroded2 = self.erosion_roll();
            }
        }
        if self.rn2(1000) == 0 {
            self.arena.items[id].obj.greased = true;
        }
    }

    /// One level of erosion, and 1 in 9 another, to the worst.
    fn erosion_roll(&mut self) -> u8 {
        let mut eroded = 1;
        while eroded < MAX_ERODE && self.rn2(9) == 0 {
            eroded += 1;
        }
        eroded
    }
}
