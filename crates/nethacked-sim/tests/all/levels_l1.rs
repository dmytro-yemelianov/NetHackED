//! L1: the level's frame, against C's levels where a trace holds what the function leaves, else
//! on small levels.

#[path = "support/isaac64.rs"]
mod isaac64;

use nethacked_arena::{is_boulder, ActorId, Egd, FakeCorridor, ItemId, ItemLocation, MCoord};
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::region::{NhRect, NhRegion};
use nethacked_dungeon::{ExclusionZone, Rect, Room, Stairway, W_NONDIGGABLE, W_NONPASSWALL};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use nethacked_sim::oracle::{self, replay_level, LevelMode, LevelTrace, Reach};
use nethacked_sim::splev::frame::SpRegion;
use nethacked_sim::splev::lua::mapchr::{tile_of_typ, CROSSWALL};
use nethacked_sim::splev::{LevRegion, RegionArea};
use nethacked_sim::world::SimulationWorld;
use nethacked_types::{
    BranchId, Coord, DbDir, DbUnder, LevelRegionType, Tile, TrapType, TrapVl, COLNO, ROWNO,
};

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

fn squares() -> impl Iterator<Item = Coord> {
    (1..COLNO).flat_map(|x| (0..ROWNO).map(move |y| at(x, y)))
}

fn boulder_at(w: &SimulationWorld, c: Coord) -> bool {
    let mut lying = w.arena.items.values();
    lying.any(|o| o.location == ItemLocation::Floor(c) && is_boulder(o))
}

/// C's level after `load_special`.
fn c_level(name: &str) -> SimulationWorld {
    let t = LevelTrace::parse(&oracle::load(&format!("levels/{name}")));
    let leave = t.levels[0].mark("leave").expect("load_special returned");
    let mut w = t.c_world(leave).0;
    w.level.nroom = w.level.rooms.len();
    // the engine asks the branch for `is_maze_lev` as long as no dungeon is made (D1)
    if w.level.flags.is_maze_lev {
        w.current_branch = BranchId::Gehennom;
    }
    w
}

/// The doors of each room.
fn doors_of_rooms(w: &SimulationWorld) -> Vec<Vec<Coord>> {
    let rooms = w.level.rooms.iter().chain(&w.level.subrooms);
    let doors = |r: &Room| {
        let first = r.fdoor as usize;
        let mut doors = w.level.doors[first..first + r.doorct as usize].to_vec();
        doors.sort();
        doors
    };
    rooms.map(doors).collect()
}

/// Every level of C has the doors `link_doors_rooms` finds, and they go the same way. Their
/// order is that of the regions of the file. Wiz-loca is left out: a later region of the file
/// takes the number of the squares whose doors room 1 already has.
#[test]
fn the_doors_of_cs_levels_are_linked_to_their_rooms() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::fs::read_dir(dir.join("../../tests/oracle/traces/levels")).unwrap();
    let files = dir.map(|e| e.unwrap().file_name().into_string().unwrap());
    let mut with_doors = 0;
    for name in files.filter_map(|f| f.strip_suffix(".trace").map(str::to_string)) {
        if !name.starts_with("splev-") || name == "splev-Wiz-loca" {
            continue;
        }
        let c = c_level(&name);
        let mut w = c.clone();
        w.level.doors.clear();
        let level = &mut w.level;
        for room in level.rooms.iter_mut().chain(&mut level.subrooms) {
            room.doorct = 0;
        }
        w.link_doors_rooms();
        assert_eq!(doors_of_rooms(&w), doors_of_rooms(&c), "{name}");
        with_doors += usize::from(!c.level.doors.is_empty());
        for door in &c.level.doors {
            let way = |w: &SimulationWorld| w.level.sq(*door).horizontal;
            assert_eq!(way(&w), way(&c), "{name}: {door:?}");
        }
    }
    assert!(with_doors > 50, "{with_doors}");
}

/// What the flip of a level decides about a square. The kind of a wall is left out: it is
/// `fix_wall_spines`' (M1).
fn square(w: &SimulationWorld, c: Coord) -> (Tile, bool, u8, bool) {
    let tile = match w.level.get_tile(c) {
        Tile::Wall { .. } => Tile::HWALL,
        tile => tile.clone(),
    };
    let info = w.level.wall_info(c) & (W_NONDIGGABLE | W_NONPASSWALL);
    let horizontal = tile != Tile::HWALL && w.level.sq(c).horizontal;
    (tile, horizontal, info, boulder_at(w, c))
}

/// C made the same level unflipped and flipped each way: the one flipped here is the other. The
/// squares of the castle are those of its map, the mazes at its sides being by chance.
#[test]
fn a_level_of_c_flipped_is_cs_flipped_level() {
    for (name, ways, columns, boulders) in [
        ("splev-soko1-1", vec![1, 2, 3], 1..COLNO, true),
        ("splev-medusa-1", vec![1, 2, 3], 1..COLNO, false),
        ("splev-castle", vec![2], 10..71, false),
    ] {
        for flp in ways {
            let (mut w, c) = (c_level(name), c_level(&format!("{name}-flip{flp}")));
            w.flip_level(flp, false);
            for sq in squares().filter(|sq| columns.contains(&sq.x)) {
                let (mut got, mut want) = (square(&w, sq), square(&c, sq));
                if !boulders {
                    (got.3, want.3) = (false, false);
                }
                assert_eq!(got, want, "{name} flipped {flp}: {sq:?}");
            }
            if columns.start == 1 {
                let of = |w: &SimulationWorld| (w.level.stairs_up, w.level.stairs_down);
                assert_eq!(of(&w), of(&c), "{name} flipped {flp}");
                assert_eq!(doors_of_rooms(&w), doors_of_rooms(&c));
            }
            let rects = |w: &SimulationWorld| w.level.rooms.iter().map(|r| r.rect).collect();
            let (got, want): (Vec<Rect>, Vec<Rect>) = (rects(&w), rects(&c));
            assert_eq!(got, want, "{name} flipped {flp}");
        }
    }
}

/// Rock with one room whose walls are at (10, 3) and (30, 12), and no thing or being but the
/// hero in it. It is flipped in the area (9, 2) to (31, 13).
fn one_room() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(7);
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero);
    w.arena.items.clear();
    w.clear_level_structures();
    for c in squares() {
        let wall = matches!(c.x, 10 | 30) || matches!(c.y, 3 | 12);
        let inside = (10..=30).contains(&c.x) && (3..=12).contains(&c.y);
        w.level.set_tile(
            c,
            match (inside, wall) {
                (false, _) => Tile::Stone,
                (true, true) => Tile::HWALL,
                (true, false) => Tile::Room,
            },
        );
    }
    w.arena.actors[hero].coord = at(14, 6);
    w
}

/// Where a square of [`one_room`] goes.
fn to(flp: i32, x: i16, y: i16) -> (i16, i16) {
    let x = if flp & 2 != 0 { 40 - x } else { x };
    (x, if flp & 1 != 0 { 15 - y } else { y })
}

fn to_at(flp: i32, x: i16, y: i16) -> Coord {
    let (x, y) = to(flp, x, y);
    at(x as usize, y as usize)
}

/// The corners of the rectangle (x1, y1) to (x2, y2) when it is flipped.
fn to_rect(flp: i32, [x1, y1, x2, y2]: [i16; 4]) -> [i16; 4] {
    let ((ax, ay), (bx, by)) = (to(flp, x1, y1), to(flp, x2, y2));
    [ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)]
}

const AREA: [i16; 4] = [12, 4, 15, 9];

fn cloud() -> NhRegion {
    let [lx, ly, hx, hy] = AREA;
    let r = NhRect { lx, ly, hx, hy };
    NhRegion {
        bounding_box: r,
        rects: vec![r],
        attach_2_u: false,
        attach_2_m: 0,
        enter_msg: None,
        leave_msg: None,
        ttl: -1,
        expire_f: -1,
        can_enter_f: -1,
        enter_f: -1,
        can_leave_f: -1,
        leave_f: -1,
        inside_f: -1,
        player_flags: 0,
        monsters: Vec::new(),
        visible: true,
        glyph: 0,
        arg: 0,
    }
}

/// The things of the level a flip takes along, on [`one_room`]; the guard and the two objects.
fn plant(w: &mut SimulationWorld) -> (ActorId, [ItemId; 2]) {
    let boulder = w.mksobj_at(K::BOULDER, at(13, 5), false, false);
    let buried = w.mksobj_at(K::DAGGER, at(12, 5), false, false);
    w.arena.items[buried].location = ItemLocation::Buried(at(12, 5));
    for (x, typ) in [(16, TrapType::RollingBoulder), (17, TrapType::Pit)] {
        assert!(w.maketrap(at(x, 5), typ, &mut Vec::new()));
    }
    let trap = w.level.traps.get_mut(&at(16, 5)).unwrap();
    (trap.launch, trap.vl) = (Some(at(12, 5)), TrapVl::Launch2(at(20, 5)));
    // joined with the pit up and left of it: bit 1 of xdir[] and ydir[]
    w.level.traps.get_mut(&at(17, 5)).unwrap().vl = TrapVl::Conjoined(1 << 1);
    w.level.stairs.push(Stairway {
        sx: 18,
        sy: 10,
        tolev: (0, 1),
        up: true,
        isladder: false,
        u_traversed: false,
    });
    let was_moat = false;
    w.level.set_tile(at(19, 9), Tile::Ice { was_moat });
    let spot = ObjectTimerTarget::Spot(at(19, 9));
    w.start_object_timer(spot, ObjectTimerKind::MeltIceAway, 9)
        .unwrap();
    let dust = Engraving::new("x", EngravingMedium::Dust(1));
    w.level.engravings.insert(at(20, 9), dust);
    w.level.regions.push(cloud());
    let [lx, ly, hx, hy] = AREA;
    let zonetype = LevelRegionType::Tele;
    w.level.exclusion_zones.push(ExclusionZone {
        zonetype,
        lx,
        ly,
        hx,
        hy,
    });
    let [x1, y1, x2, y2] = AREA.map(i32::from);
    w.making_mut().lregions.push(LevRegion {
        inarea: RegionArea { x1, y1, x2, y2 },
        ..Default::default()
    });
    let (open, dir, under) = (false, DbDir::North, DbUnder::Moat);
    w.level
        .set_tile(at(21, 4), Tile::Drawbridge { open, dir, under });
    let (open, dir) = (true, DbDir::East);
    w.level
        .set_tile(at(22, 4), Tile::Drawbridge { open, dir, under });
    w.move_ctx.travelcc = (15, 11);
    w.carry.digging.pos = Some(at(11, 10));
    let guard = w.makemon(None, Some(at(22, 8)), MmFlags::NOGRP, &mut Vec::new());
    let guard = guard.expect("a monster");
    let mtmp = &mut w.arena.actors[guard];
    (mtmp.mon.isgd, mtmp.mon.mgoal) = (true, MCoord { x: 23, y: 7 });
    let corr = |fx, fy| FakeCorridor {
        fx,
        fy,
        ..Default::default()
    };
    mtmp.mon.egd = Some(Box::new(Egd {
        fcend: 1,
        gdx: 24,
        gdy: 7,
        fakecorr: vec![corr(25, 9), corr(26, 9)],
        ..Default::default()
    }));
    (guard, [boulder, buried])
}

#[test]
fn a_level_flipped_each_way_takes_everything_along() {
    // where the drawbridges' portcullises are, and the side the pit is joined on
    let turned = [
        (1, DbDir::South, DbDir::East, 7),
        (2, DbDir::North, DbDir::West, 3),
        // C turns the sides twice, and they are as they were
        (3, DbDir::South, DbDir::West, 1),
    ];
    for (flp, north, east, side) in turned {
        let mut w = one_room();
        let (guard, [boulder, buried]) = plant(&mut w);
        w.flip_level(flp, true);

        let place = |x, y| to_at(flp, x, y);
        let lies = |id: ItemId| w.arena.items[id].location.clone();
        assert_eq!(lies(boulder), ItemLocation::Floor(place(13, 5)));
        assert_eq!(lies(buried), ItemLocation::Buried(place(12, 5)));
        let trap = &w.level.traps[&place(16, 5)];
        assert_eq!(trap.launch, Some(place(12, 5)));
        assert_eq!(trap.vl, TrapVl::Launch2(place(20, 5)));
        assert_eq!(
            w.level.traps[&place(17, 5)].vl,
            TrapVl::Conjoined(1 << side)
        );
        let stair = w.level.stairs[0];
        assert_eq!((stair.sx, stair.sy), to(flp, 18, 10));
        let timer = &w.object_timers.entries()[0];
        assert_eq!(timer.target, ObjectTimerTarget::Spot(place(19, 9)));
        let was_moat = false;
        assert_eq!(*w.level.get_tile(place(19, 9)), Tile::Ice { was_moat });
        assert!(w.level.engravings.contains_key(&place(20, 9)));

        let area = to_rect(flp, AREA);
        let of = |r: &NhRect| [r.lx, r.ly, r.hx, r.hy];
        let cloud = &w.level.regions[0];
        assert_eq!([of(&cloud.bounding_box), of(&cloud.rects[0])], [area; 2]);
        let zone = &w.level.exclusion_zones[0];
        assert_eq!([zone.lx, zone.ly, zone.hx, zone.hy], area);
        let arrival = w.making_mut().lregions[0].inarea;
        let arrival = [arrival.x1, arrival.y1, arrival.x2, arrival.y2];
        assert_eq!(arrival, area.map(i32::from));

        for (x, way) in [(21, north), (22, east)] {
            let tile = w.level.get_tile(place(x, 4));
            assert!(matches!(tile, Tile::Drawbridge { dir, .. } if *dir == way));
        }

        let mtmp = &w.arena.actors[guard];
        assert_eq!(mtmp.coord, place(22, 8));
        assert_eq!((mtmp.mon.mgoal.x, mtmp.mon.mgoal.y), to(flp, 23, 7));
        let egd = mtmp.mon.egd.as_ref().unwrap();
        assert_eq!((egd.gdx, egd.gdy), to(flp, 24, 7));
        assert_eq!((egd.fakecorr[0].fx, egd.fakecorr[0].fy), to(flp, 25, 9));
        // beyond fcend: not a square of the corridor
        assert_eq!((egd.fakecorr[1].fx, egd.fakecorr[1].fy), (26, 9));

        assert_eq!(w.hero_coord(), place(14, 6));
        assert_eq!((w.plight.ux0, w.plight.uy0), to(flp, 14, 6));
        assert_eq!(w.move_ctx.travelcc, to(flp, 15, 11));
        assert_eq!(w.carry.digging.pos, Some(place(11, 10)));
    }
}

#[test]
fn a_level_in_the_making_leaves_the_hero_and_the_guards_corridor() {
    let mut w = one_room();
    let (guard, _) = plant(&mut w);
    w.flip_level(0, true);
    assert_eq!(w.hero_coord(), at(14, 6));
    w.flip_level(3, false);
    assert_eq!(w.hero_coord(), at(14, 6));
    let egd = w.arena.actors[guard].mon.egd.as_ref().unwrap();
    assert_eq!((egd.gdx, egd.gdy), (24, 7));
}

#[test]
fn only_the_ways_a_file_allows_are_drawn() {
    for (flp, draws) in [(0, 0), (1, 1), (2, 1), (3, 2)] {
        let (mut w, mut drawn) = (one_room(), one_room());
        w.flip_level_rnd(flp, false);
        for _ in 0..draws {
            drawn.rn2(2);
        }
        assert_eq!(w.rn2(1_000_000), drawn.rn2(1_000_000), "{flp}");
    }
}

/// The hero knows all of a level of Sokoban: its ground, its boulders and its traps.
#[test]
fn a_level_of_sokoban_is_known_before_it_is_seen() {
    let mut w = c_level("splev-soko1-1");
    w.level.memory.clear();
    w.level.set_tile(
        at(44, 14),
        Tile::SecretDoor {
            locked: true,
            trapped: true,
        },
    );
    w.premap_detect();
    for c in squares() {
        let outside = *w.level.get_tile(c) == Tile::Stone;
        assert_eq!(w.level.memory.contains_key(&c), !outside, "{c:?}");
        assert_eq!(w.level.seenv(c), if outside { 0 } else { 0xFF });
        if boulder_at(&w, c) {
            assert!(w.level.last_seen[&c].object.is_some(), "{c:?}");
        }
    }
    assert!(!w.level.traps.is_empty());
    for (c, trap) in w.level.traps.iter() {
        assert!(trap.tseen && w.level.last_seen[c].trap.is_some());
    }
    let (locked, trapped) = (false, false);
    let door = Tile::SecretDoor { locked, trapped };
    assert_eq!(*w.level.get_tile(at(44, 14)), door);
}

#[test]
fn what_the_map_did_not_set_is_solid() {
    let mut w = one_room();
    w.making_mut().splev_map[10][5] = true;
    w.solidify_map();
    let solid = W_NONDIGGABLE | W_NONPASSWALL;
    assert_eq!(w.level.wall_info(at(10, 5)) & solid, 0);
    assert_eq!(w.level.wall_info(at(10, 6)) & solid, solid);
    assert_eq!(w.level.wall_info(at(40, 6)) & solid, solid);
    assert_eq!(w.level.wall_info(at(12, 6)) & solid, 0);
}

#[test]
fn the_bounds_of_the_map_become_floor_and_a_mazes_cross_walls_stay() {
    let mut w = one_room();
    let cross = tile_of_typ(CROSSWALL).unwrap();
    for x in [12, 13] {
        w.level.set_tile(at(x, 5), cross.clone());
    }
    w.making_mut().splev_map[12][5] = true;
    w.remove_boundary_syms();
    assert_eq!(*w.level.get_tile(at(12, 5)), Tile::Room);
    assert_eq!(*w.level.get_tile(at(13, 5)), cross);
}

#[test]
fn nothing_stays_on_water_but_what_cannot_be_destroyed() {
    let mut w = one_room();
    for (x, typ) in [(13, TrapType::Pit), (14, TrapType::MagicPortal)] {
        w.mksobj_at(K::BOULDER, at(x, 5), false, false);
        w.mksobj_at(K::BOULDER, at(x, 5), false, false);
        w.maketrap(at(x, 5), typ, &mut Vec::new());
        let dust = Engraving::new("x", EngravingMedium::Dust(1));
        w.level.engravings.insert(at(x, 5), dust);
        w.level.set_tile(at(x, 5), Tile::Pool);
    }
    w.mksobj_at(K::BOULDER, at(15, 5), false, false);
    w.map_cleanup();
    let boulders: Vec<usize> = (13..16).filter(|&x| boulder_at(&w, at(x, 5))).collect();
    assert_eq!(boulders, [15]);
    assert!(w.level.engravings.is_empty());
    let traps: Vec<Coord> = w.level.traps.keys().copied().collect();
    assert_eq!(traps, [at(14, 5)]);
}

#[test]
fn a_lit_region_lights_its_walls_and_lava_is_always_lit() {
    let mut w = one_room();
    let region = |rlit| SpRegion {
        x1: 11,
        y1: 4,
        x2: 14,
        y2: 6,
        rlit,
        ..Default::default()
    };
    let lit = |w: &SimulationWorld| squares().filter(|&c| w.level.lit_at(c)).count();
    squares().for_each(|c| w.level.set_lit(c, false));
    w.level.set_tile(at(12, 5), Tile::Lava);
    w.light_region(&region(1));
    assert!(w.level.lit_at(at(10, 3)) && w.level.lit_at(at(15, 7)));
    assert_eq!(lit(&w), 6 * 5);
    // dark: without the walls, which stay lit
    w.light_region(&region(0));
    assert_eq!(lit(&w), 6 * 5 - 4 * 3 + 1);
}

#[test]
fn the_rock_next_to_floor_is_walled() {
    let mut w = one_room();
    squares().for_each(|c| w.level.set_tile(c, Tile::Stone));
    w.level.set_tile(at(20, 10), Tile::Room);
    w.wallify_map(-1, -1, 500, 500);
    for c in squares().filter(|&c| c != at(20, 10)) {
        let want = match (c.x.abs_diff(20), c.y.abs_diff(10)) {
            (0..=1, 1) => Tile::HWALL,
            (1, 0) => Tile::VWALL,
            _ => Tile::Stone,
        };
        assert_eq!(*w.level.get_tile(c), want, "{c:?}");
    }
}

/// A file may wall in its map, tell the hero something and leave the rest to C.
#[test]
fn a_file_tells_its_messages_one_a_line() {
    let mut w = one_room();
    let text = "des.message('One.'); des.message('Two.')";
    let load = |w: &mut SimulationWorld, text| {
        let loaded = w.load_level_text("t.lua", Some(text), &mut Vec::new());
        loaded.map_err(|e| e.to_string())
    };
    assert_eq!(load(&mut w, text), Ok(()));
    assert_eq!(w.lev_message.as_deref(), Some("One.\nTwo."));
    let error = load(&mut w, "des.message()").unwrap_err();
    assert!(
        error.ends_with("Wrong parameters (line 1 t.lua)"),
        "{error}"
    );
}

/// The empty part of a maze gets its boulders and gold on the squares of the maze alone, none
/// where the map is; a map that leaves little gets nothing, and draws nothing.
#[test]
fn a_maze_is_filled_outside_the_map() {
    let mut w = one_room();
    squares().for_each(|c| w.level.set_tile(c, Tile::Room));
    let map = &mut w.making_mut().splev_map;
    (0..40).for_each(|x| map[x].fill(true));
    let mut none = w.clone();
    w.fill_empty_maze();
    let boulders: Vec<Coord> = squares().filter(|&c| boulder_at(&w, c)).collect();
    assert!(!boulders.is_empty());
    let of_maze = |c: &Coord| c.x >= 40 && c.x % 2 == 1 && c.y % 2 == 1;
    assert!(boulders.iter().all(of_maze), "{boulders:?}");
    none.making_mut()
        .splev_map
        .iter_mut()
        .for_each(|c| c.fill(true));
    let mut drawn = none.clone();
    none.fill_empty_maze();
    assert_eq!(none.rn2(1_000_000), drawn.rn2(1_000_000));
}

/// Every block of the swamp keeps one square of the pattern, and the background is C's `bg`.
#[test]
fn a_swamp_is_a_maze_of_blocks() {
    let mut w = one_room();
    let (fg, bg) = (Tile::Room, Tile::Pool);
    w.lvlfill_swamp(fg.typ() as i8, bg.typ() as i8, 1);
    for c in squares().filter(|c| c.x >= 2 && c.x < COLNO - 1 && c.y < ROWNO - 1) {
        let blocks = [c.x % 2, c.y % 2];
        let tile = w.level.get_tile(c);
        match blocks {
            [0, 0] => assert_eq!(*tile, fg, "{c:?}"),
            _ => assert!(*tile == fg || *tile == bg, "{c:?}"),
        }
    }
    let one = |x: usize, y: usize| {
        let of = [at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
        of.iter().filter(|&&c| *w.level.get_tile(c) == fg).count()
    };
    let blocks = (2..COLNO - 2).step_by(2);
    let mut blocks = blocks.flat_map(|x| (0..ROWNO - 2).step_by(2).map(move |y| (x, y)));
    assert!(blocks.all(|(x, y)| one(x, y) == 1));
}

/// The swamp of Juiblex is C's draw for draw: the file fills it before its first map (L2).
#[test]
fn the_swamp_of_juiblex_is_drawn_as_c_draws_it() {
    let t = LevelTrace::parse(&oracle::load("levels/splev-juiblex"));
    let (seed, n) = t.raws_of(0);
    let mut isaac = isaac64::Isaac64::new(seed);
    let raws: Vec<u64> = (0..n).map(|_| isaac.next_u64()).collect();
    match replay_level(&t, 0, LevelMode::Load, &raws).verdict() {
        Ok(Reach::Whole) => {}
        Ok(Reach::UpTo { stub, draws }) => assert!(draws >= 382, "{draws} draws, then {stub}"),
        Err(why) => panic!("{why}"),
    }
}
