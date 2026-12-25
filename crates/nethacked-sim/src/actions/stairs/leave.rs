//! The hero leaves a level (C do.c `goto_level`): what she lets go of, and the levels she cannot
//! come back to.

use super::goto::Left;
use crate::events::GameEvent;
use crate::sight::UTrapType;
use crate::teleport::goto::branch_of;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The level she is on is left: what falls with her, the room, what held
    /// her.
    // C: do.c goto_level
    pub(super) fn leave_level(
        &mut self,
        left: &Left,
        depth: usize,
        falling: bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.marks.polearm_hitmon = None;
        if left.newdungeon && self.at_level(self.dungeon.topology.qstart_level) {
            self.quest_done(events);
        }
        // tethered movement makes level change while trapped feasible
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
            self.buried_ball_to_punishment(events); // before the old level is saved
        }
        // a box on the floor stays behind, one that is carried goes along
        self.maybe_reset_pick(None);
        self.reset_trapset(); // even if to-be-armed trap obj is accompanying hero
        self.move_ctx.travelcc = (0, 0); // travel destination cache
        let here = self.hero_coord();
        if falling {
            // assuming this is only trap door or hole
            self.impact_drop(None, here, depth as i16, events);
        }
        // C's `newsym` has drawn all that changed on her last turn here (the trap she found, what
        // fell with her): the map that `savelev` writes and `recalc_mapseen` reads
        self.update_memory();
        let lines = self.check_special_room(true, here, here);
        events.extend(lines); // probably was a trap door
        self.unplacebc(events);
        self.reset_utrap(false, events); // needed in level_tele
        self.fill_pit(here, events);
        self.set_ustuck(None); // clear u.ustuck and u.uswallow
        self.set_uinwater(false, events);
        self.plight.uundetected = false; // not hidden, even if means are available
    }

    /// Into the endgame there is no way back: `goto_level` drops every level made so far, the
    /// overview's records of them, and what was on its way to them.
    // C: do.c goto_level
    pub(super) fn discard_levels(&mut self) {
        for l_idx in (1..=self.maxledgerno()).rev() {
            let branch = branch_of(self.ledger_to_dnum(l_idx));
            let key = (branch, self.ledger_to_dlev(l_idx) as usize);
            self.stored_levels.retain(|(k, _)| *k != key);
            self.stored_worms.retain(|(k, _)| *k != key);
        }
        self.reconcile_object_timers(); // those of the levels gone
        self.discard_migrations();
    }
}
