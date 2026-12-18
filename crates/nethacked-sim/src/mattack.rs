//! A monster's attacks (C mhitu.c `mattacku`, mhitm.c `mattackm`). X1 wrote the
//! seams; M5b fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use nethacked_arena::ActorId;
use nethacked_types::Attack;

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `mattacku(mon)` (mhitu.c:483): `mon` attacks the hero. True when the
    /// attacker is gone. Stub (M5b): today's attack code
    /// (`monster_turn.rs`), next to where it takes the hero to be.
    // C: mhitu.c mattacku
    pub fn mattacku(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("mattacku");
        self.todays_attack_on_hero(mon, events)
    }

    /// C `mattackm(attacker, defender)` (mhitm.c): one monster attacks
    /// another; the `M_ATTK_*` bits say what happened. Stub (M5b): today's
    /// attack code, its result read from the two records; at range it is a
    /// miss, as C's melee attacks are skipped there (mhitm.c:429) and its
    /// ranged ones (`thrwmm`, `breamm`, `spitmm`, `gazemm`) are M5b's.
    // C: mhitm.c mattackm
    pub fn mattackm(
        &mut self,
        attacker: ActorId,
        defender: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("mattackm");
        let (a, d) = (&self.arena.actors[attacker], &self.arena.actors[defender]);
        if a.coord.chebyshev_distance(d.coord) > 1 {
            return MAttk::MISS; // a pet's ranged attack (pet_ranged_attk)
        }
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

    /// C `gazemu(mon, mattk)` (mhitu.c): `mon` gazes at the hero; the
    /// `M_ATTK_*` bits say what happened. Stub (M5b): a miss.
    // C: mhitu.c gazemu
    pub fn gazemu(
        &mut self,
        _mon: ActorId,
        _mattk: &Attack,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("gazemu");
        MAttk::MISS
    }
}
