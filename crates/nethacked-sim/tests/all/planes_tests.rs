//! M6c W1: the Planes of Water, Air and Fire: the replays of their traces, and a saved bubble.

use nethacked_arena::DLevel;
use nethacked_sim::oracle::{self, replay_turns_from, world_from_trace};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{BranchId, Tile};

/// Puts the world on the plane of the trace, which the loader takes for a level of the main
/// dungeon.
fn on_its_plane(w: &mut SimulationWorld, plane: usize) {
    let level = |dlevel| DLevel { dnum: 7, dlevel };
    let top = &mut w.dungeon.topology;
    (top.astral_level, top.water_level) = (level(1), level(2));
    (top.fire_level, top.air_level, top.earth_level) = (level(3), level(4), level(5));
    w.current_branch = BranchId::ElementalPlanes;
    w.depth = plane;
    w.attack.made_amulet = true; // her Amulet, which no line of the trace tells
    w.lastinvnr = 2; // she was given a, b and c
    w.moveloop.debug_hunger = true; // the scenes run with hunger=off
}

fn replayed(name: &str, plane: usize, warned_on_arrival: bool) -> oracle::TurnReport {
    let t = oracle::load(name);
    replay_turns_from(&t, |w| {
        on_its_plane(w, plane);
        if warned_on_arrival {
            w.water.clog_msgmv = w.scheduler.turn; // C's static msgmv
        }
    })
}

// C: mkmaze.c movebubbles, fumaroles; do.c goto_level; timeout.c do_storms; hack.c air_turbulence
#[test]
fn the_traces_of_the_planes_agree() {
    for (name, plane, commands) in [
        ("pl-air", 4, 20),
        ("pl-fire", 3, 20),
        ("pl-water", 2, 20),
        ("pl-water-full", 2, 4),
        ("end-portal-air", 4, 2),
    ] {
        let r = replayed(name, plane, name == "pl-water-full");
        let done = (r.agreed, r.played, r.difference, r.stopped);
        assert_eq!(done, (commands, commands, None, None), "{name}");
    }
}

/// A monster without room takes the square of another: 17 are gone in the four turns of
/// the trace, and the first of them is told.
// C: mon.c elemental_clog
#[test]
fn a_full_plane_feels_besieged_once() {
    let r = replayed("pl-water-full", 2, false);
    let text = r.difference.expect("the line that C told on arrival").text;
    assert_eq!(
        (r.agreed, text.matches("You feel besieged.").count()),
        (0, 1),
        "{text}"
    );
}

/// The hero stays in her bubble, whatever way it goes, and no thing is lost; a game
/// saved between two moves goes on the same.
// C: mkmaze.c movebubbles, save_waterlevel, restore_waterlevel
#[test]
fn a_bubble_carries_the_hero_and_a_saved_one_goes_on() {
    let t = oracle::load("pl-water");
    let mut w = world_from_trace(&t);
    on_its_plane(&mut w, 2);
    let monsters: Vec<_> = w
        .arena
        .actors
        .keys()
        .filter(|&m| m != w.player_id)
        .collect();
    for m in monsters {
        w.arena.actors.remove(m);
    }
    let (from, things) = (w.level.bubbles.clone(), w.arena.items.len());
    for _ in 0..10 {
        w.step_player_action(ActionAst::Wait);
        assert_eq!(*w.level.get_tile(w.hero_coord()), Tile::Air);
    }
    assert_ne!(w.level.bubbles, from);
    assert_eq!(w.arena.items.len(), things);
    let saved = w.to_save_json().unwrap();
    let rules = (w.ruleset.clone(), w.ruleset_ref.clone());
    let mut again = SimulationWorld::from_save_json(&saved, rules.0, &rules.1).unwrap();
    w.step_player_action(ActionAst::Wait);
    again.step_player_action(ActionAst::Wait);
    assert_eq!(again.level.bubbles, w.level.bubbles);
    assert_eq!(again.hero_coord(), w.hero_coord());
}
