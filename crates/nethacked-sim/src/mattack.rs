//! A monster's attacks (C mhitu.c `mattacku`, mhitm.c `mattackm`). X1 wrote the
//! seams; M5b fills them.

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mattacku(mon)` (mhitu.c:483): `mon` attacks the hero. True when the
    /// attacker is gone. Stub (M5b): today's attack code.
    // C: mhitu.c mattacku
    pub fn mattacku(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("mattacku");
        let (round, gone) = self.resolve_monster_attacks(mon, self.player_id);
        events.extend(round);
        gone
    }

    /// C `mattackm(attacker, defender)` (mhitm.c): one monster attacks
    /// another; the `M_ATTK_*` bits say what happened. Stub (M5b): today's
    /// attack code, its result read from the two records.
    // C: mhitm.c mattackm
    pub fn mattackm(
        &mut self,
        attacker: ActorId,
        defender: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("mattackm");
        let (round, _) = self.resolve_monster_attacks(attacker, defender);
        let landed = round
            .iter()
            .any(|e| matches!(e, GameEvent::AttackLanded { .. }));
        events.extend(round);
        let mut result = if landed { MAttk::HIT } else { MAttk::MISS };
        let dead = |id: ActorId| self.arena.actors.get(id).is_none_or(|m| m.is_dead);
        if dead(defender) {
            result = result | MAttk::DEF_DIED;
        }
        if dead(attacker) {
            result = result | MAttk::AGR_DIED;
        }
        result
    }
}
