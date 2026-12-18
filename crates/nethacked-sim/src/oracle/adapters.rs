//! The calls of the twelve recorded functions as the engine has them now:
//! each parses the arguments of the trace line and calls the Rust function
//! (a stub for most). A card of wave 1 copies the one of its function.

use nethacked_types::Coord;

use super::calls::{CallArgs, CallOutcome, CallRet};
use crate::events::GameEvent;
use crate::mon_types::{DoorTools, MMove, MmFlags};
use crate::world::SimulationWorld;

/// The signature of a call a replay runs.
pub type CallFn = fn(&mut SimulationWorld, &CallArgs) -> CallOutcome;

fn mmove_code(m: MMove) -> i64 {
    match m {
        MMove::Nothing => 0,
        MMove::Moved => 1,
        MMove::Died => 2,
        MMove::Done => 3,
        MMove::NoMoves => 4,
    }
}

fn mmove_of(n: i64) -> MMove {
    match n {
        1 => MMove::Moved,
        2 => MMove::Died,
        3 => MMove::Done,
        4 => MMove::NoMoves,
        _ => MMove::Nothing,
    }
}

fn mon(a: &CallArgs) -> nethacked_arena::ActorId {
    a.mon.unwrap_or_else(|| {
        panic!(
            "{}: the monster of the call is not in the world",
            a.function
        )
    })
}

fn done(ret: CallRet, events: Vec<GameEvent>) -> CallOutcome {
    CallOutcome::new(ret, events)
}

fn mfndpos(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let squares = w.mfndpos(mon(a), a.int("flag") as u32);
    let mut out = done(CallRet::Int(squares.len() as i64), Vec::new());
    out.poss = Some(
        squares
            .iter()
            .map(|s| (s.at.x as i64, s.at.y as i64, s.info as i64))
            .collect(),
    );
    out
}

fn set_apparxy(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    w.set_apparxy(mon(a));
    done(CallRet::Void, Vec::new())
}

fn m_move(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut ev = Vec::new();
    let r = w.m_move(mon(a), a.flag("after"), &mut ev);
    done(CallRet::Int(mmove_code(r)), ev)
}

fn postmov(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut ev = Vec::new();
    let from = Coord::new_unchecked(a.int("omx") as usize, a.int("omy") as usize);
    let can = DoorTools {
        tunnel: a.flag("can_tunnel"),
        unlock: a.flag("can_unlock"),
        open: a.flag("can_open"),
    };
    let r = w.postmov(
        mon(a),
        from,
        mmove_of(a.int("mmoved")),
        a.int("seenflgs") as u8,
        can,
        &mut ev,
    );
    done(CallRet::Int(mmove_code(r)), ev)
}

fn dog_move(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut ev = Vec::new();
    let r = w.dog_move(mon(a), a.flag("after"), &mut ev);
    done(CallRet::Int(mmove_code(r)), ev)
}

fn m_dowear(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut ev = Vec::new();
    w.m_dowear(mon(a), a.flag("creation"), &mut ev);
    done(CallRet::Void, ev)
}

fn mon_wield_item(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut ev = Vec::new();
    let r = w.mon_wield_item(mon(a), &mut ev);
    done(CallRet::Int(r as i64), ev)
}

fn mpickstuff(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut ev = Vec::new();
    let r = w.mpickstuff(mon(a), &mut ev);
    done(CallRet::Int(r as i64), ev)
}

fn onscary(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let r = w.onscary(a.at(), mon(a));
    done(CallRet::Int(r as i64), Vec::new())
}

fn makemon(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut ev = Vec::new();
    let species = a.mndx(w, "ptr");
    let at = (a.int("x") != 0 || a.int("y") != 0).then(|| a.at());
    let r = w.makemon(species, at, MmFlags(a.int("mmflags") as u32), &mut ev);
    done(CallRet::Mon(r), ev)
}

fn newcham(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut ev = Vec::new();
    let to = a.mndx(w, "mdat");
    // the trace does not say svc.context.mon_moving
    let r = w.newcham(mon(a), to, a.int("ncflags") as u32, false, &mut ev);
    done(CallRet::Int(r as i64), ev)
}

/// The arriving monster waits in `migrating_mons` (the loader put it there,
/// its line says `offlevel=1`): it comes back into the arena and arrives.
fn mon_arrive(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let m_id = a.m_id.expect("the monster of mon_arrive");
    let at = w.migrating.iter().position(|m| m.actor.mon.m_id == m_id);
    let mm = w.migrating.remove(at.expect("the monster migrates"));
    let from = mm.mtrack2;
    let mon = w.put_back(mm);
    let mut ev = Vec::new();
    let when = crate::mtravel::Arrival::from_c(a.int("when"));
    w.mon_arrive_from(mon, when, Some(from), &mut ev);
    done(CallRet::Void, ev)
}

/// The call of the Rust function of C's `function`, as the engine has it now.
///
/// # Panics
///
/// Panics for a function that is not one of the twelve of `@calls`.
pub fn stub_call(function: &str) -> CallFn {
    match function {
        "mfndpos" => mfndpos,
        "set_apparxy" => set_apparxy,
        "m_move" => m_move,
        "postmov" => postmov,
        "dog_move" => dog_move,
        "m_dowear" => m_dowear,
        "mon_wield_item" => mon_wield_item,
        "mpickstuff" => mpickstuff,
        "onscary" => onscary,
        "makemon" => makemon,
        "newcham" => newcham,
        "mon_arrive" => mon_arrive,
        other => panic!("{other} is not a recorded call"),
    }
}
