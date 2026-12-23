//! R1: the hero's runs, rushes and travel (hack.c `domove`, `lookaround`, `findtravelpath`,
//! `end_running`; cmd.c `set_move_cmd`, `do_run`, `do_rush`, `dotravel`, `dotravel_target`).

use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::{ActionAst, GameEvent, RunMode, SimulationWorld};
use nethacked_types::{Direction, DoorState, Tile};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, room};

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// The run is over when the command ends: no count and no run left.
fn run_over(w: &SimulationWorld) -> bool {
    w.moveloop.multi == 0 && !w.move_ctx.mv
}

/// C's runs of run-rooms.lua with no monster in the way replay to their end, every draw,
/// square and message: `G` past the fork into room B and back, a `g` rush that stops before
/// the fork, `G` down its branch to the dagger, shifted runs (run-fork, GR14-30); `g`
/// (run-smallg); `_` and its picks (run-travel).
#[test]
fn the_runs_and_travels_of_c_replay_to_their_end() {
    for (name, commands) in [("run-fork", 19), ("run-smallg", 8), ("run-travel", 22)] {
        let r = replay_turns(&oracle::load(name));
        assert!(
            r.difference.is_none() && r.stopped.is_none(),
            "{name}: {}",
            r.summary()
        );
        assert_eq!((r.played, r.agreed), (commands, commands), "{name}");
    }
}

/// C hack.c domove_core: a shifted run (`context.run` 1) stops on a doorway.
#[test]
fn a_shifted_run_stops_on_a_doorway() {
    let mut w = room();
    let door = Tile::Door {
        state: DoorState::NoDoor,
        trapped: false,
    };
    w.level.set_tile(at(25, 10), door);
    w.step_player_action(ActionAst::Run(Direction::East, RunMode::Shift));
    assert_eq!(w.hero_coord(), at(25, 10));
    assert!(run_over(&w));
}

/// C test_move: a `G` run in an empty lit room goes on to its wall of rock, where the step
/// fails (`nomul(0)`).
#[test]
fn a_run_goes_to_the_end_of_the_room() {
    let mut w = room();
    let turn = w.scheduler.turn;
    w.step_player_action(ActionAst::Run(Direction::East, RunMode::Run));
    assert_eq!(w.hero_coord(), at(30, 10));
    assert!(run_over(&w));
    assert!(w.scheduler.turn > turn);
}

/// C cmd.c dotravel and dotravel_target: "Where do you want to travel to?" (none after the
/// `m` prefix) and the walk there, which forgets the goal (hack.c findtravelpath), so
/// `#retravel` says "No travel destination set."; a goal under her is "You are already
/// here.".
#[test]
fn travel_goes_to_its_goal_and_then_forgets_it() {
    let mut w = room();
    w.moveloop.debug_mongen = true; // C iflags.debug_mongen: no monster comes
    let events = w.step_player_action(ActionAst::Travel(at(8, 6)));
    assert_eq!(lines(&events), ["Where do you want to travel to?"]);
    assert_eq!(w.hero_coord(), at(8, 6));
    assert!(run_over(&w));
    let events = w.step_player_action(ActionAst::Retravel);
    assert_eq!(lines(&events), ["No travel destination set."]);
    let events = w.step_menu_requested(ActionAst::Travel(at(8, 6)));
    assert_eq!(lines(&events), ["You are already here."]);
    let events = w.step_menu_requested(ActionAst::Travel(at(20, 10)));
    assert!(lines(&events).is_empty(), "{:?}", lines(&events));
    assert_eq!(w.hero_coord(), at(20, 10));
}
