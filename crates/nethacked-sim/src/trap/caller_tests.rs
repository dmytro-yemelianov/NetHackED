//! What the hero and the monsters notice of the traps' helpers where C calls
//! them: the expected lines are C's.

use nethacked_arena::ItemLocation;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_types::{BranchId, DoorState, Tile, TrapType};

use super::tests::{monster, said, tape, world};
use crate::end::EndHow;
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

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
        w.level.set_tile(east, Tile::Drawbridge { open });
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
    w.level.set_tile(east, Tile::Drawbridge { open: true });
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
    w.goto_level(BranchId::GnomishMines, 99, true, &mut Vec::new());
    assert_eq!((w.plight.utrap, w.plight.utraptype), (0, UTrapType::None));
    assert_eq!(
        w.depth,
        super::super::terrain::dunlevs_in_dungeon(BranchId::GnomishMines)
    );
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
    w.current_branch = BranchId::AstralPlane;
    assert!(!w.m_in_air(mon));
    w.arena.actors[mon].mon.mundetected = false;
    w.level.rooms[0].is_dark = true;
    w.hero.afflictions.transient.blinded = 50;
    tape(&mut w, &[("rn2", 3, 0)]);
    assert!(!w.restrap(mon));
    assert!(!w.arena.actors[mon].mon.mundetected);
}
