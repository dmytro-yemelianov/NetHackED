//! Card M2: caves, the Rogue level, drawbridges and worn engravings, replayed against C's
//! traces and on levels of their own.

use nethacked_sim::events::GameEvent;
use nethacked_sim::oracle::{replay_level_with, Draw, LevelMode, Reach};
use nethacked_sim::world::SimulationWorld;
use nethacked_types::{Coord, DbDir, DbUnder, DoorState, Tile, TrapType};

use super::levels_l4::assert_agrees;
use super::oracle_levels::{raws, trace};

/// An empty level of the row `row`, from {10, 5} on: `.` floor, `{` a fountain, `|` a wall.
fn level_of(row: &str) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(5);
    w.clear_level_structures();
    for (i, c) in row.chars().enumerate() {
        let tile = match c {
            '.' => Tile::Room,
            '{' => Tile::Fountain {
                looted: false,
                warned: false,
                blessed: false,
            },
            _ => Tile::VWALL,
        };
        w.level.set_tile(Coord::new_unchecked(10 + i, 5), tile);
    }
    w
}

/// C walks back over every square of a room, but fills those of one type from there: a
/// fountain in the way ends the row, and the bounds are of the walk and not of the squares.
// C: mkmap.c flood_fill_rm
#[test]
fn a_flood_of_an_irregular_room_gives_the_bounds_of_c() {
    for (row, start, filled, numbered) in [
        ("|.......|", 14, 7, "ddddddddd"),
        // the walk back ends left of the fountain, and the flood stops at it
        ("|....{..|", 17, 4, "ddddd    "),
        // the leftmost square is the fountain: nothing is filled
        ("|{......|", 17, 0, "         "),
    ] {
        let mut w = level_of(row);
        let found = w.flood_fill_rm(start, 5, 3, true, true);
        let right = if filled == 7 { 17 } else { start };
        assert_eq!(found.bounds(), (11, 5, right, 5), "{row}");
        assert_eq!(found.n_loc_filled, filled, "{row}");
        let numbers: String = (10..19)
            .map(|x| w.level.sq(Coord::new_unchecked(x, 5)))
            .map(|sq| if sq.roomno == 3 { 'd' } else { ' ' })
            .collect();
        assert_eq!(numbers, numbered, "{row}");
        let wall = w.level.sq(Coord::new_unchecked(10, 5));
        assert_eq!(wall.edge, filled > 0, "{row}");
    }
}

/// The files with a cave, a drawbridge or an irregular room, and the others that no list has.
#[test]
fn the_files_of_a_cave_a_bridge_or_an_irregular_room_draw_as_c() {
    for (name, least) in [
        ("Arc-fila", 3209),
        ("Arc-filb", 115),
        ("Bar-fila", 1417),
        ("Bar-filb", 1942),
        ("Cav-fila", 2101),
        ("Cav-filb", 2250),
        ("Hea-fila", 2193),
        ("Kni-fila", 1983),
        ("Kni-filb", 2173),
        ("Kni-loca", 2481),
        ("Kni-strt", 2043),
        ("Mon-fila", 621),
        ("Mon-filb", 186),
        ("Mon-goal", 1978),
        ("Pri-fila", 942),
        ("Pri-filb", 700),
        ("Pri-goal", 2219),
        ("Ran-fila", 2084),
        ("Ran-filb", 2100),
        ("Ran-strt", 3854),
        ("Rog-fila", 1620),
        ("Rog-filb", 703),
        ("Sam-fila", 1936),
        ("Tou-fila", 2399),
        ("Tou-filb", 1792),
        ("Val-fila", 1993),
        ("Val-filb", 2193),
        ("Val-goal", 2488),
        ("Val-loca", 2228),
        ("Val-strt", 590),
        ("Wiz-fila", 849),
        ("Wiz-filb", 194),
        ("asmodeus", 1684),
        ("baalz", 3207),
        ("bigrm-10", 3497),
        ("bigrm-11", 7029),
        ("bigrm-7-flip2", 3568),
        ("bigrm-7-flip3", 3782),
        ("castle", 11926),
        ("castle-flip2", 7218),
        ("fakewiz1", 3489),
        ("fakewiz2", 6822),
        ("hellfill", 4017),
        ("knox", 1719),
        ("medusa-1-flip1", 5293),
        ("medusa-1-flip2", 5215),
        ("minefill", 2485),
        ("minetn-2", 1322),
        ("minetn-3", 1159),
        ("minetn-4", 1610),
        ("minetn-6", 3477),
        ("minetn-7", 1302),
        ("orcus", 4710),
        ("soko1-1-flip1", 134),
        ("soko1-1-flip2", 276),
        ("soko1-1-flip3", 152),
        ("wizard1", 3190),
        ("wizard2", 2942),
        ("wizard3", 4001),
    ] {
        assert_agrees(name, least);
    }
}

/// `check_ransacked` is `makemaz`'s, before `load_special`: with it Orcish Town is C's.
// C: mkmaze.c check_ransacked, stolen_booty
#[test]
fn orcish_town_is_c_s_once_it_is_ransacked() {
    for name in [
        "minetn-1",
        "minetn-1-flip1",
        "minetn-1-flip2",
        "minetn-1-flip3",
    ] {
        let t = trace(&format!("splev-{name}"));
        for i in 0..t.levels.len() {
            let file = t.levels[i].mark("enter").expect("its entry").file.clone();
            let mut engine = |w: &mut SimulationWorld, events: &mut Vec<GameEvent>| {
                w.in_mklev = true;
                w.oinit();
                w.clear_level_structures();
                w.making_mut().ransacked = true;
                w.load_special(&file, events);
            };
            let r = replay_level_with(&t, i, LevelMode::Load, &raws(&t, i), &mut engine);
            assert_eq!(r.verdict(), Ok(Reach::Whole), "{name}: {:?}", r.diffs);
        }
    }
}

// C: dbridge.c create_drawbridge, get_wall_for_db
#[test]
fn a_drawbridge_has_its_portcullis_in_the_wall_beside_it() {
    let c = Coord::new_unchecked;
    for (dir, side, wall) in [
        (0, DbDir::North, c(20, 9)),
        (1, DbDir::South, c(20, 11)),
        (2, DbDir::East, c(21, 10)),
        (3, DbDir::West, c(19, 10)),
    ] {
        for (tile, under) in [(Tile::Moat, DbUnder::Moat), (Tile::Lava, DbUnder::Lava)] {
            for open in [false, true] {
                let mut w = SimulationWorld::new_with_seed(5);
                w.clear_level_structures();
                w.level.set_tile(c(20, 10), tile.clone());
                assert!(!w.create_drawbridge(20, 10, dir, open), "no wall for it");
                assert_eq!(w.level.get_tile(c(20, 10)), &tile);
                w.level.set_tile(wall, Tile::HWALL);
                assert!(w.create_drawbridge(20, 10, dir, open));
                let bridge = Tile::Drawbridge {
                    open,
                    dir: side,
                    under,
                };
                assert_eq!(w.level.get_tile(c(20, 10)), &bridge);
                let (state, trapped) = (DoorState::NoDoor, false);
                let gate = match open {
                    true => Tile::Door { state, trapped },
                    false => Tile::DrawbridgeWall,
                };
                assert_eq!(w.level.get_tile(wall), &gate);
                assert_eq!(w.level.sq(wall).horizontal, dir < 2);
                assert_eq!(w.level.sq(c(20, 10)).horizontal, dir >= 2);
                let (mut x, mut y) = (20, 10);
                w.get_wall_for_db(&mut x, &mut y);
                assert_eq!((x, y), (wall.x as i32, wall.y as i32));
                // vision.c does_block: the raised bridge leaves its moat in view
                assert!(!w.does_block(c(20, 10)));
                assert_eq!(w.does_block(wall), !open);
            }
        }
    }
}

// C: mkmap.c remove_rooms, remove_room
#[test]
fn a_map_laid_over_rooms_removes_those_it_covers() {
    let mut w = SimulationWorld::new_with_seed(5);
    w.clear_level_structures();
    for (i, x) in [5, 15, 25].into_iter().enumerate() {
        w.add_room((x, 5, x + 3, 8), true, 0, false);
        w.topologize(i);
    }
    let number = |w: &SimulationWorld, x| w.level.sq(Coord::new_unchecked(x, 6)).roomno;
    assert_eq!((number(&w, 5), number(&w, 25)), (3, 5));
    // the second and a part of the first: only the second goes
    w.remove_rooms(7, 1, 20, 12);
    assert_eq!((w.level.nroom, w.level.rooms.len()), (2, 2));
    assert_eq!((number(&w, 5), number(&w, 25)), (3, 4));
    // the last room goes without another in its place
    w.remove_rooms(24, 1, 30, 12);
    assert_eq!((w.level.nroom, number(&w, 5)), (1, 3));
}

// C: mklev.c traptype_roguelvl
#[test]
fn a_trap_of_the_rogue_level_is_one_of_seven() {
    let traps = [
        TrapType::BearTrap,
        TrapType::Arrow,
        TrapType::Dart,
        TrapType::TrapDoor,
        TrapType::Pit,
        TrapType::SleepingGas,
        TrapType::Rust,
    ];
    let mut w = SimulationWorld::new_with_seed(5);
    for (roll, trap) in traps.into_iter().enumerate() {
        w.attach_open_tape(vec![Draw {
            func: "rn2".into(),
            args: vec![7],
            result: roll as i64,
            site: "mklev.c".into(),
        }]);
        assert_eq!(w.traptype_roguelvl(), trap);
        assert_eq!(w.tape_left(), 0);
    }
}
