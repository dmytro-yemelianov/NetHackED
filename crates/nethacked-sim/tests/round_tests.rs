//! M5a T2: the round of the monsters (C allmain.c `moveloop_core`, mon.c
//! `movemon`, `mcalcmove`, `mcalcdistress`).

#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, MSpeed};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_sim::oracle::Draw;
use nethacked_sim::{ActionAst, SimulationWorld};
use walk::{at, room, spawn};

fn draw(func: &str, arg: i64, result: i64) -> Draw {
    Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: String::new(),
    }
}

/// A monster far from the hero that does not move: asleep in a corner.
fn sleeper(w: &mut SimulationWorld, species: M) -> ActorId {
    let mon = spawn(w, species, at(5, 5));
    w.arena.actors[mon].mon.msleeping = true;
    mon
}

// C: allmain.c:204-250
#[test]
fn the_round_gives_moves_only_when_nobody_has_one() {
    let mut w = room();
    walk::put_hero(&mut w, at(25, 10));
    let jackal = spawn(&mut w, M::JACKAL, at(15, 10));
    w.arena.actors[jackal].movement = 24;
    let turn = w.scheduler.turn;
    w.step_player_action(ActionAst::Wait);
    // two moves of its own before the new turn, which gives it 12 again
    assert_eq!(w.scheduler.turn, turn + 1);
    assert_eq!(w.arena.actors[jackal].movement, 12);
    assert_eq!(
        w.arena.actors[jackal].coord.chebyshev_distance(at(15, 10)),
        2
    );
    // a hero with a move left: the monsters move once, no new turn
    let mut w = room();
    let newt = sleeper(&mut w, M::NEWT);
    w.arena.actors[newt].movement = 12;
    w.scheduler.hero_energy = 24;
    let turn = w.scheduler.turn;
    w.step_player_action(ActionAst::Wait);
    assert_eq!(w.scheduler.turn, turn);
    assert_eq!(w.arena.actors[newt].movement, 0);
}

// C: mon.c:1126-1168
#[test]
fn a_fast_monster_moves_twice_in_some_turns() {
    let mut w = room();
    // a soldier ant has speed 18: 12, and 12 more when rn2(12) < 6
    let ant = sleeper(&mut w, M::SOLDIER_ANT);
    for (roll, gain) in [(5, 24), (6, 12)] {
        w.attach_tape(vec![draw("rn2", 12, roll)]);
        assert_eq!(w.mcalcmove(ant, true), gain);
        assert_eq!(w.tape_left(), 0);
    }
    // without a new turn there is no draw
    w.attach_tape(Vec::new());
    assert_eq!(w.mcalcmove(ant, false), 18);
    // slow and fast have C's two formulas
    let newt = sleeper(&mut w, M::NEWT);
    for (mon, speed, slow, fast) in [(ant, 18, 10, 24), (newt, 6, 4, 8)] {
        w.arena.actors[mon].mon.mspeed = MSpeed::Slow;
        assert_eq!(w.mcalcmove(mon, false), slow, "{speed} slowed");
        w.arena.actors[mon].mon.mspeed = MSpeed::Fast;
        assert_eq!(w.mcalcmove(mon, false), fast, "{speed} hasted");
    }
    // a speed of 12 draws all the same
    let jackal = sleeper(&mut w, M::JACKAL);
    w.attach_tape(vec![draw("rn2", 12, 0)]);
    assert_eq!(w.mcalcmove(jackal, true), 12);
    assert_eq!(w.tape_left(), 0);
}

// C: mon.c:1180-1209, monmove.c:307-320
#[test]
fn what_runs_down_once_a_turn() {
    let mut w = room();
    let newt = sleeper(&mut w, M::NEWT);
    let m = &mut w.arena.actors[newt];
    (m.mon.mblinded, m.mon.mcansee) = (1, false);
    (m.mon.mfrozen, m.mon.mcanmove) = (2, false);
    (m.mon.mfleetim, m.is_fleeing) = (1, true);
    m.mspec_used = 3;
    w.step_player_action(ActionAst::Wait);
    let m = &w.arena.actors[newt];
    assert!(m.mon.mcansee && !m.is_fleeing);
    assert_eq!((m.mon.mfrozen, m.mon.mcanmove), (1, false));
    assert_eq!(m.mspec_used, 2);
}
