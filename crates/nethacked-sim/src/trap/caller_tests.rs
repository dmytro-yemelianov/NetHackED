//! What the hero and the monsters notice of the traps' helpers where C calls
//! them: the expected lines are C's.

use nethacked_arena::ItemLocation;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{MonSelfTouch, SelfTouch};
use nethacked_types::{BranchId, DoorState, Tile, TrapType};

use super::tests::{monster, said, tape, world};
use crate::actions::stairs::Arrival;
use crate::end::EndHow;
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

#[allow(clippy::duplicate_mod)] // each includer names its own
#[path = "../../tests/all/support/made.rs"]
mod made;

fn corpse_of(w: &mut SimulationWorld, m: M) -> nethacked_arena::ItemId {
    let id = w.mksobj(K::CORPSE, false, false);
    let mndx = w.species_index(m);
    let place = w.birthplace();
    w.set_corpsenm(id, mndx, place);
    id
}

// C: engrave.c:187 can_reach_floor, hack.c:3849 pickup_checks
#[test]
fn she_cannot_reach_down_a_pit_or_a_hole() {
    let (mut w, _) = world();
    let here = w.hero_coord();
    for (typ, line) in [
        (
            TrapType::Pit,
            Some("You cannot reach the bottom of the pit."),
        ),
        // only `can_reach_floor(TRUE)` minds a hole
        (TrapType::Hole, None),
        (TrapType::BearTrap, None),
    ] {
        w.maketrap(here, typ, &mut Vec::new());
        w.level.traps.get_mut(&here).unwrap().tseen = true;
        assert_eq!(
            w.can_reach_floor(true),
            typ == TrapType::BearTrap,
            "{typ:?}"
        );
        assert!(w.can_reach_floor(false));
        assert_eq!(w.cannot_reach_floor_line().as_deref(), line, "{typ:?}");
        w.deltrap(here, &mut Vec::new());
    }
    w.maketrap(here, TrapType::TrapDoor, &mut Vec::new());
    w.hero_props.get_mut(Prop::Levitation).intrinsic = 50;
    let line = w.cannot_reach_floor_line();
    assert_eq!(line.as_deref(), Some("You cannot reach the trap door."));
}

// C: lock.c:903-913 doopen_indir, trap.c b_trapped
#[test]
fn a_booby_trapped_door_goes_off_and_is_gone() {
    let (mut w, east) = world();
    let state = DoorState::Closed;
    w.level.set_tile(
        east,
        Tile::Door {
            state,
            trapped: true,
        },
    );
    let hp = w.arena.actors[w.player_id].hp;
    let mut lines = Vec::new();
    while matches!(
        w.level.get_tile(east),
        Tile::Door {
            state: DoorState::Closed,
            ..
        }
    ) {
        lines = w.handle_open_door(east);
    }
    let kaboom = "KABOOM!!  The door was booby-trapped!";
    assert!(said(&lines).contains(&kaboom), "{lines:?}");
    let state = DoorState::NoDoor;
    assert_eq!(
        *w.level.get_tile(east),
        Tile::Door {
            state,
            trapped: false
        }
    );
    assert!(w.arena.actors[w.player_id].hp < hp);
    assert!(w.hero.afflictions.transient.stunned > 0);
}

// C: lock.c:843-846, 1009-1012; pager.c:757
#[test]
fn a_drawbridge_is_not_worked_by_hand() {
    let (mut w, east) = world();
    for (open, to_open, to_close) in [
        (
            true,
            "The drawbridge is already open.",
            "There is no obvious way to close the drawbridge.",
        ),
        (
            false,
            "There is no obvious way to open the drawbridge.",
            "The drawbridge is already closed.",
        ),
    ] {
        w.level.set_tile(east, Tile::drawbridge_of(open, 3));
        assert_eq!(said(&w.handle_open_door(east)), [to_open]);
        assert_eq!(said(&w.handle_close_door(east)), [to_close]);
    }
    // C is_pool, SURFACE_AT: a raised bridge is its moat
    assert!(w.is_pool(east) && w.surface(east) == "water");
    let state = DoorState::NoDoor;
    w.level.set_tile(
        w.hero_coord(),
        Tile::Door {
            state,
            trapped: false,
        },
    );
    w.level.set_tile(east, Tile::drawbridge_of(true, 3));
    let feature = w.dfeature_at(w.hero_coord());
    assert_eq!(feature.as_deref(), Some("open drawbridge portcullis"));
}

// C: eat.c:3430 newuhs, trap.c:3883 selftouch
#[test]
fn a_fainting_hero_falls_on_the_corpse_she_wields() {
    for (levitates, stoned) in [(false, true), (true, false)] {
        let (mut w, _) = world();
        w.worn.uarmg = None;
        let corpse = corpse_of(&mut w, M::COCKATRICE);
        w.worn.uwep = Some(corpse);
        w.arena
            .set_location(corpse, ItemLocation::CarriedBy(w.player_id));
        w.hero_props.get_mut(Prop::Levitation).intrinsic = 50 * u32::from(levitates);
        w.player_nutrition = -1;
        let mut events = Vec::new();
        w.newuhs(3, true, &mut events); // from Weak
        let touched = "Falling, you touch the cockatrice corpse.";
        assert_eq!(said(&events).contains(&touched), stoned, "{events:?}");
        let how = w.game_end().map(|end| end.how);
        assert_eq!(how, stoned.then_some(EndHow::Stoning));
    }
}

// The Ukrainian lines hold no English lead-in.
#[test]
fn who_touches_a_corpse_reads_it_in_her_language() {
    let latin = |line: &str| line.chars().any(|c| c.is_ascii_alphabetic());
    let (mut w, east) = world();
    w.set_locale(nethacked_types::Locale::Uk);
    let mon = monster(&mut w, M::HILL_ORC, east);
    let hers = corpse_of(&mut w, M::COCKATRICE);
    w.arena.set_location(hers, ItemLocation::CarriedBy(mon));
    w.arena.actors[mon].mon.mw = Some(hers);
    let mut events = Vec::new();
    let why = Some(MonSelfTouch::NoLongerResistant);
    w.mselftouch(mon, why, false, &mut events);
    assert!(said(&events)[0].starts_with("Втративши стійкість"));
    assert!(!latin(said(&events)[0]), "{events:?}");
    w.worn.uarmg = None;
    let corpse = corpse_of(&mut w, M::COCKATRICE);
    w.arena
        .set_location(corpse, ItemLocation::CarriedBy(w.player_id));
    w.worn.uwep = Some(corpse);
    let mut events = Vec::new();
    w.selftouch(SelfTouch::Falling, &mut events);
    assert!(said(&events)[0].starts_with("Падаючи, ви торкаєтеся"));
    assert!(!latin(said(&events)[0]), "{events:?}");
}

// C: detect.c:1589 cvt_sdoor_to_door, lock.c:1120 doorlock
#[test]
fn a_secret_door_keeps_its_trap_when_it_is_found() {
    let (mut w, east) = world();
    let sdoor = |locked, trapped| Tile::SecretDoor { locked, trapped };
    for (locked, state) in [(false, DoorState::Closed), (true, DoorState::Locked)] {
        for trapped in [false, true] {
            w.level.set_tile(east, sdoor(locked, trapped));
            w.cvt_sdoor_to_door(east);
            assert_eq!(*w.level.get_tile(east), Tile::Door { state, trapped });
        }
    }
    // D_NODOOR of the Rogue level has no trap
    made::stand_at(&mut w, "rogue");
    w.level.set_tile(east, sdoor(true, true));
    w.cvt_sdoor_to_door(east);
    let (state, trapped) = (DoorState::NoDoor, false);
    assert_eq!(*w.level.get_tile(east), Tile::Door { state, trapped });
    w.current_branch = BranchId::DungeonsOfDoom;
    // striking: the trap goes off, and leaves no door where a plain one breaks
    let wand = w.mksobj(K::WAN_STRIKING, false, false);
    for (trapped, state) in [(true, DoorState::NoDoor), (false, DoorState::Broken)] {
        w.level.set_tile(east, sdoor(true, trapped));
        assert!(w.doorlock(wand, east, &mut Vec::new()));
        let trapped = false;
        assert_eq!(*w.level.get_tile(east), Tile::Door { state, trapped });
    }
}

// C: dothrow.c:805 hurtle_step, rm.h IS_TREE
#[test]
fn a_hero_who_flies_into_a_tree_bumps_into_a_tree() {
    let tree = Tile::Tree {
        looted: false,
        swarm: false,
    };
    let wall = Tile::VWALL;
    for (tile, arboreal, what) in [
        (tree, false, "bumping into a tree"),
        (Tile::Stone, true, "bumping into a tree"),
        (Tile::Stone, false, "bumping into a wall"),
        (wall, true, "bumping into a wall"),
    ] {
        let (mut w, east) = world();
        w.level.set_tile(east, tile.clone());
        w.level.flags.arboreal = arboreal;
        w.arena.actors[w.player_id].hp = 1;
        w.hurtle(1, 0, 2, true, &mut Vec::new());
        let end = w.game_end().expect("a bump of 2 or more");
        assert!(format!("{end:?}").contains(what), "{tile:?}: {end:?}");
    }
}

// C: hack.c:3959 lookaround, rm.h IS_AIR and IS_SOFT
#[test]
fn a_run_passes_air_and_clouds_and_nothing_breaks_there() {
    for (tile, passes) in [
        (Tile::Air, true),
        (Tile::Cloud, true),
        (
            Tile::Grave {
                disturbed: false,
                empty: false,
            },
            false,
        ),
    ] {
        let (mut w, east) = world();
        for (dx, dy) in [(0, 0), (1, 0), (2, 0), (0, 2), (1, 2), (2, 2), (0, 1)] {
            let c = nethacked_types::Coord::new_unchecked(east.x - 2 + dx, east.y - 1 + dy);
            w.level.set_tile(c, Tile::Room);
        }
        let ahead = nethacked_types::Coord::new_unchecked(east.x, east.y - 1);
        w.level.set_tile(ahead, tile.clone());
        w.move_ctx.run = 2;
        let mut way = crate::run::UDir::of(nethacked_types::Direction::East);
        w.lookaround(&mut way, &mut Vec::new());
        assert_eq!(w.move_ctx.run == 2, passes, "{tile:?}");
        assert_eq!(crate::throw::flight::is_soft(&tile), passes, "{tile:?}");
    }
}

// C: mon.c:5486 newcham, trap.c:3913 mselftouch
#[test]
fn a_new_shape_does_not_hold_a_cockatrice_corpse() {
    let (mut w, east) = world();
    let mon = monster(&mut w, M::XORN, east); // resists stoning
    let corpse = corpse_of(&mut w, M::COCKATRICE);
    w.arena.set_location(corpse, ItemLocation::CarriedBy(mon));
    w.arena.actors[mon].mon.mw = Some(corpse);
    let to = w.species_index(M::HUMAN_ZOMBIE);
    let mut events = Vec::new();
    let orc = w.species_index(M::HILL_ORC).or(to);
    w.newcham(mon, orc, 0, true, &mut events);
    assert!(w.arena.actors.get(mon).is_none_or(|m| m.hp == 0));
    let text = said(&events).join("\n");
    assert!(text.contains("No longer petrify-resistant, "), "{text}");
}

// C: teleport.c:487 teleds, do.c:1618 goto_level
#[test]
fn who_leaves_the_square_leaves_its_trap() {
    let (mut w, east) = world();
    w.set_utrap(5, UTrapType::BearTrap);
    w.teleds(east, &mut Vec::new());
    assert_eq!((w.plight.utrap, w.plight.utraptype), (0, UTrapType::None));
    w.set_utrap(5, UTrapType::Web);
    // C: do.c:1501, no level is deeper than its dungeon's last
    made::made(&mut w);
    w.goto_level_by(
        BranchId::GnomishMines,
        99,
        Arrival {
            at_stairs: true,
            ..Arrival::default()
        },
        &mut Vec::new(),
    );
    assert_eq!((w.plight.utrap, w.plight.utraptype), (0, UTrapType::None));
    assert_eq!(w.depth, w.dunlevs_in_dungeon(BranchId::GnomishMines));
}

// C: trap.c:3940 float_up
#[test]
fn she_floats_out_of_a_pit() {
    let (mut w, _) = world();
    w.set_utrap(5, UTrapType::Pit);
    w.hero_props.get_mut(Prop::Levitation).intrinsic = 50;
    let mut events = Vec::new();
    w.float_up(&mut events);
    assert_eq!(said(&events)[0], "You float up, out of the pit!");
    assert_eq!(w.plight.utrap, 0);
}

// C: mon.c:4672 restrap, 2135 m_in_air
#[test]
fn nobody_hides_on_a_ceiling_the_planes_do_not_have() {
    let (mut w, east) = world();
    let mon = monster(&mut w, M::IRON_PIERCER, east);
    w.arena.actors[mon].mon.mundetected = true;
    assert!(w.m_in_air(mon));
    w.current_branch = BranchId::ElementalPlanes;
    assert!(!w.m_in_air(mon));
    w.arena.actors[mon].mon.mundetected = false;
    w.level.rooms[0].is_dark = true;
    w.hero.afflictions.transient.blinded = 50;
    tape(&mut w, &[("rn2", 3, 0)]);
    assert!(!w.restrap(mon));
    assert!(!w.arena.actors[mon].mon.mundetected);
}
