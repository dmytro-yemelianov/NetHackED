//! E2: doors block diagonal moves at the command API, and the arena bots
//! never pick a move the rule refuses.
//!
//! C reference: `hack.c test_move` (diagonal into / out of an intact
//! doorway), `hack.c doorless_door`, `mon.c mfndpos`.

use nethacked_agent::arena::{
    AgentPolicy, PetTesterTacticalPolicy, SpeedrunPolicy, SurvivalPolicy,
};
use nethacked_agent::{AgentSession, Command};
use nethacked_arena::ActorId;
use nethacked_sim::{SimulationWorld, COLNO, ROWNO};
use nethacked_types::{Coord, Direction, DoorState, Tile};

const HERO: Coord = Coord::new_unchecked(40, 11);
const DOOR: Coord = Coord::new_unchecked(41, 10);
/// Diagonally past the door, seen from the hero.
const STAIRS: Coord = Coord::new_unchecked(42, 9);

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// Stone everywhere but a walled room (floor x 35..=47, y 6..=14) split by a
/// wall at x = 41 with an open door at `DOOR`; the hero at `HERO`, stairs
/// down at `STAIRS`, no other actor, item or trap.
fn door_room() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(5);
    let others: Vec<ActorId> = w
        .arena
        .actors
        .iter()
        .filter(|(_, a)| !a.is_player)
        .map(|(id, _)| id)
        .collect();
    for id in others {
        w.arena.destroy_actor(id);
    }
    w.arena.items = Default::default();
    w.level.traps.clear();
    for x in 0..COLNO {
        for y in 0..ROWNO {
            let wall = |h| Tile::Wall { horizontal: h };
            let tile = match (x, y) {
                (35..=47, 6..=14) if x == 41 => wall(false),
                (35..=47, 6..=14) => Tile::Room,
                (34..=48, 5 | 15) => wall(true),
                (34 | 48, 6..=14) => wall(false),
                _ => Tile::Stone,
            };
            w.level.set_tile(at(x, y), tile);
        }
    }
    w.level.set_tile(
        DOOR,
        Tile::Door {
            state: DoorState::Open,
            trapped: false,
        },
    );
    w.level.set_tile(STAIRS, Tile::Stairs { up: false });
    w.level.stairs_down = STAIRS;
    w.arena.actors.get_mut(w.player_id).unwrap().coord = HERO;
    w
}

fn hero(s: &AgentSession) -> Coord {
    let w = s.world();
    w.arena.actors.get(w.player_id).unwrap().coord
}

#[test]
fn move_into_an_open_door_diagonally_is_refused() {
    let mut s = AgentSession::new_with_world(door_room()).unwrap();
    let turn = s.get_observation().turn;
    s.command(Command::Move(Direction::NorthEast), &[]);
    assert_eq!(hero(&s), HERO, "C test_move refuses the diagonal");
    assert_eq!(
        s.get_observation().turn,
        turn,
        "a refused move passes no time"
    );
}

/// Runs `policy` until the hero stands on `STAIRS`; the turn it got there.
fn turns_to_stairs(policy: &mut dyn AgentPolicy) -> Option<u64> {
    let mut s = AgentSession::new_with_world(door_room()).unwrap();
    for _ in 0..20 {
        if hero(&s) == STAIRS {
            return Some(s.get_observation().turn);
        }
        let action = policy.decide_action(&s.get_observation(), s.world());
        s.step(action).unwrap();
    }
    (hero(&s) == STAIRS).then(|| s.get_observation().turn)
}

#[test]
fn arena_bot_never_picks_a_refused_diagonal() {
    let bots: [(&str, Box<dyn AgentPolicy>); 3] = [
        ("survival", Box::new(SurvivalPolicy::new())),
        ("speedrun", Box::new(SpeedrunPolicy::new())),
        ("pet tester", Box::new(PetTesterTacticalPolicy::new())),
    ];
    for (name, mut bot) in bots {
        let turn = turns_to_stairs(bot.as_mut());
        assert!(
            turn.is_some_and(|t| t <= 20),
            "{name}: did not reach the stairs within 20 turns"
        );
    }
}
