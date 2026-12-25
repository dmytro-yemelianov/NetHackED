//! The helpers of the traps, against C trap.c, dungeon.c and dbridge.c. The
//! draws are the tape's; a draw C does not make has none left for it.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_types::{BranchId, Coord, Direction, DoorState, Tile, TrapRecord, TrapType, TrapVl};

use super::hit::TrapHit;
use super::immune::TrapImmune;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::oracle::Draw;
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

#[allow(clippy::duplicate_mod)] // each includer names its own
#[path = "../../tests/all/support/made.rs"]
mod made;

pub(super) fn tape(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |&(func, arg, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "test trap.c:0".into(),
    };
    w.attach_tape(draws.iter().map(draw).collect());
}

/// The hero alone in an empty lit room; the square east of her.
pub(super) fn world() -> (SimulationWorld, Coord) {
    let mut w = SimulationWorld::new_with_seed(1);
    w.arena.actors.retain(|id, _| id == w.player_id);
    w.level.traps.clear();
    let here = w.level.rooms[0].center();
    w.arena.actors[w.player_id].coord = here;
    w.level.rooms[0].is_dark = false;
    let east = Coord::new_unchecked(here.x + 1, here.y);
    w.level.set_tile(here, Tile::Room);
    w.level.set_tile(east, Tile::Room);
    (w, east)
}

pub(super) fn monster(w: &mut SimulationWorld, m: M, at: Coord) -> ActorId {
    let ptr = w.species_index(m);
    let flags = MmFlags(MmFlags::NO_MINVENT.0 | MmFlags::NOGRP.0);
    w.makemon(ptr, Some(at), flags, &mut Vec::new()).unwrap()
}

pub(super) fn said(events: &[GameEvent]) -> Vec<&str> {
    let lines = events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.as_str()),
        _ => None,
    });
    lines.collect()
}

// C: trap.c:1030 set_utrap, 1045 reset_utrap; polyself.c:131 float_vs_flight
#[test]
fn a_bear_trap_holds_down_who_levitates_and_a_pit_does_not() {
    let (mut w, _) = world();
    w.hero_props.get_mut(Prop::Levitation).intrinsic = 50;
    assert!(w.levitation());
    w.set_utrap(3, UTrapType::Pit);
    assert!(w.levitation());
    w.set_utrap(3, UTrapType::BearTrap);
    assert!(!w.levitation());
    w.reset_utrap(false, &mut Vec::new());
    assert!(w.levitation());
    assert_eq!((w.plight.utrap, w.plight.utraptype), (0, UTrapType::None));
    // the same for a flyer, who is told that she flies again
    w.hero_props.get_mut(Prop::Levitation).intrinsic = 0;
    w.hero_props.get_mut(Prop::Flying).intrinsic = 1 << 26;
    w.set_utrap(3, UTrapType::Web);
    assert!(!w.flying());
    let mut e = Vec::new();
    w.reset_utrap(true, &mut e);
    assert_eq!(said(&e), ["You can fly."]);
}

// C: trap.c:6552 conjoined_pits, 6648 uteetering_at_seen_pit, 6660
// uescaped_shaft; xdir, ydir: the east is 4, the west 0
#[test]
fn joined_pits_and_the_edge_of_one() {
    let (mut w, east) = world();
    let here = w.hero_coord();
    let pit = |c, joins| TrapRecord {
        vl: TrapVl::Conjoined(joins),
        ..TrapRecord::new(TrapType::Pit, c)
    };
    w.level.traps.insert(here, pit(here, 1 << 4));
    w.level.traps.insert(east, pit(east, 1));
    assert!(w.conjoined_pits(east, here, false));
    assert!(!w.conjoined_pits(east, here, true), "she is in no pit");
    w.set_utrap(4, UTrapType::Pit);
    assert!(w.conjoined_pits(east, here, true));
    w.seetrap(here);
    assert!(!w.uteetering_at_seen_pit(here));
    w.set_utrap(0, UTrapType::None);
    assert!(w.uteetering_at_seen_pit(here));
    assert!(!w.uteetering_at_seen_pit(east));
    assert!(!w.uescaped_shaft(here));
    w.level.traps.insert(east, pit(east, 0));
    assert!(!w.conjoined_pits(east, here, false));
}

// C: trap.c:6668 delfloortrap
#[test]
fn a_floor_trap_lets_go_and_a_dart_trap_stays() {
    let (mut w, east) = world();
    let e = &mut Vec::new();
    let mon = monster(&mut w, M::JACKAL, east);
    assert!(w.maketrap(east, TrapType::BearTrap, e));
    w.arena.actors[mon].mon.mtrapped = true;
    assert!(w.delfloortrap(east, e));
    assert!(!w.arena.actors[mon].mon.mtrapped);
    assert!(w.trap_at(east).is_none());
    assert!(w.maketrap(east, TrapType::Dart, e));
    assert!(!w.delfloortrap(east, e));
    assert!(w.trap_at(east).is_some());
}

// C: trap.c:2783 immune_to_trap
#[test]
fn whom_a_trap_does_nothing_to() {
    use TrapImmune::{Clearly, Hidden, Not};
    let (mut w, east) = world();
    let hero = w.player_id;
    for (m, trap, immune) in [
        (M::JACKAL, TrapType::BearTrap, Clearly), // small
        (M::HORSE, TrapType::BearTrap, Not),
        (M::GIANT_BAT, TrapType::Pit, Clearly),
        (M::GIANT_BAT, TrapType::Arrow, Not),
        (M::HUMAN_ZOMBIE, TrapType::SleepingGas, Clearly),
        (M::CAVE_SPIDER, TrapType::Web, Clearly),
        (M::RED_DRAGON, TrapType::Fire, Clearly),
        (M::IRON_GOLEM, TrapType::Rust, Not),
        (M::JACKAL, TrapType::Rust, Clearly),
        (M::JACKAL, TrapType::Statue, Clearly),
        (M::JACKAL, TrapType::AntiMagic, Clearly),
        (M::JACKAL, TrapType::Teleport, Not),
        (M::JACKAL, TrapType::VibratingSquare, Clearly),
    ] {
        let mon = monster(&mut w, m, east);
        assert_eq!(w.immune_to_trap(mon, trap), immune, "{m:?} {trap:?}");
        w.arena.actors.remove(mon);
    }
    assert_eq!(w.immune_to_trap(hero, TrapType::SleepingGas), Not);
    w.hero_props.get_mut(Prop::SleepRes).intrinsic = 1 << 26;
    assert_eq!(w.immune_to_trap(hero, TrapType::SleepingGas), Hidden);
    assert_eq!(w.immune_to_trap(hero, TrapType::Statue), Not);
    // C wizard.c:106 mon_has_amulet reads minvent, which youmonst has not
    let mon = monster(&mut w, M::JACKAL, east);
    for (who, immune) in [(mon, Clearly), (hero, Not)] {
        let amulet = w.mksobj(K::AMULET_OF_YENDOR, false, false);
        w.arena.set_location(amulet, ItemLocation::CarriedBy(who));
        assert_eq!(w.immune_to_trap(who, TrapType::Teleport), immune);
        assert_eq!(w.immune_to_trap(who, TrapType::LevelTeleport), immune);
    }
}

// C: trap.c:6711 thitm: AC 7 + level 8 > 14 misses, 15 > 14 hits
#[test]
fn a_trap_hits_or_misses() {
    let (mut w, east) = world();
    let mon = monster(&mut w, M::JACKAL, east);
    let arrow = w.t_missile(K::ARROW, east);
    w.arena.items[arrow].enchantment = 0;
    assert_eq!(w.arena.items[arrow].quantity, 1);
    let ac = w.find_mac(mon);
    let hit = TrapHit {
        tlev: 8,
        ..TrapHit::default()
    };
    let hp = w.arena.actors[mon].hp;
    let mut e = Vec::new();
    // C: strike = (find_mac(mon) + tlev + obj->spe <= rnd(20))
    tape(&mut w, &[("rnd", 20, i64::from(ac + 8 - 1))]);
    assert!(!w.thitm(mon, Some(arrow), hit, &mut e));
    assert_eq!(said(&e), ["The jackal is almost hit by an arrow!"]);
    assert_eq!(w.arena.actors[mon].hp, hp);
    assert_eq!(w.arena.items[arrow].location, ItemLocation::Floor(east));
    // a sure hit draws nothing, and the missile stays
    w.arena.actors[mon].hp = 30;
    let sure = TrapHit {
        d_override: 7,
        ..TrapHit::default()
    };
    tape(&mut w, &[]);
    let mut e = Vec::new();
    assert!(!w.thitm(mon, None, sure, &mut e));
    assert_eq!((w.arena.actors[mon].hp, said(&e).len()), (23, 0));
}

// C: trap.c:3726 m_easy_escape_pit
#[test]
fn huge_ones_and_pit_fiends_climb_out_with_ease() {
    let (mut w, east) = world();
    for (m, easy) in [
        (M::PIT_FIEND, true),
        (M::RED_DRAGON, true),
        (M::HORSE, false),
    ] {
        let mon = monster(&mut w, m, east);
        assert_eq!(w.m_easy_escape_pit(mon), easy, "{m:?}");
        w.arena.actors.remove(mon);
    }
}

// C: trap.c:3063 trapnote
#[test]
fn a_board_squeaks_its_note() {
    let board = |n| TrapRecord {
        vl: TrapVl::Tnote(n),
        ..TrapRecord::new(TrapType::SqueakyBoard, Coord::new_unchecked(5, 5))
    };
    assert_eq!(super::make::trapnote(&board(0), false), "a C note");
    assert_eq!(super::make::trapnote(&board(3), false), "an E flat");
    assert_eq!(super::make::trapnote(&board(11), true), "B note");
}

// C: trap.c:4976 back_on_ground
#[test]
fn back_on_the_ground_she_is_told_where() {
    let (mut w, _) = world();
    let here = w.hero_coord();
    let was_moat = false;
    for (tile, line) in [
        (Tile::Room, "You are back on solid ground."),
        (Tile::Ice { was_moat }, "You are back on solid ice."),
        (Tile::drawbridge_of(true, 3), "You are back on a bridge."),
        (Tile::Stairs { up: true }, "You are back on the stairs."),
        (Tile::Air, "You are back in the air."),
        (Tile::Cloud, "You are back in a cloud."),
    ] {
        w.level.set_tile(here, tile);
        let mut e = Vec::new();
        w.back_on_ground(false, &mut e);
        assert_eq!(said(&e), [line]);
    }
    w.level.set_tile(here, Tile::Pool);
    let mut e = Vec::new();
    w.rescued_from_terrain(crate::end::EndHow::Drowning, &mut e);
    assert_eq!(said(&e), ["You find yourself on top of water."]);
}

// C: dungeon.c Can_dig_down, has_ceiling; hack.c invocation_pos; trap.c
// clamp_hole_destination
#[test]
fn where_the_dungeon_ends() {
    let (mut w, east) = world();
    assert!(w.can_dig_down() && w.can_fall_thru() && w.has_ceiling());
    w.level.flags.hardfloor = true;
    assert!(!w.can_dig_down());
    w.level.flags.hardfloor = false;
    // the vibrating square's level, the one above the sanctum
    made::stand_at(&mut w, "sanctum");
    let sanctum = w.depth;
    w.depth -= 1;
    w.vibrating_square = Some(east);
    assert!(w.invocation_pos(east) && !w.invocation_pos(w.hero_coord()));
    assert!(!w.can_dig_down() && !w.is_botlevel());
    assert_eq!(
        w.clamp_hole_destination((BranchId::Gehennom, sanctum)),
        sanctum - 1
    );
    // the quest's middle level stops a fall until she has been there
    let (quest, locate) = made::level_called(&w, "Val-loca");
    (w.current_branch, w.depth) = (quest, 1);
    let goal = made::level_called(&w, "Val-goal").1;
    assert_eq!(w.clamp_hole_destination((quest, goal)), locate);
    w.depth = locate;
    // C dunlev_reached, which `goto_level` records
    w.dungeon.dungeons[quest as usize].dunlev_ureached = locate as i16;
    assert_eq!(w.clamp_hole_destination((quest, goal)), goal);
    w.current_branch = BranchId::ElementalPlanes;
    assert!(!w.has_ceiling());
}

// C: trap.c:442 hole_destination, clamp_hole_destination. Sokoban is entered
// on its lowest level, C's dunlev 4: a hole leads down to it.
#[test]
fn a_hole_in_sokoban_leads_toward_its_entry() {
    let (mut w, _) = world();
    made::stand_on(&mut w, BranchId::Sokoban, 1);
    for (depth, draws, dlevel) in [
        (2, &[1][..], 3),
        (2, &[0, 1], 4),
        (2, &[0, 0], 4),
        (3, &[0], 4),
        (4, &[], 4),
    ] {
        w.depth = depth;
        let draws: Vec<_> = draws.iter().map(|&d| ("rn2", 4, d)).collect();
        tape(&mut w, &draws);
        let dst = (BranchId::Sokoban as i16, dlevel);
        assert_eq!(w.hole_destination(), dst, "from {depth}: {draws:?}");
        assert_eq!(w.tape_left(), 0);
    }
    assert_eq!(w.clamp_hole_destination((BranchId::Sokoban, 3)), 3);
}

// C: teleport.c random_teleport_level: 1 + rn2(cur + 3 - 1), past the current
// depth, and no deeper than Sokoban's entry, `soko4` at depth 9
#[test]
fn a_random_level_teleport_in_sokoban_is_bound_by_its_entry() {
    for (level, draws, depth) in [
        (4, &[("rn2", 5, 1), ("rn2", 11, 1)][..], 2),
        (4, &[("rn2", 5, 1), ("rn2", 11, 8), ("rnd", 3, 2)], 7),
        (3, &[("rn2", 5, 1), ("rn2", 10, 7)], 9),
        (3, &[("rn2", 5, 1), ("rn2", 10, 9)], 9),
    ] {
        let (mut w, _) = world();
        made::stand_on(&mut w, BranchId::Sokoban, level);
        tape(&mut w, draws);
        assert_eq!(w.random_teleport_level(), depth, "{level}: {draws:?}");
        assert_eq!(w.tape_left(), 0);
    }
}

// C: sp_lev.c:3774 level_flags "hardfloor" of dat/valley.lua, sanctum.lua,
// *-strt.lua, *-loca.lua (not Mon and Rog), soko4-*.lua; dungeon.c Can_dig_down
#[test]
fn the_floor_of_a_special_level_is_hard() {
    use nethacked_data::RoleId::{Monk, Rogue, Valkyrie};
    // of the level: "x-strt" is the Quest's of the role
    for (name, below, role, hard) in [
        ("valley", 0, Valkyrie, true),
        ("valley", 1, Valkyrie, false),
        ("sanctum", 0, Valkyrie, true),
        ("wizard1", 0, Valkyrie, true),
        ("x-strt", 0, Valkyrie, true),
        ("x-strt", 0, Monk, true),
        ("x-loca", 0, Valkyrie, true),
        ("x-loca", 0, Monk, false),
        ("x-loca", 0, Rogue, false),
        ("x-goal", 0, Valkyrie, false),
        ("soko1", 0, Valkyrie, false),
        ("soko4", 0, Valkyrie, true),
        ("minend", 0, Valkyrie, false),
        ("oracle", 0, Valkyrie, false),
        ("tower1", 0, Valkyrie, true),
        ("earth", 0, Valkyrie, true),
    ] {
        let config = crate::CharacterConfig {
            role,
            ..Default::default()
        };
        let mut w = SimulationWorld::new_with_character(1, config);
        made::stand_at(&mut w, name);
        w.depth += below;
        let (branch, depth) = (w.current_branch, w.depth);
        w.unpack_or_generate_level(branch, depth);
        let at = (name, below, role);
        assert_eq!(w.level.flags.hardfloor, hard, "{at:?}");
        assert!(!(hard && w.can_dig_down()), "{at:?}");
    }
}

// C: dbridge.c is_moat, is_drawbridge_wall, find_drawbridge, db_under_typ
#[test]
fn a_doorway_beside_a_drawbridge_is_its_portcullis() {
    let (mut w, east) = world();
    let here = w.hero_coord();
    w.level.set_tile(east, Tile::drawbridge_of(false, 3));
    let state = DoorState::NoDoor;
    let trapped = false;
    w.level.set_tile(here, Tile::Door { state, trapped });
    assert_eq!(w.is_drawbridge_wall(here), Some(Direction::East));
    assert_eq!(w.is_drawbridge_wall(east), None);
    assert_eq!(w.find_drawbridge(here), Some(east));
    assert_eq!(w.find_drawbridge(east), Some(east));
    assert_eq!(w.db_under_typ(east), Some(Tile::Moat));
    assert!(w.level.get_tile(east).is_moat());
    w.level.set_tile(east, Tile::Room);
    assert_eq!(w.find_drawbridge(here), None);
}

// C: mkmaze.c set_levltyp, set_levltyp_lit
#[test]
fn a_square_changes_with_its_light_and_its_ice() {
    use crate::object_timers::{ObjectTimerKind, ObjectTimerTarget};
    use crate::terrain::SetLit;
    let (mut w, at) = world();
    w.level.set_lit(at, false);
    assert!(!w.level.lit_at(at));
    assert!(w.set_levltyp(at, Tile::Lava));
    assert!(w.level.lit_at(at), "lava shines");
    assert!(w.set_levltyp_lit(at, Tile::Corr, SetLit::To(false)));
    assert!(!w.level.lit_at(at));
    let was_moat = false;
    assert!(w.set_levltyp(at, Tile::Ice { was_moat }));
    let spot = ObjectTimerTarget::Spot(at);
    let melts = ObjectTimerKind::MeltIceAway;
    w.start_object_timer(spot, melts, 9).unwrap();
    assert_eq!(w.spot_time_left(at, melts), 9);
    assert!(w.set_levltyp(at, Tile::Pool));
    assert_eq!(w.spot_time_left(at, melts), 0);
    w.level.set_tile(at, Tile::Stairs { up: true });
    assert!(!w.set_levltyp(at, Tile::Room));
}
