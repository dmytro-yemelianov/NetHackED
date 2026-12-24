//! The wand of digging of a hero inside an engulfer (dig.c `zap_dig`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{digests, is_whirly, unique_corpstat};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

use super::engulfer_stomach;

impl SimulationWorld {
    /// The wand of digging of a swallowed hero: the engulfer's wall
    /// pierced, all but its last hit point (half of a unique one's)
    /// lost, and the hero out.
    // not modelled: zap_dig outside an engulfer, with the shop's add_damage and
    // pay_for_damage and the watch's watch_dig (M7)
    // not modelled: conjoined_pits, dighole, adj_pit_checks, fillholetyp, pit_flow and
    // rnd_treefruit_at of the zap that is not inside an engulfer (M7)
    // C: part of `zap_dig` (dig.c)
    pub(crate) fn zap_dig_engulfed(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let Some(ptr) = self.mdat(mtmp) else {
            return;
        };
        let (whirly, digest, unique) = (is_whirly(ptr), digests(ptr), unique_corpstat(ptr));
        let inside = engulfer_stomach(ptr);
        if whirly {
            return;
        }
        if digest {
            let view = self.monster_view(mtmp);
            say(
                events,
                &Messages::pierce_engulfer_wall(&view, inside, self.locale),
            );
        }
        let mon = &mut self.arena.actors[mtmp];
        mon.hp = if unique { mon.hp.div_ceil(2) } else { 1 }; // almost dead
        self.expels(mtmp, None, !digest, events);
    }
}
