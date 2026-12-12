//! What a zap teaches: C calls `learnwand` (`by_use`) where the effect of a
//! wand shows. The zap records its effects, and here the hero's eyes judge
//! them.

use nethacked_arena::ItemId;

use crate::actions::wand::ports::Disclosure;
use crate::end::more_experienced;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The hero zapped `obj` and it did what `shown` lists. Called after the
    /// whole zap: the engine's zap ends at the first monster and at a closed
    /// door, so C draws nothing between its `learnwand` and this one.
    // C: zap.c weffects, zapnodir, bhitm, bhit, zap_map
    pub(crate) fn zap_discloses(&mut self, obj: ItemId, shown: &[Disclosure]) {
        if shown.is_empty() {
            return;
        }
        let (cansee, canspotmon) = self.compute_perception();
        if shown.contains(&Disclosure::Ray) {
            // weffects: a ray discloses its wand, seen or not
            let was_unkn = !self.otyp(obj).is_some_and(|otyp| self.oc_name_known(otyp));
            self.learnwand(obj);
            if was_unkn {
                more_experienced(&mut self.progress, 0, 10);
            }
            return;
        }
        let known = shown.iter().any(|effect| match effect {
            // findit gives sufficient feedback even when it finds nothing
            Disclosure::SecretDoors => true,
            // not modelled: M_AP_TYPE, a created mimic in disguise (M5)
            Disclosure::Created(mon) => canspotmon.contains(mon),
            _ => false,
        });
        if known {
            self.zapnodir_learns(obj);
        }
        let learn_it = shown.iter().any(|effect| match effect {
            Disclosure::Struck(at) => cansee.contains(at),
            // no monster is invisible yet: canseemon before is canspotmon after
            Disclosure::Polymorphed(at) => !self.hallucination() && cansee.contains(at),
            Disclosure::DoorBroken(at) => cansee.contains(at) || !self.deaf(),
            Disclosure::DrawbridgeDestroyed => true,
            _ => false,
        });
        if learn_it {
            self.learnwand(obj);
        }
    }

    /// The end of `zapnodir`, after an effect that gives a seen wand away.
    // C: zap.c zapnodir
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
