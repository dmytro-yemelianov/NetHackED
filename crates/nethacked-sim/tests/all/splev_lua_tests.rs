//! Card G1: the glue between the interpreter and the world: how a level file is run, how its
//! arguments are read and which squares its coordinates mean. The files here are small ones of
//! the tests; the texts of the errors are C's.

use nethacked_dungeon::room::{Rect, Room, RoomType};
use nethacked_lua::{Lua, Value};
use nethacked_sim::splev::lua::args::*;
use nethacked_sim::splev::lua::coord::*;
use nethacked_sim::splev::lua::location::*;
use nethacked_sim::splev::lua::mapchr::*;
use nethacked_sim::splev::lua::LoadError;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

type State = Lua<SimulationWorld>;

/// A world whose level is blank stone.
fn blank() -> SimulationWorld {
    let mut world = SimulationWorld::new_with_seed(7);
    fill(&mut world, Tile::Stone);
    world
}

fn fill(world: &mut SimulationWorld, tile: Tile) {
    for (x, y) in (0..COLNO).flat_map(|x| (0..ROWNO).map(move |y| (x, y))) {
        world
            .level
            .set_tile(Coord::new_unchecked(x, y), tile.clone());
    }
}

/// Runs `text` as the level file `t.lua`.
fn load(world: &mut SimulationWorld, text: &str) -> Result<(), String> {
    let loaded = world.load_level_text("t.lua", Some(text), &mut Vec::new());
    loaded.map_err(|e| e.to_string())
}

/// The value of a Lua expression, and the state that holds it.
fn value(text: &str) -> (SimulationWorld, State, Vec<Value>) {
    let (mut world, mut lua) = (blank(), State::new());
    let text = format!("return {text}");
    let args = lua.exec(&mut world, "t.lua", text.as_bytes()).unwrap();
    (world, lua, args)
}

#[test]
fn a_file_without_calls_draws_the_shuffle_of_align_and_the_two_flips() {
    let (mut run, mut drawn) = (blank(), blank());
    load(&mut run, "local law = align[1]").unwrap();
    // nhlib.lua's shuffle, then flip_level_rnd: both ways are allowed unless a flag says no
    for n in [3, 2, 2, 2] {
        drawn.rn2(n);
    }
    assert_eq!(run.rn2(1_000_000), drawn.rn2(1_000_000));
}

#[test]
fn a_file_that_is_not_there_is_false_and_told() {
    let (mut world, mut events) = (blank(), Vec::new());
    assert!(!world.load_special("no-such.lua", &mut events));
    assert_eq!(events.len(), 1);
    let missing = world.load_level_text("no-such.lua", None, &mut events);
    assert!(matches!(missing, Err(LoadError::NoFile(name)) if name == "no-such.lua"));
}

#[test]
fn a_mistake_in_a_file_tells_its_line() {
    for (text, error) in [
        (
            "\n\nlocal x = nil + 1",
            "t.lua:3: attempt to perform arithmetic on a nil value",
        ),
        (
            "des.level_flags(\"hot\")\ndes.level_flags(\"hott\")",
            "Unknown level flag hott (line 2 t.lua)",
        ),
        ("des.level_flags()", "expected string params (line 1 t.lua)"),
        (
            "des.level_init({ style = \"mine\" })",
            "t.lua:1: bad argument #-1 to 'level_init' (invalid option 'mine')",
        ),
        (
            "des.level_init({ fg = \"?\" })",
            "Erroneous map char (line 1 t.lua)",
        ),
        (
            "des.level_init({ lit = 2 })",
            "Expected a boolean (line 1 t.lua)",
        ),
    ] {
        let mut world = blank();
        assert_eq!(load(&mut world, text), Err(format!("Lua error: {error}")));
        assert!(world.making.unwrap().coder.is_none());
    }
}

#[test]
fn a_coder_starts_the_level_and_each_flag_word_sets_its_flag() {
    let mut world = blank();
    world.level.flags.is_maze_lev = true;
    world.create_des_coder();
    assert!(!world.level.flags.is_maze_lev);
    assert!(world.level.flags.rndmongen && world.level.flags.deathdrops);
    assert_eq!(world.coder_mut().allow_flips, 3);

    let words = "NoTeleport hardfloor nommap shortsighted arboreal mazelevel shroud graveyard \
                 corrmaze sokoban cold nomongen nodeathdrops noautosearch fumaroles stormy";
    let words: Vec<String> = words.split_whitespace().map(|w| format!("{w:?}")).collect();
    load(&mut world, &format!("des.level_flags({})", words.join(","))).unwrap();
    assert!(world.level.no_teleport && world.level.shortsighted);
    let f = &world.level.flags;
    assert!(f.hardfloor && f.nommap && f.arboreal && f.is_maze_lev && f.hero_memory);
    assert!(f.graveyard && f.corrmaze && f.sokoban_rules && f.noautosearch);
    assert!(f.fumaroles && f.stormy && !f.rndmongen && !f.deathdrops);
    assert_eq!(f.temperature, -1);
}

#[test]
fn solidfill_fills_the_maze_part_and_draws_its_light() {
    let (mut world, mut drawn) = (blank(), blank());
    load(
        &mut world,
        "des.level_init({ style = \"solidfill\", fg = \"}\" })",
    )
    .unwrap();
    let (_, _) = (drawn.rn2(3), drawn.rn2(2));
    let lit = drawn.rn2(2) != 0;
    let tile = |x, y| world.level.get_tile(Coord::new_unchecked(x, y)).clone();
    assert_eq!([tile(2, 0), tile(78, 20)], [Tile::Moat, Tile::Moat]);
    assert_eq!([tile(1, 5), tile(79, 5)], [Tile::Stone, Tile::Stone]);
    assert_eq!(world.level.lit_at(Coord::new_unchecked(40, 10)), lit);
}

#[test]
fn mazegrid_leaves_stone_at_odd_squares_and_in_two_rows() {
    let mut world = blank();
    // of blank's flags: a maze of corridors is all stone
    world.level.flags.corrmaze = false;
    load(
        &mut world,
        "des.level_flags(\"noflip\"); des.level_init({ style = \"mazegrid\", bg = \".\" })",
    )
    .unwrap();
    let stone = |x, y| *world.level.get_tile(Coord::new_unchecked(x, y)) == Tile::Stone;
    assert!(stone(4, 1) && stone(5, 5));
    assert!(!stone(4, 2) && !stone(5, 4) && !stone(4, 5));
}

#[test]
fn the_fields_of_a_table_are_read_as_c_reads_them() {
    let (mut w, mut lua, t) = value(
        "{ n = \"12\", s = 5, yes = true, no = \"no\", one = 1, f = function() return \"K\" end }",
    );
    assert_eq!(get_table_int(&lua, &t, "n").unwrap(), 12);
    assert_eq!(get_table_int_opt(&lua, &t, "none", 4).unwrap(), 4);
    assert_eq!(get_table_str(&lua, &t, "s").unwrap(), "5");
    // C returns the place of the word, not its truth
    let booleans = ["yes", "no", "one"].map(|name| get_table_boolean(&lua, &t, name).unwrap());
    assert_eq!(booleans, [1, 3, 1]);
    let sink = get_table_mapchr_opt(&mut lua, &mut w, &t, "f", ROOM).unwrap();
    assert_eq!(splev_typ2chr(sink), 'K');
    assert_eq!(
        get_table_mapchr_opt(&mut lua, &mut w, &t, "none", ROOM).unwrap(),
        ROOM
    );
    let error = get_table_str_opt(&mut lua, &mut w, &t, "s", None).unwrap_err();
    assert!(error.message.starts_with("get_table_str_opt: no string"));
}

#[test]
fn coordinates_and_regions() {
    for (text, at) in [
        ("{ x = 3, y = 4 }", (3, 4)),
        ("{ coord = { 5, 6 } }", (5, 6)),
        ("{ coord = { x = 7, y = 8 } }", (7, 8)),
        ("{}", (-1, -1)),
    ] {
        let (_, lua, args) = value(text);
        assert_eq!(get_table_xy_or_coord(&lua, &args).unwrap(), at);
    }
    let (_, lua, args) = value("{ coord = { 1, 2, 3 } }");
    assert!(get_table_xy_or_coord(&lua, &args).is_err());
    let (_, lua, args) = value("{ region = { 1, 2, 3, 4 }, bad = { 1 } }");
    assert_eq!(
        get_table_coords_or_region(&lua, &args).unwrap(),
        [1, 2, 3, 4]
    );
    assert_eq!(get_table_region(&lua, &args, "none", true).unwrap(), None);
    assert!(get_table_region(&lua, &args, "bad", false).is_err());

    let c = get_unpacked_coord(sp_coord_pack(70, 20), DRY);
    assert_eq!(
        (c.x, c.y, c.is_random, c.getloc_flags),
        (70, 20, false, DRY)
    );
    let c = get_unpacked_coord(sp_coord_pack_random(WET), DRY);
    assert_eq!((c.x, c.y, c.is_random, c.getloc_flags), (-1, -1, true, WET));
}

#[test]
fn map_characters_and_types() {
    assert_eq!(check_mapchr("-"), HWALL);
    assert_eq!([check_mapchr("--"), check_mapchr("?")], [INVALID_TYPE; 2]);
    // a crosswall is written as any other wall
    assert_eq!(
        [splev_typ2chr(CROSSWALL), splev_typ2chr(MAX_TYPE)],
        ['-', 'x']
    );
    for typ in 0..MAX_TYPE {
        assert_eq!(tile_of_typ(typ).unwrap().typ() as i8, typ);
    }
    assert_eq!(tile_of_typ(MAX_TYPE), None);
}

/// Every humidity accepts its kind of square and no other.
#[test]
fn a_humidity_accepts_its_squares() {
    let mut world = blank();
    let kinds = [
        Tile::Room,
        Tile::Moat,
        Tile::Lava,
        Tile::Stone,
        Tile::Throne { looted: false },
    ];
    let accepted = |world: &mut SimulationWorld, humidity| {
        kinds.clone().map(|tile| {
            world.level.set_tile(Coord::new_unchecked(9, 9), tile);
            world.is_ok_location(9, 9, humidity, None)
        })
    };
    assert_eq!(accepted(&mut world, DRY), [true, false, false, false, true]);
    assert_eq!(
        accepted(&mut world, WET),
        [false, true, false, false, false]
    );
    assert_eq!(
        accepted(&mut world, HOT),
        [false, false, true, false, false]
    );
    assert_eq!(
        accepted(&mut world, SOLID),
        [false, false, false, true, false]
    );
    assert_eq!(
        accepted(&mut world, SPACELOC),
        [true, false, false, false, true]
    );
    assert_eq!(accepted(&mut world, ANY_LOC), [true; 5]);
}

#[test]
fn a_place_is_relative_to_the_map_or_the_room() {
    let mut world = blank();
    world.reset_xystart_size();
    assert_eq!(world.get_location((3, 4), ANY_LOC, None), (4, 4));
    assert_eq!(
        world.get_location((79, 4), DRY, None),
        (X_MAZE_MAX, Y_MAZE_MAX)
    );
    assert_eq!(
        world.get_location((79, 4), DRY | NO_LOC_WARN, None),
        (-1, -1)
    );

    // the engine's room has its walls: C's lx is 11, its ly 6
    world.level.rooms = vec![Room::new(Rect::new(10, 5, 5, 4), RoomType::Normal)];
    assert_eq!(world.get_location((0, 0), DRY, Some(0)), (11, 6));
    assert_eq!(world.cvt_to_abscoord(2, 2), (3, 2));
    world.coder_mut().croom = Some(0);
    assert_eq!(world.cvt_to_abscoord(2, 2), (13, 8));
    assert_eq!(world.cvt_to_relcoord(13, 8), (2, 2));
}

#[test]
fn a_place_by_chance_draws_until_it_fits_then_looks_at_every_square() {
    let (mut world, mut drawn) = (blank(), blank());
    let only = Coord::new_unchecked(30, 12);
    world.reset_xystart_size();
    fill(&mut world, Tile::Room);
    let at = world.get_location((-1, -1), DRY, None);
    assert_eq!(at, (1 + drawn.rn2(79) as i32, drawn.rn2(21) as i32));

    fill(&mut world, Tile::Stone);
    let nowhere = world.get_location_coord(WET, None, sp_coord_pack_random(0) | i64::from(HOT));
    // the second try is without NO_LOC_WARN: the last square of the level
    assert_eq!(nowhere, (79, 20));
    world.level.set_tile(only, Tile::Moat);
    assert_eq!(world.get_location((-1, -1), WET, None), (30, 12));
}
