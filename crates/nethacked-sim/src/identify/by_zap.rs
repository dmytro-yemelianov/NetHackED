//! What a zap teaches: C calls `learnwand` (`by_use`) where the effect of a
//! wand shows. The zap records its effects, and here the hero's eyes judge
//! them.

use nethacked_arena::ItemId;
use nethacked_dungeon::room::rtype::SHOPBASE;

use nethacked_types::Coord;

use crate::actions::wand::ports::Disclosure;
use crate::end::more_experienced;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The hero zapped `obj` and it did what `shown` lists. Called after the
    /// whole zap: the engine's zap ends at the first monster and at a closed
    /// door, so C draws nothing between its `learnwand` and this one.
    // not modelled: zap_map's `find_drawbridge` and `is_db_wall` for a wand of
    // opening or locking and for a portcullis, and probing's `db_under_typ`
    // (M7)
    // C: zap.c weffects, zapnodir, bhitm, bhit, zap_map
    pub(crate) fn zap_discloses(
        &mut self,
        obj: ItemId,
        shown: &[Disclosure],
        events: &mut Vec<crate::GameEvent>,
    ) {
        if shown.is_empty() {
            return;
        }
        let (cansee, _) = self.compute_perception();
        if shown.contains(&Disclosure::Ray) {
            // weffects: a ray discloses its wand, seen or not
            let was_unkn = !self.otyp(obj).is_some_and(|otyp| self.oc_name_known(otyp));
            self.learnwand(obj);
            if was_unkn {
                more_experienced(&mut self.progress, 0, 10);
            }
            return;
        }
        for effect in shown {
            if let Disclosure::DrawbridgeDestroyed(at) = effect {
                self.bridge_drops_its_boulder(*at, events);
            }
        }
        let known = shown.iter().any(|effect| match effect {
            // findit gives sufficient feedback even when it finds nothing
            Disclosure::SecretDoors => true,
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
            Disclosure::DrawbridgeDestroyed(_) => true,
            _ => false,
        });
        if learn_it {
            self.learnwand(obj);
        }
        // zap.c bhit: a broken door of a shop is damage the hero pays for once the bolt has flown
        let mut shopdoor = false;
        for effect in shown {
            if let Disclosure::DoorBroken(at) = effect {
                if !self.in_rooms(*at, SHOPBASE).is_empty() {
                    shopdoor = true;
                    self.add_damage(*at, crate::shk::SHOP_DOOR_COST);
                }
            }
        }
        if shopdoor {
            self.pay_for_damage("destroy", false, events);
        }
    }

    /// The boulder on a drawbridge that fell into the moat falls after it.
    // not modelled: the debris, `rn2(6)` iron chains that `scatter` throws
    // about, and the portcullis of `get_wall_for_db`, which the old castle lacks (card C2)
    // C: dbridge.c destroy_drawbridge
    fn bridge_drops_its_boulder(&mut self, at: Coord, events: &mut Vec<crate::GameEvent>) {
        if let Some(boulder) = self.floor_boulder_at(at) {
            self.obj_extract_self(boulder);
            self.flooreffects(boulder, at, "fall", events);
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
