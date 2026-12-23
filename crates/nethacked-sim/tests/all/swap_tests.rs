//! M5a T2: the hero walks into her pet or a peaceful monster (C uhitm.c
//! `do_attack`'s safe monster, hack.c `domove_swap_with_pet`).

#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::room::{rtype, Rect, Room, RoomType, ROOMOFFSET};
use nethacked_dungeon::SqRoom;
use nethacked_sim::oracle::Draw;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Coord, Direction, Tile, TrapType};
use walk::{at, drop_at, room, set_trap, spawn, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn draw(func: &str, arg: i64, result: i64) -> Draw {
    Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: String::new(),
    }
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// A tame monster of `species` at `c`.
fn pet(w: &mut SimulationWorld, species: M, c: Coord) -> ActorId {
    let mon = spawn(w, species, c);
    let m = &mut w.arena.actors[mon];
    (m.is_tame, m.tameness, m.is_peaceful) = (true, 10, true);
    mon
}

/// The hero steps `dir` with C's first draws, then the world's own.
fn step(w: &mut SimulationWorld, dir: Direction, first: &[Draw]) -> Vec<String> {
    w.attach_open_tape(first.to_vec());
    let events = w.step_player_action(ActionAst::Move(dir));
    lines(&events)
}

const EAST: Coord = Coord::new_unchecked(HERO.0 + 1, HERO.1);

// C: uhitm.c:474-502
#[test]
fn one_step_in_seven_stops_before_the_pet() {
    let mut w = room();
    let dog = pet(&mut w, M::LITTLE_DOG, EAST);
    let said = step(
        &mut w,
        Direction::East,
        &[draw("rn2", 7, 0), draw("rnd", 6, 4)],
    );
    assert_eq!(said[0], "You stop.  Your little dog is in the way!");
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
    assert!(w.arena.actors[dog].is_fleeing, "the pet flees rnd(6)");
    // a peaceful one is not made to flee
    let mut w = room();
    let gnome = spawn(&mut w, M::GNOME, EAST);
    w.arena.actors[gnome].is_peaceful = true;
    let said = step(&mut w, Direction::East, &[draw("rn2", 7, 0)]);
    assert!(said[0].ends_with("is in the way!"), "{said:?}");
    assert!(!w.arena.actors[gnome].is_fleeing);
    // the other six they swap
    let mut w = room();
    let dog = pet(&mut w, M::LITTLE_DOG, EAST);
    let said = step(&mut w, Direction::East, &[draw("rn2", 7, 3)]);
    assert_eq!(said[0], "You swap places with your little dog.");
    assert_eq!(w.hero_coord(), EAST);
    assert_eq!(w.arena.actors[dog].coord, at(HERO.0, HERO.1));
}

// C: uhitm.c:503-507
#[test]
fn a_sleeping_pet_does_not_move() {
    let mut w = room();
    let dog = pet(&mut w, M::LITTLE_DOG, EAST);
    w.arena.actors[dog].mon.msleeping = true;
    let said = step(&mut w, Direction::East, &[draw("rn2", 7, 3)]);
    assert_eq!(said[0], "The little dog doesn't seem to move!"); // Monnam
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
}

// C: hack.c:2121-2141
#[test]
fn a_big_pet_does_not_fit_through() {
    let mut w = room();
    let se = Coord::new_unchecked(HERO.0 + 1, HERO.1 + 1);
    w.level.set_tile(EAST, Tile::Stone);
    w.level.set_tile(at(HERO.0, HERO.1 + 1), Tile::Stone);
    let horse = pet(&mut w, M::HORSE, se);
    let said = step(&mut w, Direction::SouthEast, &[draw("rn2", 7, 3)]);
    assert_eq!(said[0], "You stop.  Your horse won't fit through.");
    assert_eq!(w.arena.actors[horse].coord, se);
    // a little dog does
    let mut w = room();
    w.level.set_tile(EAST, Tile::Stone);
    w.level.set_tile(at(HERO.0, HERO.1 + 1), Tile::Stone);
    pet(&mut w, M::LITTLE_DOG, se);
    let said = step(&mut w, Direction::SouthEast, &[draw("rn2", 7, 3)]);
    assert_eq!(said[0], "You swap places with your little dog.");
}

// C: hack.c:2121-2161
#[test]
fn the_refusals_come_in_c_order() {
    // a grid bug cannot go diagonally
    let mut w = room();
    let se = Coord::new_unchecked(HERO.0 + 1, HERO.1 + 1);
    pet(&mut w, M::GRID_BUG, se);
    let said = step(&mut w, Direction::SouthEast, &[draw("rn2", 7, 3)]);
    assert_eq!(said[0], "You stop.  Your grid bug can't move diagonally.");
    // a pet held by a web it cannot leave
    let mut w = room();
    set_trap(&mut w, EAST, TrapType::Web);
    let dog = pet(&mut w, M::LITTLE_DOG, EAST);
    w.arena.actors[dog].mon.mtrapped = true;
    let said = step(&mut w, Direction::East, &[draw("rn2", 7, 3)]);
    assert_eq!(
        said[0],
        "You stop.  Your little dog can't move out of a web."
    );
    // the hero's square has a trap: it does not want to swap
    let mut w = room();
    set_trap(&mut w, at(HERO.0, HERO.1), TrapType::Arrow);
    pet(&mut w, M::LITTLE_DOG, EAST);
    let said = step(&mut w, Direction::East, &[draw("rn2", 7, 3)]);
    assert_eq!(
        said[0],
        "You stop.  Your little dog doesn't want to swap places."
    );
}

/// GR24-8. After the swap `spoteffects(TRUE)`, as after any step: the trap under the pet springs for
/// her, she looks at what lies there (`pickup(1)`, with C's default `autopickup` off), and she
/// enters the room.
// C: hack.c:2980 domove_core
#[test]
fn the_square_of_the_pet_does_to_her_what_it_does_after_a_step() {
    let swap = |w: &mut SimulationWorld| {
        pet(w, M::LITTLE_DOG, EAST);
        let said = step(w, Direction::East, &[draw("rn2", 7, 3)]);
        assert_eq!(said[0], "You swap places with your little dog.");
        assert_eq!(w.hero_coord(), EAST);
        said.get(1).cloned().unwrap_or_default()
    };
    let mut w = room();
    set_trap(&mut w, EAST, TrapType::Arrow);
    let trap = swap(&mut w);
    let mut w = room();
    drop_at(&mut w, EAST, K::DAGGER);
    let look = swap(&mut w);
    let mut w = room();
    let mut zoo = Room::new(Rect::new(EAST.x, EAST.y, 1, 1), RoomType::Normal);
    (zoo.rtype, zoo.orig_rtype) = (rtype::ZOO, rtype::ZOO);
    w.level.rooms = vec![zoo];
    w.level.nroom = 1;
    let sq = SqRoom {
        roomno: ROOMOFFSET,
        ..Default::default()
    };
    w.level.sq.insert(EAST, sq);
    let then = [trap, look, swap(&mut w)];
    let as_c = [
        "An arrow shoots out at you!",
        "You see here a +0 dagger.",
        "Welcome to David's treasure zoo!",
    ];
    assert_eq!(then, as_c);
}

/// The swap C refuses ends without `spoteffects`, for `u.umoved` stays off.
// C: hack.c:2963 domove_core
#[test]
fn a_refused_swap_does_nothing_to_her_on_her_own_square() {
    let mut w = room();
    let here = at(HERO.0, HERO.1);
    set_trap(&mut w, here, TrapType::Arrow);
    drop_at(&mut w, here, K::DAGGER);
    pet(&mut w, M::LITTLE_DOG, EAST);
    let said = step(&mut w, Direction::East, &[draw("rn2", 7, 3)]);
    let refused = "You stop.  Your little dog doesn't want to swap places.";
    assert_eq!(said[0], refused);
    let more = |l: &String| l.contains("arrow") || l.contains("dagger");
    assert!(!said.iter().any(more), "{said:?}");
    assert_eq!(w.hero_coord(), here);
}
