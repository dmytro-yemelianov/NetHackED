//! M6b S2: the look of the walls (display.c "Wall Angle"): the wall modes of
//! C's levels, and the symbols by the sides a wall has been seen from.

use nethacked_data::map_glyph;
use nethacked_data::symbols::{cmap::*, MAP_SYMS};
use nethacked_dungeon::{DungeonLevel, WM_MASK};
use nethacked_sim::oracle::{self, plane, StateLine, TraceEvent};
use nethacked_sim::walls::wall_angle;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, DbDir, DbUnder, DoorState, Tile, WallType, COLNO, ROWNO};

#[path = "support/one_hero.rs"]
mod one_hero;

const SDOOR: u32 = 14;
const DOORWAY: Tile = Tile::Door {
    state: DoorState::NoDoor,
    trapped: false,
};

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// The tile of C's `typ`, as far as walls ask: the rest is a room's floor.
fn tile_of(typ: u32) -> Tile {
    match typ {
        0 => Tile::Stone,
        12 => Tile::DrawbridgeWall,
        SDOOR => Tile::SecretDoor {
            locked: false,
            trapped: false,
        },
        15 => Tile::SecretCorr,
        23 => DOORWAY,
        24 => Tile::Corr,
        _ => WallType::from_typ(typ as u8).map_or(Tile::Room, |typ| Tile::Wall { typ }),
    }
}

/// C's `typ`, `flags` and `seenv` of a square of a trace.
type Row = (Coord, u32, u32, u8);

/// The last level of a trace on a bare hero's map: its types and
/// `horizontal`, and what C has of each square.
fn level_of(name: &str) -> (SimulationWorld, Vec<Row>) {
    let mut w = one_hero::new(1);
    w.level = DungeonLevel::new_solid(Tile::Stone);
    let mut rows = Vec::new();
    for e in &oracle::load(name).events {
        let TraceEvent::State { tag, text } = e else {
            continue;
        };
        if tag != "level" || !text.starts_with("row ") {
            continue;
        }
        let line = StateLine::parse(tag, text).unwrap();
        let y = line.word_int(1).unwrap() as usize;
        let [typ, flags, bits, seenv] = ["typ", "flags", "bits", "seenv"]
            .map(|k| plane(line.fields[k].as_str().unwrap(), 2).unwrap());
        rows.retain(|&(c, ..): &Row| c.y != y);
        for x in 0..COLNO {
            let typ = typ[x] - 128;
            w.level.set_tile(at(x, y), tile_of(typ));
            w.level.sq.entry(at(x, y)).or_default().horizontal = bits[x] & 1 != 0;
            rows.push((at(x, y), typ, flags[x], seenv[x] as u8));
        }
    }
    assert_eq!(rows.len(), COLNO * ROWNO, "{name}");
    (w, rows)
}

fn is_wall(typ: u32) -> bool {
    (1..=11).contains(&typ) || typ == SDOOR
}

/// Every level file that C ran, and its ordinary, themed and maze levels.
// C: display.c set_wall_state
#[test]
fn the_wall_modes_of_every_level_are_cs() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/oracle/traces/levels"
    );
    let (mut levels, mut types, mut wrong) = (0, [0; 15], Vec::new());
    for file in std::fs::read_dir(dir).unwrap() {
        let file = file.unwrap().file_name().into_string().unwrap();
        let name = file.trim_end_matches(".trace");
        if name == "dungeon" {
            continue;
        }
        levels += 1;
        let (mut w, rows) = level_of(&format!("levels/{name}"));
        w.set_wall_state();
        for (c, typ, flags, _) in rows.into_iter().filter(|r| is_wall(r.1)) {
            types[typ as usize] += 1;
            let mode = w.level.wall_info(c) & WM_MASK;
            if u32::from(mode) != flags & u32::from(WM_MASK) {
                wrong.push((name.to_owned(), c, typ, mode, flags));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong: {:?}",
        wrong.len(),
        &wrong[..20.min(wrong.len())]
    );
    assert!(
        levels > 200 && types[1..=11].iter().all(|&n| n > 0),
        "{types:?}"
    );
}

/// Sokoban is mapped from the start (`seenv` SVALL): a wall shows its type,
/// one that C has not marked is blank.
// C: display.c back_to_glyph
#[test]
fn three_level_files_show_the_walls_c_has_mapped() {
    for name in ["splev-soko1-1", "splev-soko2-1", "splev-soko3-1"] {
        let (mut w, rows) = level_of(&format!("levels/{name}"));
        let mut shown = 0;
        for &(c, _, flags, seenv) in &rows {
            w.level.set_seenv(c, seenv);
            w.level.set_wall_info(c, flags as u8 & WM_MASK);
        }
        for (c, typ, _, seenv) in rows.into_iter().filter(|r| (1..=11).contains(&r.1)) {
            // S_vwall to S_trwall stand in the order of VWALL to TRWALL
            let own = if seenv == 0xff { typ as usize } else { S_stone };
            assert!(seenv == 0xff || seenv == 0, "{name} {c:?}");
            assert_eq!(w.terrain_sym(c), own, "{name} {c:?}");
            shown += usize::from(own != S_stone);
        }
        assert!(shown > 50, "{name}: {shown}");
    }
}

/// An ordinary level of C, seen from the middle of its first room: the walls
/// around the room show, and no other.
#[test]
fn an_ordinary_level_shows_the_walls_of_the_room_she_is_in() {
    let (mut w, rows) = level_of("levels/level-real-01");
    let mut level = w.level.clone();
    w.set_wall_state();
    let rooms = rows.iter().filter(|r| r.1 == 25);
    let here = rooms.min_by_key(|r| (r.0.x, r.0.y)).unwrap().0;
    let reach = |dx: usize, dy: usize| {
        let ray = (1..).map(|n| at(here.x + dx * n, here.y + dy * n));
        ray.take_while(|&c| *level.get_tile(c) == Tile::Room)
            .count()
            + 1
    };
    let (right, bottom) = (here.x + reach(1, 0), here.y + reach(0, 1));
    level = w.level.clone();
    for c in (0..COLNO).flat_map(|x| (0..ROWNO).map(move |y| at(x, y))) {
        w.level.set_lit(c, true);
    }
    let hero = w.player_id;
    w.arena.actors[hero].coord = here;
    w.vision_recalc();
    w.update_memory();
    let mut walls = 0;
    for (c, typ, ..) in rows.into_iter().filter(|r| (1..=11).contains(&r.1)) {
        let of_room = (here.x - 1..=right).contains(&c.x) && (here.y - 1..=bottom).contains(&c.y);
        if of_room {
            assert_eq!(
                w.terrain_sym(c),
                typ as usize,
                "{c:?} {:?}",
                level.get_tile(c)
            );
            walls += 1;
        } else if w.level.seenv(c) == 0 {
            assert_eq!(w.terrain_sym(c), S_stone, "{c:?}");
            assert_eq!(w.remembered_glyph(c), None, "{c:?}");
        }
    }
    assert!(walls > 10, "{walls}");
}

/// A lit room of the squares (10,5) to (14,8), with a doorway in its east wall and a
/// corridor from there, and the hero at `here`.
fn room(here: Coord) -> SimulationWorld {
    let mut w = one_hero::new(1);
    w.level = DungeonLevel::new_solid(Tile::Stone);
    for (x, y) in (9..=15).flat_map(|x| (4..=9).map(move |y| (x, y))) {
        let typ = match (x, y) {
            (9, 4) => WallType::TlCorner,
            (15, 4) => WallType::TrCorner,
            (9, 9) => WallType::BlCorner,
            (15, 9) => WallType::BrCorner,
            (9 | 15, _) => WallType::Vertical,
            (_, 4 | 9) => WallType::Horizontal,
            _ => WallType::CrossWall,
        };
        let tile = match typ {
            WallType::CrossWall => Tile::Room,
            typ => Tile::Wall { typ },
        };
        w.level.set_tile(at(x, y), tile);
        w.level.set_lit(at(x, y), true);
    }
    w.level.set_tile(at(15, 6), DOORWAY);
    for x in 16..=18 {
        w.level.set_tile(at(x, 6), Tile::Corr);
    }
    w.set_wall_state();
    stand(&mut w, here);
    w
}

fn stand(w: &mut SimulationWorld, here: Coord) {
    let hero = w.player_id;
    w.arena.actors[hero].coord = here;
    w.vision_recalc();
    w.update_memory();
}

fn remembered(w: &SimulationWorld, c: Coord) -> char {
    w.remembered_glyph(c).map_or('?', |(ch, _)| ch)
}

// C: display.c wall_angle; vision.c vision_recalc
#[test]
fn a_room_shows_its_walls_from_inside_and_rock_from_outside() {
    let inside = room(at(12, 6));
    let corners = [
        (9, 4, S_tlcorn),
        (15, 4, S_trcorn),
        (9, 9, S_blcorn),
        (15, 9, S_brcorn),
    ];
    for (x, y, sym) in corners {
        assert_eq!(inside.terrain_sym(at(x, y)), sym);
        assert_eq!(remembered(&inside, at(x, y)), '-');
    }
    assert_eq!(remembered(&inside, at(9, 7)), '|');
    assert_eq!(remembered(&inside, at(12, 9)), '-');
    assert_eq!(inside.level.seenv(at(12, 6)), 0xff, "her own square");
    assert_eq!(inside.level.seenv(at(12, 9)), 0x02, "SV1: seen from above");

    // beside the doorway, in the corridor: the wall's outer side is rock
    let mut w = room(at(16, 6));
    for y in [5, 7] {
        assert!(w.cansee(at(15, y)));
        assert_ne!(w.level.seenv(at(15, y)), 0);
        assert_eq!(w.terrain_sym(at(15, y)), S_stone);
        assert_eq!(remembered(&w, at(15, y)), ' ');
    }
    // in the doorway she sees along it
    stand(&mut w, at(15, 6));
    assert_eq!(remembered(&w, at(15, 5)), '|');
    // and it stays when she has gone back
    stand(&mut w, at(16, 6));
    assert_eq!(remembered(&w, at(15, 5)), '|');
}

// C: dig.c dig; display.c wall_angle
#[test]
fn a_hole_in_a_wall_shows_the_wall_on_its_two_sides() {
    let mut w = room(at(12, 10));
    w.level.set_tile(at(12, 10), Tile::Corr);
    stand(&mut w, at(12, 10));
    let bottom = [(11, 9), (12, 9), (13, 9)].map(|(x, y)| at(x, y));
    assert_eq!(bottom.map(|c| remembered(&w, c)), [' ', ' ', ' ']);
    w.level.set_tile(at(12, 9), DOORWAY);
    stand(&mut w, at(12, 10));
    assert_eq!(bottom.map(|c| remembered(&w, c)), [' ', '.', ' ']);
    stand(&mut w, at(12, 9));
    assert_eq!(bottom.map(|c| remembered(&w, c)), ['-', '.', '-']);
}

/// C shk.c:4433-4436: the hero who sees the damage knows of the wall after its repair, whose
/// mode the damage keeps.
// C: shk.c add_damage
#[test]
fn a_damaged_wall_in_sight_is_known_from_all_sides() {
    let mut w = room(at(16, 6));
    let (near, far) = (at(15, 5), at(14, 4));
    assert!(w.cansee(near) && !w.cansee(far));
    for wall in [near, far] {
        w.add_damage(wall, 10);
    }
    assert_eq!([near, far].map(|c| w.level.seenv(c)), [0xff, 0]);
    assert_eq!(w.terrain_sym(near), S_vwall);
    let modes: Vec<u8> = w.level.damagelist.iter().map(|d| d.flags).collect();
    assert_eq!(
        modes,
        [1, 2],
        "rock above the far one, right of the near one"
    );
}

/// The kept view holds no side and no mode of a wall: what the map shows
/// follows both while the view is the same (`sight/fresh.rs` needs no key).
#[test]
fn a_wall_changes_its_look_under_a_kept_view() {
    let mut w = room(at(16, 6));
    let wall = at(15, 5);
    w.vision = Default::default(); // stale: each reader takes the kept view
    let shows = |w: &SimulationWorld| {
        assert!(w.cansee(wall));
        w.terrain_glyph_in_sight(wall).0
    };
    assert_eq!(shows(&w), ' ');
    w.level.set_wall_info(wall, 0);
    assert_eq!(shows(&w), '|', "another mode");
    w.set_wall_state();
    assert_eq!(shows(&w), ' ');
    w.level.set_seenv(wall, 0xff);
    assert_eq!(shows(&w), '|', "another side");
    w.level.set_seenv(wall, 0);
    w.update_memory();
    assert_eq!(remembered(&w, wall), ' ');
    assert_eq!(
        w.level.seenv(wall),
        0x10,
        "SV4: seen from below on the right"
    );
    w.level.set_seenv(wall, 0xff);
    w.update_memory();
    assert_eq!(remembered(&w, wall), '|');
}

// C: display.c back_to_glyph
#[test]
fn a_secret_door_looks_like_its_wall_and_like_a_tree_in_a_wood() {
    let mut w = room(at(12, 6));
    for (c, horizontal, sym) in [(at(12, 9), true, S_hwall), (at(9, 7), false, S_vwall)] {
        w.level.set_tile(c, tile_of(SDOOR));
        w.level.sq.entry(c).or_default().horizontal = horizontal;
        assert_eq!(w.terrain_sym(c), sym);
        w.level.sq.entry(c).or_default().candig = true;
        assert_eq!(w.terrain_sym(c), S_tree);
    }
}

/// `wall_matrix` and `cross_matrix` through each rotation: a wall by its type, its mode and
/// the sides seen (`SV0` to `SV7` as bits), read off display.c:3513-3787.
// C: display.c wall_angle
#[test]
fn each_wall_shows_the_symbol_of_its_mode_and_side() {
    use WallType::*;
    let looks = [
        // WM_T_LONG: a corner from one side of the stem, the T from both
        (TdWall, 1, 0x10, S_tlcorn),
        (TdWall, 1, 0x40, S_trcorn),
        (TdWall, 1, 0x50, S_tdwall),
        (TdWall, 1, 0x07, S_stone),
        (TuWall, 1, 0x01, S_brcorn),
        (TuWall, 1, 0x04, S_blcorn),
        (TlWall, 1, 0x40, S_trcorn),
        (TlWall, 1, 0x01, S_brcorn),
        (TrWall, 1, 0x04, S_blcorn),
        (TrWall, 1, 0x10, S_tlcorn),
        // WM_T_BL and WM_T_BR: rock in one angle
        (TdWall, 2, 0x02, S_hwall),
        (TdWall, 2, 0x40, S_stone),
        (TdWall, 2, 0x42, S_hwall),
        (TdWall, 3, 0x10, S_stone),
        (TdWall, 3, 0x60, S_trcorn),
        (TlWall, 2, 0x08, S_vwall),
        // finished on all sides
        (TdWall, 0, 0x02, S_hwall),
        (TdWall, 0, 0x12, S_tdwall),
        (Vertical, 1, 0x08, S_vwall),
        (Vertical, 1, 0x80, S_stone),
        (Horizontal, 2, 0x20, S_stone),
        (TlCorner, 1, 0x01, S_stone),
        (TlCorner, 2, 0x10, S_stone),
        (TlCorner, 2, 0x11, S_tlcorn),
        // a crosswall: finished, with one rock quarter, and with two
        (CrossWall, 0, 0x01, S_brcorn),
        (CrossWall, 0, 0x05, S_tuwall),
        (CrossWall, 0, 0x41, S_tlwall),
        (CrossWall, 0, 0x11, S_crwall),
        (CrossWall, 4, 0x10, S_stone),
        (CrossWall, 4, 0x04, S_blcorn),
        (CrossWall, 4, 0x82, S_crwall),
        (CrossWall, 1, 0x01, S_stone),
        (CrossWall, 1, 0x10, S_tlcorn),
        (CrossWall, 2, 0x40, S_trcorn),
        (CrossWall, 3, 0x04, S_blcorn),
        (CrossWall, 5, 0x11, S_stone),
        (CrossWall, 5, 0x0e, S_blcorn),
        (CrossWall, 6, 0x44, S_stone),
        (CrossWall, 6, 0x15, S_crwall),
        // C's impossible(): a mode that the type has not
        (Vertical, 3, 0xff, S_stone),
    ];
    for (typ, mode, seenv, sym) in looks {
        assert_eq!(
            wall_angle(typ, mode, seenv),
            sym,
            "{typ:?} {mode} {seenv:#x}"
        );
    }
}

/// Every door of C's levels, found or secret, by the way C has it: `horizontal`, not the walls
/// beside it, which may be corners, tees and crosses.
// C: display.c back_to_glyph (DOOR)
#[test]
fn a_door_lies_as_the_level_says() {
    let mut between_corners = 0;
    for name in ["Kni-strt", "Ran-goal", "minetn-5", "minetn-7", "castle"] {
        let (mut w, rows) = level_of(&format!("levels/splev-{name}"));
        for (c, ..) in rows.into_iter().filter(|r| r.1 == 23 || r.1 == SDOOR) {
            let across = w.level.sq(c).horizontal;
            let beside = [c.x - 1, c.x + 1].map(|x| at(x, c.y));
            let plain = beside.iter().any(|b| *w.level.get_tile(*b) == Tile::HWALL);
            between_corners += usize::from(across && !plain);
            for (state, sym) in [
                (DoorState::Closed, [S_vcdoor, S_hcdoor]),
                (DoorState::Open, [S_vodoor, S_hodoor]),
            ] {
                let trapped = false;
                w.level.set_tile(c, Tile::Door { state, trapped });
                let sym = sym[usize::from(across)];
                assert_eq!(w.terrain_sym(c), sym, "{name} {c:?}");
                assert_eq!(w.terrain_glyph_in_sight(c), map_glyph(sym));
            }
        }
    }
    assert!(between_corners >= 6, "{between_corners}");
}

// C: display.c back_to_glyph (DBWALL, DRAWBRIDGE_UP, DRAWBRIDGE_DOWN); pager.c waterbody_name
#[test]
fn a_raised_bridge_shows_what_it_spans() {
    let mut w = room(at(12, 6));
    let c = at(12, 7);
    let dir = DbDir::East;
    for (across, down, gate) in [
        (false, S_vodbridge, S_vcdbridge),
        (true, S_hodbridge, S_hcdbridge),
    ] {
        w.level.sq.entry(c).or_default().horizontal = across;
        w.level.set_tile(c, Tile::DrawbridgeWall);
        assert_eq!(w.terrain_sym(c), gate);
        for (under, sym, name) in [
            (DbUnder::Moat, S_pool, "moat"),
            (DbUnder::Lava, S_lava, "molten lava"),
            (DbUnder::Ice, S_ice, "ice"),
            (DbUnder::Floor, S_room, "floor of a room"),
        ] {
            let bridge = |open| Tile::Drawbridge { open, dir, under };
            w.level.set_tile(c, bridge(true));
            assert_eq!(w.terrain_sym(c), down);
            w.level.set_tile(c, bridge(false));
            assert_eq!(w.terrain_sym(c), sym, "{under:?}");
            assert_eq!(w.terrain_lookat(c), name);
        }
    }
}

// C: display.c back_to_glyph (SCORR, STONE)
#[test]
fn the_rock_of_an_arboreal_level_is_trees() {
    let mut w = room(at(12, 6));
    let c = at(12, 7);
    for (arboreal, sym) in [(false, S_stone), (true, S_tree)] {
        w.level.flags.arboreal = arboreal;
        for tile in [Tile::Stone, Tile::SecretCorr] {
            w.level.set_tile(c, tile);
            assert_eq!(w.terrain_sym(c), sym);
            assert_eq!(w.terrain_glyph_in_sight(c), map_glyph(sym));
            assert_eq!(w.terrain_lookat(c), MAP_SYMS[sym].explain);
        }
    }
}
