//! M7b K1: the wand of digging (C dig.c `zap_dig`): how far it goes on a
//! level of rooms and on one of mazes. The traces `zd-*` hold the rest.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/stacks.rs"]
mod stacks;

use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Direction, Locale, Tile, WallType};
use stacks::{act, carry, hero, index, HERE};

const WALL: Tile = Tile::Wall {
    typ: WallType::Vertical,
};

fn at(dx: usize) -> Coord {
    Coord::new_unchecked(HERE.x + dx, HERE.y)
}

/// The hero with walls 2, 4 and 6 squares east of her zaps `dir`.
fn zapped(w: &mut SimulationWorld, dir: Direction) -> Vec<String> {
    for dx in [2, 4, 6] {
        w.level.set_tile(at(dx), WALL);
    }
    let wand = carry(w, K::WAN_DIGGING, 1);
    w.arena.items[wand].enchantment = 4;
    let (item_index, expected_item) = (index(w, wand) as u32, Some(wand));
    act(
        w,
        ActionAst::ZapSelectedWand {
            item_index,
            expected_item,
            dir,
            energy: 6,
        },
    )
}

fn walls(w: &SimulationWorld) -> usize {
    let wall = |dx: &usize| w.level.get_tile(at(*dx)).is_wall();
    [2, 4, 6].iter().filter(|dx| wall(dx)).count()
}

#[test]
fn a_maze_loses_one_wall_and_a_level_of_rooms_two_at_least() {
    let mut w = hero();
    zapped(&mut w, Direction::East);
    assert!(walls(&w) <= 1, "8 squares or more, a wall counts for 3");
    let mut w = hero();
    w.level.flags.is_maze_lev = true;
    zapped(&mut w, Direction::East);
    assert_eq!(walls(&w), 2);
    assert_eq!(*w.level.get_tile(at(2)), Tile::Room);
}

#[test]
fn an_undiggable_wall_of_a_maze_glows() {
    let mut w = hero();
    w.set_locale(Locale::Uk);
    w.level.flags.is_maze_lev = true;
    w.level.sq.entry(at(2)).or_default().nondiggable = true;
    let said = zapped(&mut w, Direction::East);
    assert_eq!(said, ["Стіна спалахує й гасне."]);
    assert_eq!(walls(&w), 3);
}

#[test]
fn a_zap_at_the_ceiling_brings_a_rock_down() {
    let mut w = hero();
    let said = zapped(&mut w, Direction::Up);
    assert_eq!(
        said[..2],
        [
            "You loosen a rock from the ceiling.",
            "It falls on your head!"
        ]
    );
    let rock = w.arena.items_at_floor(HERE);
    assert_eq!(rock.len(), 1);
    assert_eq!(w.otyp(rock[0]), Some(K::ROCK));
}
