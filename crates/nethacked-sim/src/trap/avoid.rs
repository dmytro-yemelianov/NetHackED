//! The hero is asked before she walks into a gas cloud she sees or a trap she
//! knows (C hack.c `avoid_trap_andor_region`), card T2.

use nethacked_i18n::Messages;
use nethacked_types::{Coord, TrapType};

use super::immune::TrapImmune;
use crate::events::GameEvent;
use crate::memory::ttypname;
use crate::question::{PendingQuestion, TrapQuestion, TrapStage};
use crate::run::UDir;
use crate::travel::TEST_MOVE;
use crate::world::SimulationWorld;

/// C `TRAPNUM` (trap.h:93): the types on the map, the trapped door, the
/// trapped chest and `NO_TRAP`.
const TRAPNUM: u32 = TrapType::ALL.len() as u32 + 3;

impl SimulationWorld {
    /// C `avoid_trap_andor_region(x, y)`: whether the step onto `at` waits for
    /// the player's word. C asks inside and returns TRUE for a no; here the
    /// question is pending and [`Self::answer_trap`] goes on with the step.
    /// `asked_of_region`: she has said yes to the cloud and is asked of the
    /// trap only.
    // not modelled: the option `paranoid_confirmation`: `trap` is on and
    // `Confirm`, which wants a whole "yes", off, as C's default (M8)
    // C: hack.c avoid_trap_andor_region
    pub(crate) fn avoid_trap_andor_region(
        &mut self,
        at: Coord,
        asked_of_region: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let t = &self.hero.afflictions.transient;
        // skip if player used 'm' prefix or is moving recklessly
        if t.stunned != 0 || t.confused != 0 || (self.move_ctx.nopick && self.move_ctx.run == 0) {
            return false;
        }
        let asked = match asked_of_region {
            true => None,
            false => self
                .region_prompt(at, events)
                .map(|p| (p, TrapStage::Region)),
        };
        let asked = asked.or_else(|| self.trap_prompt(at, events).map(|p| (p, TrapStage::Trap)));
        let Some((prompt, stage)) = asked else {
            return false;
        };
        self.pending = Some(PendingQuestion::Trap(TrapQuestion {
            prompt,
            at,
            stage,
            last_str_turn: 0,
        }));
        true
    }

    /// Whether the step from her square onto `at` can be made (`test_move`
    /// with `TEST_MOVE`).
    fn step_is_viable(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let here = self.hero_coord();
        let way = UDir::between(here, at);
        self.test_move(here, (way.dx, way.dy), TEST_MOVE, events)
    }

    /// The question of a visible cloud at `at`. From one cloud into another
    /// she is asked only of the one that does damage when hers does not.
    // C: hack.c avoid_trap_andor_region
    fn region_prompt(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> Option<String> {
        if self.blind() || self.hallucination() {
            return None;
        }
        let newreg = self.visible_region_at(at)?;
        if let Some(oldreg) = self.visible_region_at(self.hero_coord()) {
            if self.reg_damg(newreg) <= 0 || self.reg_damg(oldreg) != 0 {
                return None;
            }
        }
        if !self.step_is_viable(at, events) {
            return None;
        }
        let verb = self.u_locomotion("step");
        let poison = self.reg_damg(newreg) > 0;
        Some(Messages::step_into_that_cloud(&verb, poison, self.locale))
    }

    /// The question of the trap she knows at `at`, unless it is clearly
    /// harmless to her. Hallucinating, she cannot tell what it is.
    // C: hack.c avoid_trap_andor_region
    fn trap_prompt(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> Option<String> {
        let trap = self.level.traps.get(&at).filter(|t| t.tseen)?;
        let kind = trap.trap_type;
        if !self.step_is_viable(at, events) {
            return None;
        }
        let immune = self.immune_to_trap(self.player_id, kind) == TrapImmune::Clearly;
        if immune && !self.hallucination() {
            return None;
        }
        let traptype = match self.hallucination() {
            true => self.rnd(TRAPNUM - 1) as i32,
            false => kind.ttyp(),
        };
        let into = self.into_vs_onto(traptype);
        let verb = self.u_locomotion("step");
        let name = ttypname(traptype);
        Some(Messages::really_step(&verb, into, name, self.locale))
    }
}
