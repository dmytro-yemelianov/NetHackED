//! The revive timers of the corpses of a trace. A state line says that a
//! corpse is `timed`, not when its timer runs out: C's `start_corpse_timeout`
//! (mkobj.c:1418-1422) drew that when the corpse was made, before the trace
//! begins. The trace shows when the timer ran out: the creature rises
//! (`mrevived`) where its corpse lay, in a turn whose `moves` the hero's line
//! of the turn gives.

use std::collections::HashSet;

use nethacked_types::Coord;

use super::state::StateLine;
use super::{Trace, TraceEvent};
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::world::SimulationWorld;

/// A creature that rose during the trace: where, its species (C `mnum`) and
/// the turn its corpse's timer ran out in.
#[derive(Clone, Debug)]
pub(super) struct Rising {
    at: Coord,
    mnum: i64,
    moves: u64,
}

/// The risings of the trace: the monsters first seen after its first command
/// with `mrevived`, each in the turn of the next hero line with `moves`.
pub(super) fn risings(t: &Trace) -> Vec<Rising> {
    let (mut seen, mut out, mut open) = (HashSet::new(), Vec::new(), Vec::new());
    let mut played = false;
    for e in &t.events {
        let (tag, text) = match e {
            TraceEvent::Cmd(_) => {
                played = true;
                continue;
            }
            TraceEvent::State { tag, text } if tag == "mon" || tag == "hero" => (tag, text),
            _ => continue,
        };
        let Ok(line) = StateLine::parse(tag, text) else {
            continue;
        };
        if tag == "hero" {
            if let Ok(moves) = u64::try_from(line.int("moves")) {
                out.extend(open.drain(..).map(|r: Rising| Rising { moves, ..r }));
            }
            continue;
        }
        let first = line.words.first().is_some_and(|id| seen.insert(id.clone()));
        let at = Coord::new(line.int("x") as usize, line.int("y") as usize);
        if let (true, true, Some(at)) = (first && played, line.int("mrevived") == 1, at) {
            let mnum = line.int("mnum");
            open.push(Rising { at, mnum, moves: 0 });
        }
    }
    out
}

/// Each corpse of the floor that rises later in the trace gets its revive
/// timer (C `REVIVE_MON`), due in the turn it rose in.
pub(super) fn start_revive_timers(w: &mut SimulationWorld, risings: &[Rising]) {
    let now = w.scheduler.turn;
    for r in risings.iter().filter(|r| r.moves > now) {
        let corpse = w.arena.items_at_floor(r.at).into_iter().find(|id| {
            let species = w.corpsenm(*id).and_then(|m| w.ruleset.monsters[m].id);
            w.arena.items[*id].is_corpse() && species.is_some_and(|s| i64::from(s.0) == r.mnum)
        });
        let Some(id) = corpse else { continue };
        let target = ObjectTimerTarget::Active(id);
        let kind = ObjectTimerKind::ReviveMonster;
        let _ = w.start_object_timer_at(target, kind, Some(r.moves));
    }
}
