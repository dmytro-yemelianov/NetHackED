//! Card L2: maps, terrain and regions of a level file (C sp_lev.c). The files are the tests'
//! own; the places are C's sums and the texts of the errors C's.

use nethacked_sim::splev::lua::mapchr::{INVALID_TYPE, MATCH_WALL, MAX_TYPE};
use nethacked_sim::splev::map::MapFragment;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

/// A world whose level is blank, dark stone.
fn blank() -> SimulationWorld {
    let mut world = SimulationWorld::new_with_seed(7);
    for (x, y) in (0..COLNO).flat_map(|x| (0..ROWNO).map(move |y| (x, y))) {
        world.level.set_tile(at(x, y), Tile::Stone);
        world.level.set_lit(at(x, y), false);
    }
    world.level.rooms.clear();
    world.level.subrooms.clear();
    world.level.sq.clear();
    world
}

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// Runs `text` as the body of a level file, up to its last line only (the end of
/// `load_special` is other cards'), in the world as `lspo_map`'s callers have it.
fn run(world: &mut SimulationWorld, text: &str) -> Result<(), String> {
    let mut lua = world.nhl_init().unwrap();
    let done = lua.exec(world, "t.lua", text.as_bytes());
    world.nhl_done(lua);
    done.map(drop).map_err(|e| e.to_string())
}

/// C's `typ` of a square.
fn typ(world: &SimulationWorld, x: usize, y: usize) -> u8 {
    world.level.get_tile(at(x, y)).typ()
}

/// `xstart`, `ystart`, `xsize`, `ysize`.
fn area(world: &mut SimulationWorld) -> [i32; 4] {
    let making = world.making_mut();
    [making.xstart, making.ystart, making.xsize, making.ysize]
}

#[test]
fn a_map_goes_where_its_alignment_says() {
    // 5 columns and 3 rows; C's sums with x_maze_max 78 and y_maze_max 20, made odd
    let map = "map = [[\n-----\n|...|\n-----\n]]";
    for (args, place) in [
        ("halign = 'left', valign = 'top'", [3, 3]),
        ("halign = 'half-left', valign = 'center'", [19, 9]),
        ("halign = 'center', valign = 'bottom'", [37, 17]),
        ("halign = 'half-right', valign = 'top'", [55, 3]),
        ("halign = 'right', valign = 'top'", [73, 3]),
        ("x = 10, y = 4", [10, 4]),
        ("coord = { 12, 0 }", [12, 0]),
    ] {
        let mut w = blank();
        run(&mut w, &format!("des.map({{ {args}, {map} }})")).unwrap();
        assert_eq!(area(&mut w), [place[0], place[1], 5, 3], "{args}");
        let (x, y) = (place[0] as usize, place[1] as usize);
        assert_eq!([typ(&w, x, y), typ(&w, x + 1, y + 1)], [2, 25], "{args}");
        assert_eq!([typ(&w, x + 5, y), typ(&w, x, y + 3)], [0, 0], "{args}");
    }
    let mut w = blank();
    run(&mut w, "des.map([[\n...\n]])").unwrap();
    // 2 + (78 - 2 - 3) / 2 = 38 and 2 + (20 - 2 - 1) / 2 = 10
    assert_eq!(area(&mut w), [39, 11, 3, 1]);
}

#[test]
fn a_map_that_is_level_wide_starts_at_row_0_and_one_square_is_no_map() {
    let mut w = blank();
    let rows = "..\n".repeat(21);
    run(&mut w, &format!("des.map([[\n{rows}]])")).unwrap();
    assert_eq!(area(&mut w), [39, 0, 2, 21]);
    run(&mut w, "des.map([[.]])").unwrap();
    assert_eq!(area(&mut w), [1, 0, 79, 21]);
}

#[test]
fn a_map_sets_its_squares_and_leaves_the_transparent_ones() {
    let mut w = blank();
    w.level.set_tile(at(12, 5), Tile::Moat);
    w.level.set_wall_info(at(10, 5), 0x18);
    let map = "des.map({ x = 10, y = 5, lit = true, map = [[\n-+x.SF}I\n]] })";
    run(&mut w, map).unwrap();
    let typs: Vec<u8> = (10..18).map(|x| typ(&w, x, 5)).collect();
    assert_eq!(typs, [2, 23, 17, 25, 14, 22, 17, 33]);
    assert_eq!(w.level.wall_info(at(10, 5)), 0);
    let horizontal: Vec<bool> = (10..16).map(|x| w.level.sq(at(x, 5)).horizontal).collect();
    // the secret door has no wall to its west; the bars are horizontal always
    assert_eq!(horizontal, [true, true, false, false, false, true]);
    assert!(w.level.lit_at(at(13, 5)) && !w.level.lit_at(at(12, 5)));
    let set = &w.making_mut().splev_map;
    assert!(set[10][5] && !set[12][5] && !set[18][5]);
}

#[test]
fn what_follows_a_map_counts_from_its_corner() {
    let mut w = blank();
    run(
        &mut w,
        "des.map({ x = 10, y = 5, map = [[\n...\n...\n]] }); des.terrain(1, 1, '}')",
    )
    .unwrap();
    assert_eq!(typ(&w, 11, 6), 17);
    // with contents the map's corner is that of the contents only
    let mut w = blank();
    let text = "des.map({ x = 10, y = 5, map = [[\n...\n...\n]],\n\
                contents = function() des.terrain(1, 1, '}') end }); des.terrain(1, 1, '}')";
    run(&mut w, text).unwrap();
    assert_eq!([typ(&w, 11, 6), typ(&w, 2, 1)], [17, 17]);
    assert_eq!(area(&mut w), [1, 0, 79, 21]);
}

#[test]
fn a_map_without_a_place_or_with_too_many_rows_is_a_mistake() {
    let rows = "..\n".repeat(23);
    for (text, error) in [
        (
            "des.map({ map = '..' })".to_owned(),
            "Map requires either x,y or halign,valign params (line 1 t.lua)",
        ),
        (
            format!("des.map('{}')", rows.replace('\n', "\\n")),
            "Map data error (line 1 t.lua)",
        ),
    ] {
        assert_eq!(run(&mut blank(), &text), Err(error.to_owned()));
    }
}

#[test]
fn a_themed_room_draws_its_place_and_overwrites_nothing() {
    let map = "des.map({ map = [[\n---\n|.|\n---\n]] })";
    let (mut w, mut drawn) = (blank(), blank());
    w.making_mut().in_mk_themerooms = true;
    run(&mut w, map).unwrap();
    let _shuffle = [drawn.rn2(3), drawn.rn2(2)];
    let mut place;
    loop {
        // C: x = 1 + rn2(COLNO - 1 - wid), y = rn2(ROWNO - hei); row -1 is off the level
        place = [1 + drawn.rn2(76) as i32, drawn.rn2(18) as i32];
        if place[0] > 1 && place[1] > 0 {
            break;
        }
    }
    assert_eq!(area(&mut w), [place[0], place[1], 3, 3]);
    assert_eq!(w.rn2(1_000_000), drawn.rn2(1_000_000));

    let mut w = blank();
    for (x, y) in (0..COLNO).flat_map(|x| (0..ROWNO).map(move |y| (x, y))) {
        w.level.set_tile(at(x, y), Tile::Room);
    }
    w.making_mut().in_mk_themerooms = true;
    run(&mut w, map).unwrap();
    assert!(w.making_mut().themeroom_failed);
    assert_eq!(area(&mut w), [1, 0, 79, 21]);
}

#[test]
fn a_piece_of_map_is_read_and_matched_as_c_does() {
    let piece = |text: &str| MapFragment::mapfrag_fromstr(text).unwrap();
    let mf = piece("1w.x\n2.}?\n");
    assert_eq!([mf.wid, mf.hei], [3, 2]);
    let row = |y| [0, 1, 2].map(|x| mf.mapfrag_get(x, y));
    assert_eq!(row(0), [MATCH_WALL, 25, MAX_TYPE]);
    assert_eq!(row(1), [25, 17, INVALID_TYPE]);
    let error = |text| MapFragment::mapfrag_error(MapFragment::mapfrag_fromstr(text).as_ref());
    let odd = "mapfragment needs to have odd height and width";
    let center = "mapfragment center must be valid terrain";
    assert_eq!([error("..."), error("..")], [None, Some(odd)]);
    assert_eq!([error(".x."), error(".w.")], [Some(center), None]);
    assert_eq!(error(&".\n".repeat(23)), Some("mapfragment error"));

    let mut w = blank();
    w.level.set_tile(at(5, 5), Tile::Room);
    // off the level is stone, and `w` is stone or a wall
    assert!(piece("w.w").mapfrag_match(&w, 5, 5));
    assert!(!piece("w}w").mapfrag_match(&w, 5, 5));
    assert!(piece("x\n.\nx").mapfrag_match(&w, 5, 5));
    w.level.set_tile(at(1, 0), Tile::Room);
    assert!(piece("   \n . \n   ").mapfrag_match(&w, 1, 0));
}

#[test]
fn wall_property_marks_walls_trees_and_bars_only() {
    let mut w = blank();
    let map = "des.map({ x = 10, y = 5, map = [[\n-.TF\n]] });";
    run(
        &mut w,
        &format!("{map} des.wall_property({{ region = {{0,0,3,0}} }})"),
    )
    .unwrap();
    let info = |w: &SimulationWorld| [10, 11, 12, 13].map(|x| w.level.wall_info(at(x, 5)));
    assert_eq!(info(&w), [8, 0, 8, 8]);
    // -1 is the edge of the whole map
    let mut w = blank();
    run(&mut w, "des.wall_property({ region = {-1,-1,-1,-1} })").unwrap();
    assert_eq!(
        [(1, 0), (79, 20)].map(|(x, y)| w.level.wall_info(at(x, y))),
        [8; 2]
    );

    let mut w = blank();
    let prop = "des.wall_property({ region = {0,0,2,0}, property = 'nonpasswall' })";
    run(&mut w, &format!("{map} {prop}")).unwrap();
    assert_eq!(info(&w), [16, 0, 16, 0]);
}

#[test]
fn a_levregion_is_kept_as_the_file_says_or_as_the_map_lies() {
    let mut w = blank();
    let text = "des.map({ x = 10, y = 5, map = [[\n...\n...\n]] })\n\
        des.levregion({ region = {1,0,15,20}, region_islev = 1, type = 'branch' })\n\
        des.levregion({ region = {0,0,2,1}, exclude = {1,1,1,1}, type = 'portal', name = 'fire' })\n\
        des.teleport_region({ region = {0,0,0,0}, dir = 'up' })";
    run(&mut w, text).unwrap();
    let kept: Vec<_> = w
        .making_mut()
        .lregions
        .iter()
        .map(|r| {
            let (i, d) = (&r.inarea, &r.delarea);
            let areas = [[i.x1, i.y1, i.x2, i.y2], [d.x1, d.y1, d.x2, d.y2]];
            (r.rtype, areas, r.in_islev, r.del_islev, r.rname.clone())
        })
        .collect();
    use nethacked_types::LevelRegionType::{Branch, Portal, UpTele};
    let fire = Some("fire".to_owned());
    assert_eq!(
        kept,
        [
            (Branch, [[1, 0, 15, 20], [-1; 4]], true, true, None),
            (Portal, [[10, 5, 12, 6], [11, 6, 11, 6]], false, false, fire),
            (UpTele, [[10, 5, 10, 5], [-1; 4]], false, true, None),
        ]
    );
}

#[test]
fn the_newest_exclusion_is_first() {
    let mut w = blank();
    let text = "des.exclusion({ region = {1,1,2,2} })\n\
        des.exclusion({ type = 'monster-generation', region = {3,3,4,4} })";
    run(&mut w, text).unwrap();
    use nethacked_types::LevelRegionType::{MonGen, Tele};
    let zones: Vec<_> = w.level.exclusion_zones.iter().collect();
    let kept: Vec<_> = zones.iter().map(|z| (z.zonetype, z.lx, z.hy)).collect();
    assert_eq!(kept, [(MonGen, 4, 4), (Tele, 2, 2)]);
}

#[test]
fn a_region_is_a_room_when_it_has_a_type_or_an_arrival() {
    let map = "des.map({ x = 10, y = 5, map = [[\n-----\n|...|\n|...|\n--+--\n]] });";
    let region = |more: &str| format!("{map} des.region({{ region = {{1,1,3,2}}, {more} }})");
    let mut w = blank();
    run(&mut w, &region("lit = 1")).unwrap();
    assert!(w.level.rooms.is_empty());

    let mut w = blank();
    run(
        &mut w,
        &region("lit = 1, type = 'ordinary', arrival_room = true, filled = 2, joined = false"),
    )
    .unwrap();
    let room = w.level.rooms[0];
    // the engine's rooms have their walls in them
    assert_eq!([room.x1, room.y1, room.x2, room.y2], [10, 5, 14, 8]);
    assert_eq!(
        (room.needfill, room.needjoining, room.irregular),
        (2, false, false)
    );
    assert_eq!(w.level.sq(at(11, 6)).roomno, 3);
    assert!(w.level.lit_at(at(11, 6)));

    let need = "region needs region (line 1 t.lua)".to_owned();
    assert_eq!(
        run(&mut blank(), "des.region({ region = {-1,-1,-1,-1} })"),
        Err(need)
    );
    let wrong = "Wrong parameters (line 1 t.lua)".to_owned();
    assert_eq!(run(&mut blank(), "des.region(1, 2, 3)"), Err(wrong));
}

#[test]
fn a_maze_begins_beside_its_square_and_a_wrong_place_is_a_mistake() {
    // from an odd square to the east: the way is at an even column, then an odd one
    // the walk itself, which goes over all the stone, is kept from 11, 5 by a wall
    let walled = || {
        let mut w = blank();
        w.level.set_tile(at(11, 5), Tile::HWALL);
        w
    };
    let mut w = walled();
    run(
        &mut w,
        "des.mazewalk({ x = 10, y = 5, dir = 'east', stocked = false })",
    )
    .unwrap();
    // 11 is the file's 10; the squares after it are 12 and 13
    assert_eq!(
        [typ(&w, 11, 5), typ(&w, 12, 5), typ(&w, 13, 5)],
        [Tile::HWALL.typ(), 25, 25]
    );
    let mut w = walled();
    run(
        &mut w,
        "des.mazewalk({ x = 11, y = 5, dir = 'north', typ = '#', stocked = false })",
    )
    .unwrap();
    // from 12, 5 to 12, 4, then the column is even and no east: 11, 4
    assert_eq!(
        [typ(&w, 12, 4), typ(&w, 11, 4), typ(&w, 12, 5)],
        [24, 24, 0]
    );
    let bad = "des.drawbridge({ x = 0, y = 3, dir = 'east', state = 'open' })";
    let error = "drawbridge coord not ok (line 1 t.lua)".to_owned();
    assert_eq!(run(&mut blank(), bad), Err(error));
}

#[test]
fn a_gas_cloud_is_where_the_file_says_with_its_ttl() {
    let mut w = blank();
    w.level.set_tile(at(12, 6), Tile::Room);
    run(
        &mut w,
        "des.gas_cloud({ x = 12, y = 6, damage = 5, ttl = 9 })",
    )
    .unwrap();
    let regions: Vec<_> = w.level.regions.iter().map(|r| r.ttl).collect();
    assert_eq!(regions, [9]);
    let wrong = "wrong parameters (line 1 t.lua)".to_owned();
    assert_eq!(run(&mut blank(), "des.gas_cloud(1, 2)"), Err(wrong));
}
