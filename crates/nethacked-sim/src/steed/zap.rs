//! The steed below a wand that is zapped down (C zap.c `zap_steed`).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;

use crate::events::GameEvent;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `zap_steed(obj)`: whether her steed was hit.
    // C: zap.c zap_steed
    pub(crate) fn zap_steed(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let (Some(steed), Some(otyp)) = (self.usteed(), self.otyp(obj)) else {
            return false;
        };
        self.attack.bhitpos = Some(self.arena.actors[steed].coord);
        self.attack.notonhead = false;
        match otyp {
            K::WAN_PROBING => {
                self.probe_monster(steed, events);
                self.learnwand(obj);
            }
            K::WAN_TELEPORTATION | K::SPE_TELEPORT_AWAY => {
                // you go together; the same criteria as when unmounted (zapyourself)
                self.tele(events);
                let u0 = self.plight.u0();
                let control = self.teleport_control() && !self.stunned();
                if control || !self.couldsee(u0) || dist2(u0, self.hero_coord()) >= 16 {
                    self.learnwand(obj);
                }
            }
            K::SPE_CURE_SICKNESS
            | K::WAN_MAKE_INVISIBLE
            | K::WAN_CANCELLATION
            | K::SPE_CANCELLATION
            | K::WAN_POLYMORPH
            | K::SPE_POLYMORPH
            | K::WAN_STRIKING
            | K::SPE_FORCE_BOLT
            | K::WAN_SLOW_MONSTER
            | K::SPE_SLOW_MONSTER
            | K::WAN_SPEED_MONSTER
            | K::SPE_HEALING
            | K::SPE_EXTRA_HEALING
            | K::SPE_DRAIN_LIFE
            | K::WAN_OPENING
            | K::SPE_KNOCK => {
                self.bhitm(steed, obj, events);
            }
            _ => return false,
        }
        true
    }
}
