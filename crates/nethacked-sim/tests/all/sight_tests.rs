//! M5a S1: what the hero sees (vision.c, light.c, display.h), against the
//! tables C wrote (`tests/oracle/sight`) and on staged levels.

use nethacked_arena::{ActorId, ItemId, ItemLocation, MApType};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::symbols::cmap::{S_altar, S_hcdoor, S_ndoor, S_tree, S_vcdoor, S_vwall};
use nethacked_data::{
    create_item_record, create_monster_record, ItemKindId as K, MonsterSpeciesId as Pm, Prop,
};
use nethacked_sim::oracle::{load_table, SightRow, Table, TableGroup};
use nethacked_sim::sight::{
    UTrapType, MONSEEN_DETECT, MONSEEN_INFRAVIS, MONSEEN_NORMAL, MONSEEN_SEEINVIS, MONSEEN_TELEPAT,
    MONSEEN_XRAYVIS,
};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, DoorState, Tile, COLNO, ROWNO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// The planes of a row as the table writes them, for the message of a failure.
fn plane(bits: impl Iterator<Item = bool>) -> String {
    bits.map(|b| if b { '#' } else { '.' }).collect()
}

/// Walls up the open doors of the level.
fn wall_up_doors(world: &mut SimulationWorld) {
    for (x, y) in (1..COLNO).flat_map(|x| (0..ROWNO).map(move |y| (x, y))) {
        let open = matches!(
            world.level.get_tile(at(x, y)),
            Tile::Door {
                state: DoorState::Open,
                ..
            }
        );
        if open {
            let wall = Tile::Wall { horizontal: true };
            world.level.set_tile(at(x, y), wall);
        }
    }
}

/// The differences of one group of a `sight` table, one line each.
fn differences(table: &Table, group: &TableGroup, stage: fn(&mut SimulationWorld)) -> Vec<String> {
    let mut world = table.world_for(group);
    stage(&mut world);
    let cond = group.fields["cond"].as_str().unwrap();
    world.vision_recalc();
    let view = &world.vision;
    let rows: Vec<SightRow> = group
        .rows
        .iter()
        .map(|row| SightRow::parse(row).unwrap())
        .collect();
    let mut out = Vec::new();
    for y in 0..ROWNO {
        // a row with no square in any plane is left out of the table
        let want = rows.iter().find(|r| r.y == y);
        let mut compare = |name: &str, want: Option<&Vec<bool>>, got: &dyn Fn(Coord) -> bool| {
            let want = plane((0..COLNO).map(|x| want.is_some_and(|w| w[x])));
            let got = plane((0..COLNO).map(|x| got(at(x, y))));
            if want != got {
                let label = &group.label;
                out.push(format!(
                    "group {label} {cond} row {y} {name}\n C {want}\n R {got}"
                ));
            }
        };
        compare("couldsee", want.map(|w| &w.couldsee), &|c| {
            view.couldsee.contains(c)
        });
        compare("cansee", want.map(|w| &w.cansee), &|c| {
            view.cansee.contains(c)
        });
        compare("lit", want.map(|w| &w.lit), &|c| world.level.lit_at(c));
        compare("templit", want.map(|w| &w.templit), &|c| {
            view.templit.contains(c)
        });
    }
    out
}

fn table_agrees(name: &str, stage: fn(&mut SimulationWorld)) {
    let table = load_table(name);
    assert!(!table.groups.is_empty());
    let groups = table.groups.iter();
    let found: Vec<String> = groups.flat_map(|g| differences(&table, g, stage)).collect();
    assert!(
        found.is_empty(),
        "{} differ\n{}",
        found.len(),
        found[..found.len().min(6)].join("\n")
    );
}

/// The scenario puts its two doors into the wall with `des.door` after the
/// level is finished (`vision_reset`, cmd.c:1040), and `sel_set_door`
/// (sp_lev.c:4647) does not call `unblock_point`: C looks at the open door of
/// the table as at the wall that was there.
#[test]
fn the_lit_room_is_seen_as_in_c() {
    table_agrees("sight-room", wall_up_doors);
}

#[test]
fn the_dark_room_is_seen_as_in_c() {
    table_agrees("sight-dark", |_| ());
}

#[test]
fn the_maze_is_seen_as_in_c() {
    table_agrees("sight-maze", |_| ());
}

/// A level of stone with `map` at its top left corner, one column in, and the
/// hero (a human, so without infravision) alone at `hero`. `#` is wall, `+` a
/// closed door, `'` an open one, `.` floor; the squares of the map are lit or
/// not.
fn staged(map: &[&str], lit: bool, hero: Coord) -> SimulationWorld {
    let mut w = one_hero::new(11);
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
    let mut light = vec![vec![false; ROWNO]; COLNO];
    for (y, row) in map.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            let door = |state| Tile::Door {
                state,
                trapped: false,
            };
            let tile = match ch {
                '#' => Tile::Wall { horizontal: true },
                '+' => door(DoorState::Closed),
                '\'' => door(DoorState::Open),
                '.' => Tile::Room,
                _ => continue,
            };
            w.level.set_tile(at(x + 1, y), tile);
            light[x + 1][y] = lit;
        }
    }
    w.level.lit = Some(light);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.arena.items.retain(|_, _| false);
    w.arena.actors[pid].coord = hero;
    w
}

/// A hall of `width` by `height` squares of floor without walls.
fn open_floor(width: usize, height: usize, lit: bool, hero: Coord) -> SimulationWorld {
    let row = ".".repeat(width);
    staged(&vec![row.as_str(); height], lit, hero)
}

fn spawn(w: &mut SimulationWorld, species: Pm, c: Coord) -> ActorId {
    let rec = create_monster_record(species, c, &mut w.rng.clone());
    w.arena.spawn_actor(rec)
}

fn item(w: &mut SimulationWorld, kind: K, location: ItemLocation) -> ItemId {
    let rec = create_item_record(kind, location, Buc::Uncursed);
    w.arena.spawn_item(rec)
}

fn spotted(w: &SimulationWorld, mon: ActorId) -> bool {
    w.compute_perception().1.contains(&mon)
}

#[test]
fn the_far_wall_of_a_lit_hall_is_seen() {
    // from a doorway in the west wall, 60 squares from the east wall
    let wall = "#".repeat(62);
    let floor = format!("#{}#", ".".repeat(60));
    let row = format!("'{}#", ".".repeat(60));
    let mut w = staged(&[&wall, &floor, &row, &floor, &wall], true, at(1, 2));
    assert!(w.cansee(at(62, 2)), "the far wall");
    assert!((1..=3).all(|y| (2..=61).all(|x| w.cansee(at(x, y)))));
    assert!((0..5).all(|y| w.cansee(at(62, y))));
    // a monster anywhere in the hall too
    let far = spawn(&mut w, Pm::JACKAL, at(61, 3));
    assert!(spotted(&w, far));
}

#[test]
fn a_dark_room_shows_the_next_squares_only() {
    let w = open_floor(20, 9, false, at(8, 4));
    let (seen, _) = w.compute_perception();
    let next = |c: &Coord| c.x.abs_diff(8) <= 1 && c.y.abs_diff(4) <= 1;
    assert_eq!(seen.len(), 9);
    assert!(seen.iter().all(next));
    // what she could see does not ask for light
    assert!(w.couldsee(at(20, 8)) && !w.cansee(at(20, 8)));
}

#[test]
fn a_wall_at_the_end_of_a_dark_corridor_is_not_seen() {
    // vision.c: the square before a door or a wall must be lit
    let map = ["######", ".....#", "######"];
    let mut w = staged(&map, true, at(1, 1));
    assert!(w.cansee(at(6, 1)));
    for x in 1..=5 {
        w.level.lit.as_mut().unwrap()[x][1] = false;
    }
    w.vision_recalc();
    assert!(w.couldsee(at(6, 1)) && !w.cansee(at(6, 1)));
    w.level.lit.as_mut().unwrap()[5][1] = true;
    w.vision_recalc();
    assert!(w.cansee(at(6, 1)) && w.cansee(at(5, 1)) && !w.cansee(at(4, 1)));
}

#[test]
fn a_blind_hero_is_still_seen() {
    let mut w = open_floor(20, 9, true, at(3, 4));
    let mon = spawn(&mut w, Pm::JACKAL, at(15, 6));
    w.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
    assert!(w.compute_perception().0.is_empty());
    assert!(!w.cansee(at(3, 4)) && w.couldsee(at(15, 6)));
    assert!(w.m_canseeu(mon) && w.m_cansee(mon, at(3, 4)));
    // an invisible hero is not, but by a monster that perceives the invisible
    w.set_intrinsic(Prop::Invis, FROMOUTSIDE);
    let demon = spawn(&mut w, Pm::BALROG, at(15, 5));
    assert!(!w.m_canseeu(mon) && w.m_canseeu(demon));
    // and a wall hides her
    for y in 0..9 {
        w.level.set_tile(at(9, y), Tile::Wall { horizontal: false });
    }
    assert!(!w.m_canseeu(demon) && !w.m_cansee(mon, at(3, 4)));
}

#[test]
fn an_invisible_monster_is_not_seen_without_see_invisible() {
    let mut w = open_floor(20, 9, true, at(3, 4));
    let mon = spawn(&mut w, Pm::JACKAL, at(6, 4));
    assert!(spotted(&w, mon));
    w.arena.actors[mon].mon.minvis = true;
    assert!(!spotted(&w, mon));
    w.set_intrinsic(Prop::SeeInvis, FROMOUTSIDE);
    assert!(spotted(&w, mon));
    // a hidden one stays hidden, but for who senses it
    w.arena.actors[mon].mon.mundetected = true;
    assert!(!spotted(&w, mon));
    w.set_intrinsic(Prop::DetectMonsters, FROMOUTSIDE);
    assert!(spotted(&w, mon));
}

#[test]
fn a_lamp_lights_its_circle() {
    let mut w = open_floor(20, 11, false, at(8, 5));
    let hero = w.player_id;
    let lamp = item(&mut w, K::OIL_LAMP, ItemLocation::CarriedBy(hero));
    assert_eq!(w.compute_perception().0.len(), 9);
    w.arena.items[lamp].obj.lamplit = true;
    // C's circle of radius 3 has the half widths 3, 3, 2, 1 (vision.c:27-50)
    let circle = |c: Coord, seen: Coord| {
        let dx = c.x.abs_diff(seen.x);
        c.y.abs_diff(seen.y) <= 3 && dx <= [3, 3, 2, 1][c.y.abs_diff(seen.y)]
    };
    let (seen, _) = w.compute_perception();
    assert_eq!(seen.len(), 7 + 2 * (7 + 5 + 3));
    assert!(seen.iter().all(|c| circle(at(8, 5), *c)));
    // on the floor in a corner it lights what it reaches, the two squares of
    // stone next to it as well, and she sees that
    w.arena.items[lamp].location = ItemLocation::Floor(at(20, 0));
    let (seen, _) = w.compute_perception();
    assert_eq!(seen.len(), 9 + (4 + 4 + 3 + 2) + 2);
    // in a box it lights nothing
    let chest = item(&mut w, K::CHEST, ItemLocation::Floor(at(20, 0)));
    w.arena.items[lamp].location = ItemLocation::InContainer(chest);
    assert_eq!(w.compute_perception().0.len(), 9);
    // a monster carries it along
    let orc = spawn(&mut w, Pm::HILL_ORC, at(14, 5));
    assert!(!spotted(&w, orc));
    w.arena.items[lamp].location = ItemLocation::CarriedBy(orc);
    assert!(spotted(&w, orc) && w.cansee(at(17, 5)) && !w.cansee(at(18, 5)));
}

#[test]
fn a_glowing_monster_lights_its_circle() {
    let mut w = open_floor(20, 11, false, at(3, 5));
    let light = spawn(&mut w, Pm::YELLOW_LIGHT, at(14, 5));
    let (seen, _) = w.compute_perception();
    // mondata.h emits_light: 1; the circle of radius 1 is 3 by 3
    assert_eq!(seen.len(), 9 + 9);
    assert!(spotted(&w, light));
    w.vision_recalc();
    w.arena.actors[light].coord = at(1, 1);
    assert_eq!(w.compute_perception().0.len(), 9 + 9 - 3);
    w.arena.actors[light].is_dead = true;
    assert_eq!(w.compute_perception().0.len(), 9);
}

/// C places light sources only in `vision_recalc` (light.c:169, called at
/// vision.c:703); `movemon` asks for one after all monsters have moved
/// (mon.c:1332): a gnome's candle lights its old square until then.
#[test]
fn a_moving_candle_lights_the_old_square_until_the_recalculation() {
    let mut w = open_floor(30, 11, false, at(3, 5));
    let gnome = spawn(&mut w, Pm::GNOME, at(20, 5));
    let candle = item(&mut w, K::TALLOW_CANDLE, ItemLocation::CarriedBy(gnome));
    w.arena.items[candle].obj.lamplit = true;
    w.vision_recalc();
    assert!(w.cansee(at(20, 5)) && !w.cansee(at(12, 5)));
    w.arena.actors[gnome].coord = at(12, 5);
    assert!(w.cansee(at(20, 5)) && !w.cansee(at(12, 5)), "the old view");
    // the map is drawn after the recalculation
    assert!(w.compute_perception().0.contains(&at(12, 5)));
    w.vision_recalc();
    assert!(!w.cansee(at(20, 5)) && w.cansee(at(12, 5)));
}

#[test]
fn a_disguised_mimic_in_sight_is_seen() {
    let mut w = open_floor(20, 9, true, at(3, 4));
    let mimic = spawn(&mut w, Pm::GIANT_MIMIC, at(7, 4));
    let behind = at(12, 4);
    let mut look = |kind, appearance: usize, minvis: bool| {
        let mon = &mut w.arena.actors[mimic].mon;
        (mon.m_ap_type, mon.mappearance) = (kind, appearance as u32);
        mon.minvis = minvis;
        assert_eq!(w.does_block(at(7, 4)), !w.couldsee(behind));
        assert_eq!(spotted(&w, mimic), !minvis);
        w.does_block(at(7, 4))
    };
    let boulder = usize::from(K::BOULDER.obj_index().c_otyp());
    assert!(look(MApType::Object, boulder, false));
    assert!(!look(MApType::Object, boulder - 1, false));
    // monst.h is_lightblocker_mappear: a closed door, a wall, a tree
    for sym in [S_hcdoor, S_vcdoor, S_tree, S_vwall] {
        assert!(look(MApType::Furniture, sym, false), "{sym}");
    }
    for sym in [S_ndoor, S_altar] {
        assert!(!look(MApType::Furniture, sym, false), "{sym}");
    }
    assert!(!look(MApType::Nothing, 0, false));
    // an invisible mimic does not hide what is behind it
    assert!(!look(MApType::Object, boulder, true));
}

#[test]
fn a_warm_monster_is_seen_in_the_dark_with_infravision() {
    let mut w = open_floor(20, 9, false, at(3, 4));
    let warm = spawn(&mut w, Pm::JACKAL, at(12, 4));
    let cold = spawn(&mut w, Pm::NEWT, at(12, 5));
    assert!(!spotted(&w, warm));
    w.set_intrinsic(Prop::Infravision, FROMOUTSIDE);
    assert!(spotted(&w, warm) && !spotted(&w, cold));
    assert!(!w.cansee(at(12, 4)));
    w.arena.actors[warm].mon.minvis = true;
    assert!(!spotted(&w, warm));
}

/// vision.c:2152-2186, one way after the other.
#[test]
fn how_a_monster_is_seen() {
    let mut w = open_floor(20, 9, true, at(3, 4));
    let mon = spawn(&mut w, Pm::JACKAL, at(6, 4));
    let how = |w: &SimulationWorld| w.howmonseen(&w.arena.actors[mon]);
    assert_eq!(how(&w), MONSEEN_NORMAL);
    w.set_intrinsic(Prop::Infravision, FROMOUTSIDE);
    assert_eq!(how(&w), MONSEEN_NORMAL | MONSEEN_INFRAVIS);
    w.arena.actors[mon].mon.minvis = true;
    assert_eq!(how(&w), 0);
    w.set_intrinsic(Prop::SeeInvis, FROMOUTSIDE);
    assert_eq!(how(&w), MONSEEN_SEEINVIS | MONSEEN_INFRAVIS);
    w.set_intrinsic(Prop::Telepat, FROMOUTSIDE);
    w.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
    assert_eq!(how(&w), MONSEEN_TELEPAT);
    w.set_intrinsic(Prop::DetectMonsters, FROMOUTSIDE);
    assert_eq!(how(&w), MONSEEN_TELEPAT | MONSEEN_DETECT);
}

/// C's view is that of the last recalculation: a door that opens shows what
/// lies behind it when the next one comes (vision.c:865-907).
#[test]
fn a_door_changes_the_view_with_the_next_recalculation() {
    let map = ["#######", "...+...", "#######"];
    let mut w = staged(&map, true, at(1, 1));
    w.vision_recalc();
    let (door, beyond) = (at(4, 1), at(6, 1));
    let set = |w: &mut SimulationWorld, state| {
        let trapped = false;
        w.level.set_tile(door, Tile::Door { state, trapped });
    };
    assert!(w.does_block(door) && !w.cansee(beyond) && !w.vision.full_recalc);
    set(&mut w, DoorState::Open);
    w.recalc_block_point(door);
    assert!(!w.does_block(door) && w.vision.full_recalc);
    assert!(!w.cansee(beyond) && !w.couldsee(beyond));
    // the map is drawn after a recalculation
    assert!(w.compute_perception().0.contains(&beyond));
    w.vision_recalc();
    assert!(w.cansee(beyond) && !w.vision.full_recalc);
    set(&mut w, DoorState::Closed);
    w.recalc_block_point(door);
    assert!(w.cansee(beyond) && w.vision.full_recalc);
    w.vision_recalc();
    assert!(!w.cansee(beyond));
    // a change out of her view asks for nothing
    w.level.set_tile(beyond, Tile::Stone);
    w.block_point(beyond);
    assert!(!w.vision.full_recalc);
}

/// `block_point` elsewhere does not bring back the view of before a change it
/// did not make: C only sets `vision_full_recalc` (vision.c:865-907).
#[test]
fn a_block_point_elsewhere_keeps_an_earlier_change_in_view() {
    let map = ["##########", "....+....#", "##########"];
    let mut w = staged(&map, true, at(1, 1));
    w.vision_recalc();
    assert!(!w.cansee(at(8, 1)));
    w.level.get_tile_mut(at(5, 1)).break_door();
    assert!(w.cansee(at(8, 1)));
    w.block_point(at(40, 15));
    assert!(w.cansee(at(8, 1)), "the broken door hides nothing");
}

#[test]
fn a_boulder_blocks_the_view() {
    let mut w = open_floor(20, 9, true, at(3, 4));
    w.vision_recalc();
    let boulder = item(&mut w, K::BOULDER, ItemLocation::Floor(at(5, 4)));
    assert!(w.does_block(at(5, 4)) && w.cansee(at(5, 4)) && !w.couldsee(at(9, 4)));
    w.arena.items[boulder].location = ItemLocation::Floor(at(5, 8));
    assert!(w.couldsee(at(9, 4)));
    let statue = item(&mut w, K::STATUE, ItemLocation::Floor(at(5, 4)));
    assert!(w.couldsee(at(9, 4)), "{statue:?}");
}

/// vision.c:2107-2148. On open floor the area is C's circle, whoever stands in
/// its middle; `view_from` gives a square straight above or below twice.
#[test]
fn the_clear_area_is_the_circle_cut_by_walls() {
    let mut w = open_floor(70, 21, true, at(30, 10));
    // the circle of radius 5: 5, 5, 5, 4, 3, 2 (vision.c:32)
    let size = 11 + 2 * (11 + 11 + 9 + 7 + 5);
    let hero = w.do_clear_area(at(30, 10), 5);
    assert_eq!(hero.len(), size);
    assert_eq!((hero[0], hero[size - 1]), (at(28, 5), at(32, 15)));
    let mut other = w.do_clear_area(at(50, 10), 5);
    // her own row comes first, then the rows below
    assert_eq!((other[0], other[11]), (at(45, 10), at(50, 11)));
    assert_eq!(other.len(), size + 10);
    other.sort();
    other.dedup();
    assert_eq!(other.len(), size);
    assert!(other.iter().all(|c| hero.contains(&at(c.x - 20, c.y))));
    // at the edges of the map, also with C's largest circle
    for (x, y) in [(1, 0), (1, 20), (70, 0), (70, 20)] {
        let mut seen = w.do_clear_area(at(x, y), 15);
        seen.sort();
        seen.dedup();
        let in_hall = seen.iter().filter(|c| (1..=70).contains(&c.x)).count();
        // the half widths of radius 15, from the centre out
        let half = [15, 15, 15, 15, 14, 14, 14, 13, 13, 12, 11, 10, 9, 8, 6, 3];
        assert_eq!(
            in_hall,
            half.iter().map(|w| w + 1).sum::<usize>(),
            "{x},{y}"
        );
    }
    // a wall between
    for y in 0..21 {
        w.level
            .set_tile(at(48, y), Tile::Wall { horizontal: false });
    }
    let seen = w.do_clear_area(at(50, 10), 5);
    assert!(seen.contains(&at(48, 10)) && seen.iter().all(|c| c.x >= 48));
    assert!(seen.iter().any(|c| c.x == 55));
}

#[test]
#[should_panic(expected = "range 16")]
fn a_circle_larger_than_c_has_is_refused() {
    let mut w = open_floor(20, 9, true, at(3, 4));
    w.do_clear_area(at(5, 5), 16);
}

/// In a pit she sees the squares next to her, lit or not, at the edge of the
/// map too (vision.c:606-622).
#[test]
fn from_a_pit_the_next_squares_are_seen() {
    for (hero, size) in [(at(8, 4), 9), (at(1, 0), 4), (at(8, 20), 6), (at(79, 4), 6)] {
        for lit in [true, false] {
            let mut w = open_floor(79, 21, lit, hero);
            (w.plight.utrap, w.plight.utraptype) = (5, UTrapType::Pit);
            let view = w.view_from_here();
            assert_eq!(view.couldsee.len(), size, "{hero:?}");
            assert_eq!(view.cansee, view.couldsee);
            // another trap does not hide the floor, nor does a pit she is out of
            w.plight.utraptype = UTrapType::Web;
            assert!(w.view_from_here().couldsee.len() > 1000);
            (w.plight.utrap, w.plight.utraptype) = (0, UTrapType::Pit);
            assert!(w.view_from_here().couldsee.len() > 1000);
        }
    }
}

/// vision.c:627-699: x-ray vision goes through walls, night vision does not;
/// C's circle of radius 3 has 37 squares, that of radius 1 has 9.
#[test]
fn the_ranges_of_xray_and_night_vision() {
    let mut w = open_floor(20, 11, false, at(8, 5));
    let seen = |w: &SimulationWorld| w.view_from_here().cansee.len();
    assert_eq!(seen(&w), 9);
    w.plight.nv_range = 3;
    assert_eq!(seen(&w), 37);
    w.plight.nv_range = 0;
    assert_eq!(seen(&w), 1);
    let mon = spawn(&mut w, Pm::NEWT, at(10, 5));
    w.level.set_tile(at(9, 5), Tile::Wall { horizontal: false });
    w.plight.nv_range = 3;
    assert!(!spotted(&w, mon) && !w.cansee(at(10, 5)));
    w.plight.xray_range = 3;
    assert!(spotted(&w, mon) && w.cansee(at(10, 5)) && !w.couldsee(at(10, 5)));
    assert_eq!(seen(&w), 37);
    let how = |w: &SimulationWorld| w.howmonseen(&w.arena.actors[mon]);
    assert_eq!(how(&w), MONSEEN_XRAYVIS);
    w.plight.xray_range = 2;
    assert_eq!(how(&w), MONSEEN_XRAYVIS);
    // the longer of the two counts
    (w.plight.xray_range, w.plight.nv_range) = (0, 1);
    assert_eq!((how(&w), seen(&w)), (0, 9));
    w.plight.nv_range = 0;
    assert_eq!(seen(&w), 1);
}

/// vision.c:547: an engulfed hero sees nothing and nothing sees her; she
/// senses the engulfer only (display.h `_sensemon`).
#[test]
fn an_engulfed_hero_sees_nothing() {
    let mut w = open_floor(20, 9, true, at(3, 4));
    let vortex = spawn(&mut w, Pm::ICE_VORTEX, at(3, 4));
    let mon = spawn(&mut w, Pm::JACKAL, at(6, 4));
    w.set_intrinsic(Prop::DetectMonsters, FROMOUTSIDE);
    assert!(spotted(&w, mon) && w.m_canseeu(mon));
    w.plight.ustuck = Some(vortex);
    assert!(spotted(&w, mon), "held, not engulfed");
    w.plight.uswallow = true;
    assert!(w.view_from_here().couldsee.is_empty());
    assert!(!w.cansee(at(4, 4)) && !w.m_canseeu(mon));
    assert!(!spotted(&w, mon) && spotted(&w, vortex));
}

/// The view is kept through a step (hack.c:2972) and made anew by it.
#[test]
fn a_step_gives_the_view_of_the_new_square() {
    let mut w = open_floor(20, 9, false, at(3, 4));
    w.vision_recalc();
    w.step_player_action(ActionAst::Move(Direction::East));
    assert_eq!(w.hero_coord(), at(4, 4));
    let key = w.vision.computed_for.as_ref().unwrap();
    assert_eq!(key.hero, at(4, 4));
    assert!(w.cansee(at(5, 5)) && !w.cansee(at(2, 4)));
}

/// GR8-14: display.c:620 display_monster sets `meverseen` of a monster it
/// draws as itself (muse.c:261 reads it); a mimic drawn as its disguise
/// and a monster she does not see stay unseen. Molds never move.
#[test]
fn a_monster_drawn_in_sight_has_been_seen() {
    let mut w = open_floor(20, 9, true, at(3, 4));
    let mold = spawn(&mut w, Pm::BROWN_MOLD, at(9, 4));
    let unseen = spawn(&mut w, Pm::BROWN_MOLD, at(9, 6));
    w.arena.actors[unseen].mon.minvis = true;
    let mimic = spawn(&mut w, Pm::GIANT_MIMIC, at(9, 2));
    let m = &mut w.arena.actors[mimic].mon;
    (m.m_ap_type, m.mappearance) = (MApType::Furniture, S_vcdoor as u32);
    w.step_player_action(ActionAst::Search);
    let seen = |id: ActorId| w.arena.actors[id].mon.meverseen;
    assert!(seen(mold) && !seen(unseen) && !seen(mimic));
}
