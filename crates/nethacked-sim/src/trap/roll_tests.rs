//! What is launched and rolls, against C trap.c. The draws are the tape's.
//! `flooreffects` (W1) takes nothing on the dry floor of these ways.

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::Rect;
use nethacked_types::{Coord, DoorState, Tile, TrapType, TrapVl};

use super::launch::{LAUNCH_KNOWN, LAUNCH_UNSEEN, ROLL};
use super::tests::{monster, said, tape, world};
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

pub(super) fn c(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// One lit room without walls as large as the map, the hero at 20,10.
pub(super) fn hall() -> SimulationWorld {
    let (mut w, _) = world();
    for (x, y) in (1..80).flat_map(|x| (0..21).map(move |y| (x, y))) {
        w.level.set_tile(c(x, y), Tile::Room);
    }
    w.level.rooms.truncate(1);
    w.level.rooms[0].rect = Rect {
        x1: 0,
        y1: 0,
        x2: 79,
        y2: 20,
    };
    (w.level.rooms[0].irregular, w.level.rooms[0].nsubrooms) = (false, 0);
    w.level.lit = None; // the room is lit
    let floor: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    floor.into_iter().for_each(|id| w.dealloc_obj(id));
    w.arena.actors[w.player_id].coord = c(20, 10);
    w
}

pub(super) fn lay(w: &mut SimulationWorld, otyp: K, at: Coord) -> ItemId {
    let id = w.mksobj(otyp, false, false);
    w.place_object(id, at);
    id
}

/// What `launch_obj` returns and says, with exactly these draws.
fn launch(
    w: &mut SimulationWorld,
    (otyp, from, to, style): (K, Coord, Coord, i32),
    draws: &[(&str, i64, i64)],
) -> (i32, Vec<String>) {
    tape(w, draws);
    let mut events = Vec::new();
    let ret = w.launch_obj(i32::from(otyp.0), from, to, style, &mut events);
    assert_eq!(w.tape_left(), 0, "{events:?}");
    assert!(!w.launch_in_progress());
    (ret, said(&events).into_iter().map(String::from).collect())
}

// C: trap.c:3322-3335 launch_obj
#[test]
fn a_boulder_that_starts_to_roll_is_seen_or_heard() {
    let unseen = ROLL | LAUNCH_UNSEEN;
    for (blind, hallu, y, line) in [
        (0, 0, 14, "You see a boulder start to roll."),
        (50, 0, 14, "You hear rumbling nearby."),
        (50, 0, 15, "You hear rumbling in the distance."),
        (50, 50, 14, "You hear someone bowling."),
    ] {
        let mut w = hall();
        w.hero.afflictions.transient.blinded = blind;
        w.hero.afflictions.transient.hallucinating = hallu;
        let boulder = lay(&mut w, K::BOULDER, c(20, y));
        w.carry.digging.pos = Some(c(20, y));
        let way = (K::BOULDER, c(20, y), c(24, y), unseen);
        assert_eq!(launch(&mut w, way, &[]), (1, vec![line.to_string()]));
        assert_eq!(w.arena.items_at_floor(c(24, y)), [boulder]);
        assert_eq!(w.carry.digging.pos, None); // the dig effort is lost
    }
}

// C: trap.c:3283-3301 launch_obj: the other end is tried for a boulder only
#[test]
fn a_boulder_rolls_back_and_one_of_a_stack_flies() {
    let mut w = hall();
    let (west, east) = (c(20, 14), c(24, 14));
    let boulder = lay(&mut w, K::BOULDER, east);
    let way = (K::BOULDER, west, east, ROLL);
    assert_eq!(launch(&mut w, way, &[]), (1, vec![]));
    assert_eq!(w.arena.items_at_floor(west), [boulder]);

    let mut w = hall();
    let darts = lay(&mut w, K::DART, west);
    w.arena.items[darts].quantity = 3;
    assert_eq!(launch(&mut w, (K::DART, east, west, 0), &[]), (0, vec![]));
    let way = (K::DART, west, east, 0);
    assert_eq!(launch(&mut w, way, &[("rnd", 2, 1)]), (1, vec![]));
    assert_eq!(w.arena.items[darts].quantity, 2);
    let landed = w.arena.items_at_floor(east);
    assert_eq!(w.arena.items[landed[0]].quantity, 1);
}

// C: trap.c:3385-3391 launch_obj: at the edge of the map it lies down
#[test]
fn a_boulder_does_not_roll_off_the_map() {
    let mut w = hall();
    let boulder = lay(&mut w, K::BOULDER, c(5, 1));
    let way = (K::BOULDER, c(5, 1), c(1, 0), ROLL);
    assert_eq!(launch(&mut w, way, &[]).0, 1);
    assert_eq!(w.arena.items_at_floor(c(4, 0)), [boulder]);
}

// C: trap.c:3395-3413 launch_obj
#[test]
fn a_giant_takes_the_boulder_two_times_in_three() {
    let mut w = hall();
    let giant = monster(&mut w, M::STONE_GIANT, c(20, 13));
    let boulder = lay(&mut w, K::BOULDER, c(18, 13));
    let way = (K::BOULDER, c(18, 13), c(24, 13), ROLL | LAUNCH_KNOWN);
    let line = "The stone giant snatches the boulder.".to_string();
    assert_eq!(launch(&mut w, way, &[("rn2", 3, 1)]), (2, vec![line]));
    assert_eq!(w.minvent(giant), [boulder]);
    assert!(!w.arena.items[boulder].trapped);
}

// C: mthrowu.c:461 ohitmon: only a boulder she let loose herself is hers
#[test]
fn a_boulder_kills_for_the_hero_who_knew_the_trap() {
    for (known, killed) in [(0, false), (LAUNCH_KNOWN, true)] {
        let mut w = hall();
        let newt = monster(&mut w, M::NEWT, c(20, 13));
        w.arena.actors[newt].hp = 1;
        lay(&mut w, K::BOULDER, c(18, 13));
        let xp = w.progress.urexp;
        let (from, to, style) = (c(18, 13), c(24, 13), ROLL | known);
        let boulder = i32::from(K::BOULDER.0);
        for _ in 0..20 {
            // it may miss her; roll it again
            w.launch_obj(boulder, from, to, style, &mut Vec::new());
        }
        assert!(w.dead_monster(newt));
        assert_eq!(w.progress.urexp > xp, killed, "{known}");
    }
}

// C: trap.c:3414-3424 launch_obj, end.c:1203 really_done
#[test]
fn a_boulder_hits_the_hero_and_goes_on_unless_she_dies() {
    let way = (K::BOULDER, c(18, 10), c(24, 10), ROLL);
    let draws = [("rnd", 20, 7), ("rnd", 20, 10)];
    let mut w = hall();
    w.arena.actors[w.player_id].hp = 90;
    w.moveloop.multi = 3;
    lay(&mut w, K::BOULDER, c(18, 10));
    let exercise = ("rn2", 2, 0);
    let (ret, lines) = launch(&mut w, way, &[draws[0], draws[1], exercise]);
    assert_eq!((ret, lines[0].as_str()), (1, "You are hit by a boulder!"));
    let hp = w.arena.actors[w.player_id].hp;
    assert_eq!((hp, w.moveloop.multi), (83, 0));

    let mut w = hall();
    w.arena.actors[w.player_id].hp = 1;
    let boulder = lay(&mut w, K::BOULDER, c(18, 10));
    let otyp = i32::from(K::BOULDER.0);
    let mut start = None;
    while w.ending.game.is_none() {
        start = w.get_obj_location(boulder); // it rolls to and fro
        w.launch_obj(otyp, c(18, 10), c(24, 10), ROLL, &mut Vec::new());
    }
    // where a bones file wants it
    assert!(start.is_some() && w.get_obj_location(boulder) == start);
}

// C: end.c:1201 really_done: only who dies leaves bones
#[test]
fn who_quits_leaves_the_boulder_in_the_air() {
    for (how, placed) in [(EndHow::Drowning, true), (EndHow::Quit, false)] {
        let mut w = hall();
        let item = w.mksobj(K::BOULDER, false, false);
        w.arena.items[item].trapped = true;
        let at = c(18, 10);
        w.carry.launchplace = Some(crate::carry_over::LaunchPlace { item, at });
        w.end_game(how, Killer::bare("a test"));
        assert_eq!(w.arena.items_at_floor(at) == [item], placed);
        assert_eq!(w.arena.items[item].trapped, !placed);
    }
}

// C: trap.c:3509-3533 launch_obj
#[test]
fn a_boulder_sets_another_in_motion() {
    let (from, to) = (c(18, 13), c(22, 13));
    let way = (K::BOULDER, from, to, ROLL | LAUNCH_KNOWN);
    for (blind, at, how) in [
        (0, 20, " as one boulder sets another in motion"),
        (0, 22, " as one boulder hits another"),
        (50, 20, ""),
    ] {
        let mut w = hall();
        w.hero.afflictions.transient.blinded = blind;
        let first = lay(&mut w, K::BOULDER, from);
        let other = lay(&mut w, K::BOULDER, c(at, 13));
        let line = format!("You hear a loud crash{how}!");
        assert_eq!(launch(&mut w, way, &[]), (1, vec![line]));
        assert!(w.arena.items_at_floor(c(at, 13)).contains(&first));
        assert_eq!(w.arena.items_at_floor(to)[0], other);
    }
}

// C: trap.c:3535-3565 launch_obj
#[test]
fn a_door_breaks_and_a_wall_or_a_tree_does_not() {
    let (from, to) = (c(18, 11), c(24, 11));
    let tree = Tile::Tree {
        looted: false,
        swarm: false,
    };
    for wall in [Tile::Stone, tree] {
        let mut w = hall();
        let door = Tile::Door {
            state: DoorState::Closed,
            trapped: false,
        };
        w.level.set_tile(c(20, 11), door);
        w.level.set_tile(c(22, 11), wall);
        let boulder = lay(&mut w, K::BOULDER, from);
        let lines = ["The boulder crashes through a door.", "Thump!"];
        let lines = lines.map(String::from).to_vec();
        let way = (K::BOULDER, from, to, ROLL);
        assert_eq!(launch(&mut w, way, &[]), (1, lines));
        let broken =
            |t: &Tile| matches!(t, Tile::Door { state, .. } if *state == DoorState::Broken);
        assert!(broken(w.level.get_tile(c(20, 11))));
        assert_eq!(w.arena.items_at_floor(c(21, 11)), [boulder]);
    }
}

// C: trap.c:3433-3467 launch_obj: a mine holds 3 times in 10, and a level
// teleporter 1 in 5 picks this very level
#[test]
fn a_boulder_may_roll_over_a_mine_and_a_level_teleporter() {
    for (trap, draw) in [
        (TrapType::Landmine, ("rn2", 10, 2)),
        (TrapType::LevelTeleport, ("rn2", 5, 0)),
    ] {
        let mut w = hall();
        let boulder = lay(&mut w, K::BOULDER, c(18, 13));
        w.maketrap(c(20, 13), trap, &mut Vec::new());
        let way = (K::BOULDER, c(18, 13), c(22, 13), ROLL);
        assert_eq!(launch(&mut w, way, &[draw]), (1, vec![]));
        assert_eq!(w.arena.items_at_floor(c(22, 13)), [boulder]);
        assert_eq!(w.trap_at(c(20, 13)), Some(trap));
    }
}

/// A rolling boulder trap at 40,10: its two ends, and whether a boulder lies
/// at the first.
fn rolling(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) -> (Coord, Coord, bool) {
    tape(w, draws);
    let trap = c(40, 10);
    assert!(w.maketrap(trap, TrapType::RollingBoulder, &mut Vec::new()));
    assert_eq!(w.tape_left(), 0);
    let t = &w.level.traps[&trap];
    let (launch, TrapVl::Launch2(launch2)) = (t.launch.unwrap(), t.vl) else {
        panic!("{t:?}")
    };
    (launch, launch2, w.sobj_at(K::BOULDER, launch))
}

// C: trap.c:3597-3700 find_random_launch_coord, mkroll_launch; 3702 isclearpath
#[test]
fn a_boulder_waits_where_both_ways_are_clear() {
    let (four, west, id) = (("rn2", 5, 0), ("rn2", 8, 0), ("rnd", 2, 1));
    let mut w = hall();
    let ends = (c(36, 10), c(44, 10), true);
    assert_eq!(rolling(&mut w, &[four, west, id]), ends);
    // no boulder on water, none behind a pit on either side
    for (at, pit) in [(36, false), (38, true), (42, true)] {
        let mut w = hall();
        match pit {
            true => assert!(w.maketrap(c(at, 10), TrapType::Pit, &mut Vec::new())),
            false => w.level.set_tile(c(at, 10), Tile::Pool),
        }
        let ends = (c(36, 6), c(44, 14), true); // the next way
        assert_eq!(rolling(&mut w, &[four, west, id]), ends, "{at}");
    }
    // three squares on each side: a shorter way, after all eight
    let mut w = hall();
    for (x, y) in (30..=50).flat_map(|x| (1..=20).map(move |y| (x, y))) {
        if x == 36 || x == 44 || y != 10 {
            w.level.set_tile(c(x, y), Tile::Stone);
        }
    }
    let ends = (c(37, 10), c(43, 10), true);
    assert_eq!(rolling(&mut w, &[four, west, id]), ends);
    // no way at all: the trap has no boulder
    let mut w = hall();
    w.level.set_tile(c(39, 10), Tile::Stone);
    for (x, y) in (39..=41).flat_map(|x| (9..=11).map(move |y| (x, y))) {
        if (x, y) != (40, 10) {
            w.level.set_tile(c(x, y), Tile::Stone);
        }
    }
    let ends = (c(40, 10), c(40, 10), false);
    assert_eq!(rolling(&mut w, &[four, west]), ends);
}

// C: trap.c:7039 sokoban_guilt, 7059 maybe_finish_sokoban; zap.c:5555
// fracture_rock
#[test]
fn the_rules_of_sokoban_end_with_its_last_pit() {
    let mut w = hall();
    w.level.flags.sokoban_rules = true;
    let events = &mut Vec::new();
    assert!(w.maketrap(c(30, 10), TrapType::Hole, events));
    assert!(w.maketrap(c(31, 10), TrapType::Pit, events));
    assert!(w.maketrap(c(32, 10), TrapType::Pit, events));
    w.level.traps.get_mut(&c(32, 10)).unwrap().madeby_u = true;
    let luck = |w: &mut SimulationWorld, monsters: bool| {
        let before = w.player_luck;
        w.attack.mon_moving = monsters;
        let boulder = lay(w, K::BOULDER, c(10, 10));
        w.fracture_rock(boulder, &mut Vec::new());
        w.player_luck - before
    };
    assert_eq!((luck(&mut w, true), luck(&mut w, false)), (0, -1));
    w.deltrap(c(30, 10), &mut Vec::new());
    assert_eq!(luck(&mut w, false), -1);
    w.deltrap(c(31, 10), &mut Vec::new());
    assert_eq!(luck(&mut w, false), 0); // her own pit does not count

    // a new pit does not bring the rules back
    w.maketrap(c(31, 10), TrapType::Pit, &mut Vec::new());
    assert_eq!(luck(&mut w, false), 0);

    // a trap has no boulder there
    w.level.flags.sokoban_rules = true;
    assert_eq!(rolling(&mut w, &[]), (c(40, 10), c(40, 10), false));
}

/// The way a launched object is drawn: every square the hero sees, from where it lay to where
/// it lies, before what it did on the way; nothing of it for a blind hero.
// C: trap.c launch_obj (tmp_at)
#[test]
fn a_rolling_boulder_is_drawn_on_its_way() {
    let drawn = |blind| {
        let mut w = hall();
        w.vision_recalc();
        w.hero.afflictions.transient.blinded = blind;
        lay(&mut w, K::BOULDER, c(18, 12));
        w.vision_recalc();
        let mut events = Vec::new();
        let way = (i32::from(K::BOULDER.0), c(18, 12), c(22, 12));
        w.launch_obj(way.0, way.1, way.2, ROLL, &mut events);
        let flights = events.into_iter().filter_map(|e| match e {
            GameEvent::FlightDrawn { object, squares } => {
                assert_eq!(object.seen().map(|o| o.name.as_str()), Some("boulder"));
                Some(squares)
            }
            _ => None,
        });
        flights.collect::<Vec<_>>()
    };
    assert_eq!(drawn(0), [(18..=22).map(|x| c(x, 12)).collect::<Vec<_>>()]);
    assert_eq!(drawn(50), Vec::<Vec<Coord>>::new());
}
