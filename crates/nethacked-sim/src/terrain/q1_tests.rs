//! Card Q1: what a level's name and the span of a raised drawbridge change of the terrain, against
//! C dbridge.c, do.c, zap.c, dig.c, trap.c and vision.c. The draws are the tape's.

use nethacked_dungeon::room::Rect;
use nethacked_dungeon::{Room, RoomType};
use nethacked_i18n::WaterPlace;
use nethacked_types::{Coord, DbDir, DbUnder, Direction, Tile, TrapType, WallType, ROWNO};

use crate::events::GameEvent;
use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
use crate::oracle::Draw;
use crate::world::SimulationWorld;

#[allow(clippy::duplicate_mod)] // each includer names its own
#[path = "../../tests/all/support/made.rs"]
mod made;

/// The hero alone on a floor without end; the square east of her.
fn world() -> (SimulationWorld, Coord) {
    let mut w = SimulationWorld::new_with_seed(1);
    w.arena.actors.retain(|id, _| id == w.player_id);
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    let here = Coord::new_unchecked(40, 10);
    w.arena.actors[w.player_id].coord = here;
    (w, here.step(Direction::East).unwrap())
}

fn bridge(under: DbUnder) -> Tile {
    let (open, dir) = (false, DbDir::East);
    Tile::Drawbridge { open, dir, under }
}

fn tape(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |&(func, arg, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "test".into(),
    };
    w.attach_tape(draws.iter().map(draw).collect());
}

fn said(events: &[GameEvent]) -> Vec<&str> {
    let lines = events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.as_str()),
        _ => None,
    });
    lines.collect()
}

// C: dbridge.c is_moat, is_pool; pager.c waterbody_name
#[test]
fn a_moat_is_called_by_its_level() {
    let (mut w, at) = world();
    for (level, moat, name) in [
        ("castle", true, WaterPlace::Moat),
        ("juiblex", false, WaterPlace::Swamp),
        ("medusa", true, WaterPlace::ShallowSea),
    ] {
        made::stand_at(&mut w, level);
        for tile in [Tile::Moat, bridge(DbUnder::Moat)] {
            w.level.set_tile(at, tile);
            assert!(w.is_pool(at), "{level}");
            assert_eq!(w.is_moat(at), moat, "{level}");
            assert_eq!(w.waterbody_name(at), name, "{level}");
        }
    }
    w.level.set_tile(at, bridge(DbUnder::Lava));
    assert_eq!(w.waterbody_name(at), WaterPlace::MoltenLava);
    w.level.set_tile(at, bridge(DbUnder::Ice));
    assert_eq!(w.waterbody_name(at), WaterPlace::Ice);
}

// C: monmove.c accessible: "use underlying terrain in front of closed drawbridge"
#[test]
fn only_ice_before_a_raised_drawbridge_can_be_walked_on() {
    use DbUnder::*;
    let open = [Moat, Lava, Ice, Floor].map(|u| crate::props::accessible_at(&bridge(u)));
    assert_eq!(open, [false, false, true, false]);
}

// C: zap.c melt_ice, zap_over_floor of cold: DB_ICE and back to DB_MOAT, lava to DB_FLOOR
#[test]
fn cold_freezes_and_a_thaw_melts_what_a_drawbridge_spans() {
    let (mut w, at) = world();
    let mut events = Vec::new();
    let cold = nethacked_data::attack_tables::ZT_COLD;
    w.level.set_tile(at, bridge(DbUnder::Moat));
    w.zap_over_floor(at, cold, &mut false, false, None, &mut events);
    assert_eq!(*w.level.get_tile(at), bridge(DbUnder::Ice));
    assert_eq!(said(&events), ["The moat is bridged with ice!"]);
    w.melt_ice(at, None, &mut events);
    assert_eq!(*w.level.get_tile(at), bridge(DbUnder::Moat));
    w.level.set_tile(at, bridge(DbUnder::Lava));
    w.zap_over_floor(at, cold, &mut false, false, None, &mut events);
    assert_eq!(*w.level.get_tile(at), bridge(DbUnder::Floor));
}

// C: do.c boulder_hits_pool: DB_FLOOR of a bridge; never on the Plane of Water
#[test]
fn a_boulder_fills_the_moat_before_a_drawbridge_and_no_sea_of_the_plane() {
    let (mut w, at) = world();
    let mut boulder = || w.mksobj(nethacked_data::ItemKindId::BOULDER, false, false);
    let (one, other) = (boulder(), boulder());
    made::made(&mut w);
    w.level.set_tile(at, bridge(DbUnder::Moat));
    tape(&mut w, &[("rn2", 10, 9), ("rn2", 10, 1)]);
    assert!(w.boulder_hits_pool(one, at, false, &mut Vec::new()));
    assert_eq!(*w.level.get_tile(at), bridge(DbUnder::Floor));
    (w.current_branch, w.depth) = made::level_called(&w, "water");
    w.level.set_tile(at, Tile::Water);
    assert!(w.boulder_hits_pool(other, at, false, &mut Vec::new()));
    assert_eq!(*w.level.get_tile(at), Tile::Water);
}

// C: trap.c maketrap: the span becomes floor and its ice no longer melts; a maze's wall floor
#[test]
fn a_pit_leaves_floor_before_a_drawbridge_and_in_the_wall_of_a_maze() {
    let (mut w, at) = world();
    let events = &mut Vec::new();
    w.level.set_tile(at, bridge(DbUnder::Ice));
    let melts = ObjectTimerKind::MeltIceAway;
    w.start_object_timer(ObjectTimerTarget::Spot(at), melts, 9)
        .unwrap();
    w.maketrap(at, TrapType::Pit, events);
    assert_eq!(*w.level.get_tile(at), bridge(DbUnder::Floor));
    assert_eq!(w.spot_time_left(at, melts), 0);
    w.level.traps.clear();
    let typ = WallType::Horizontal;
    for (maze, cave, floor) in [
        (true, true, true),
        (true, false, true),
        (false, true, false),
        (false, false, false),
    ] {
        w.level.flags.is_maze_lev = maze;
        w.level.flags.is_cavernous_lev = cave;
        w.level.set_tile(at, Tile::Wall { typ });
        w.maketrap(at, TrapType::Pit, events);
        assert_eq!(*w.level.get_tile(at) == Tile::Room, floor);
        assert_eq!(*w.level.get_tile(at) == Tile::Corr, cave && !maze);
        w.level.traps.clear();
    }
}

// C: dig.c dighole, old_typ == DRAWBRIDGE_UP: too hard, or the fluid beside it flows in
#[test]
fn a_hole_before_a_drawbridge_only_fills() {
    let (mut w, at) = world();
    let events = &mut Vec::new();
    w.level.set_tile(at, bridge(DbUnder::Floor));
    assert!(!w.dighole(false, false, Some(at), events));
    assert!(said(events)[0].ends_with("there is too hard to dig in."));
    assert_eq!(*w.level.get_tile(at), bridge(DbUnder::Floor));
    events.clear();
    for d in [Direction::North, Direction::South, Direction::East] {
        w.level.set_tile(at.step(d).unwrap(), Tile::Lava);
    }
    tape(&mut w, &[("rn2", 4, 1)]); // fillholetyp: lava_cnt + 1
    assert!(w.dighole(false, false, Some(at), events));
    assert_eq!(*w.level.get_tile(at), bridge(DbUnder::Lava));
    assert_eq!(said(events), ["As you dig, the hole fills with lava!"]);
}

// C: dungeon.c has_ceiling: of the planes the Plane of Earth alone
#[test]
fn the_plane_of_earth_has_a_ceiling() {
    let (mut w, _) = world();
    for (level, ceiling) in [("earth", true), ("air", false), ("castle", true)] {
        made::stand_at(&mut w, level);
        assert_eq!(w.has_ceiling(), ceiling, "{level}");
    }
}

// C: vision.c rogue_vision: the whole of a lit room with its walls and the squares next to her, no more
#[test]
fn on_the_rogue_level_she_sees_her_lit_room_or_what_is_next_to_her() {
    let (mut w, _) = world();
    made::stand_at(&mut w, "rogue");
    assert!(w.is_rogue_level());
    // the second one's wall is the last row of the map (extralev.c makerogueroom: hiy 19)
    for (y1, y2) in [(6, 14), (6, ROWNO - 1)] {
        let (x1, x2) = (35, 45);
        let rect = Rect { x1, y1, x2, y2 };
        let whole = 11 * (y2 - y1 + 1);
        w.level.set_rooms(vec![Room::new(rect, RoomType::Normal)]);
        for (lit, seen) in [(1, whole), (0, 9)] {
            w.level.room_mut(0).unwrap().rlit = lit;
            let view = w.view_from_here();
            assert_eq!(view.cansee.iter().count(), seen);
            assert_eq!(view.couldsee.iter().count(), whole);
        }
    }
}
