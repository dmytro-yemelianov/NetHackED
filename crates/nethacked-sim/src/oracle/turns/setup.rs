//! The world of [`super::replay_turns`] before the first command and after a command of
//! the driver.

use nethacked_data::MonsterSpeciesId;

use nethacked_core::NORMAL_SPEED;

use super::super::{Trace, TraceEvent};
use super::Draw;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::world::SimulationWorld;

/// The world where C's hero has looked round (its `vision_recalc` before the
/// first command): what she sees then stays until the next one.
pub(super) fn looked(world: &SimulationWorld) -> SimulationWorld {
    let mut w = world.clone();
    w.vision = w.view_from_here();
    w
}

/// No line of a trace names `go.oldcap`: `polymon` has told a
/// hero in another form of her load.
// C: polyself.c polymon, its encumber_msg
pub(super) fn told_of_her_load(w: &mut SimulationWorld) {
    if w.hero.upolyd() {
        w.progress.last_reported_encumbrance = w.hero_encumbrance();
    }
}

/// Whether the log ends at the "Die?" of debug mode: nothing of C's
/// `really_done` is in it.
// C: end.c done
pub(super) fn ends_at_die(t: &Trace) -> bool {
    matches!(t.events.last(), Some(TraceEvent::Ask(q)) if q == "Die?")
}

/// The world after a command of the driver. After `alone` only the angels stay: C tells the
/// monsters it took away only after the next command (scripts/oracle/oraclestate.h), and the
/// same for the egg's time that `set hatch` gives.
pub(super) fn set_up(exp: &SimulationWorld, group: &[String], draws: Vec<Draw>) -> SimulationWorld {
    let mut w = looked(exp);
    if group.iter().any(|g| g == "alone") {
        w.attach_soft_tape(draws);
        let angel = w.species_index(MonsterSpeciesId::ANGEL);
        for mon in w.fmon() {
            if w.monsndx(mon) != angel {
                w.mongone(mon, &mut Vec::new());
            }
        }
        w.dmonsfree();
    }
    for line in group.iter().filter_map(|g| g.strip_prefix("set hatch ")) {
        set_hatch(&mut w, line);
    }
    w
}

/// `set hatch L N`: the egg in slot L hatches in N turns.
// C: scripts/oracle/oraclestate.h, of timeout.c start_timer
fn set_hatch(w: &mut SimulationWorld, line: &str) {
    let Some((letter, turns)) = line.split_once(' ') else {
        return;
    };
    let egg = (w.invent().into_iter()).find(|&id| w.inv_letter(id).to_string() == letter);
    let (Some(egg), Ok(turns)) = (egg, turns.parse::<u64>()) else {
        return;
    };
    let target = ObjectTimerTarget::Active(egg);
    w.stop_object_timer(target, ObjectTimerKind::HatchEgg);
    let due = Some(w.scheduler.turn + turns);
    let _ = w.start_object_timer_at(target, ObjectTimerKind::HatchEgg, due);
}

/// A script put her in a form without speed, whose `umovement` is 0 before
/// the command: a game never asks one for a command, and the engine tells
/// the time it took by what it leaves.
pub(super) fn energy_without_speed(actual: &mut SimulationWorld) {
    if actual.scheduler.hero_speed == 0 && actual.scheduler.hero_energy == 0 {
        actual.scheduler.hero_energy = NORMAL_SPEED;
    }
}
