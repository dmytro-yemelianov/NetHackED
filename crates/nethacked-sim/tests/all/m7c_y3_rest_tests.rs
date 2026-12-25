//! Card Y3 of M7c: the small gaps the markers of M7 named one by one.

use nethacked_arena::ItemLocation;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, RoleId, WornMask};
use nethacked_sim::wish::Wished;
use nethacked_sim::{ActionAst, Buc, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{Coord, Direction, DoorState, Tile};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index, lines, new_object};
use walk::{at, spawn};

fn has(said: &[String], line: &str) -> bool {
    said.iter().any(|l| l == line)
}

fn hit_points(w: &mut SimulationWorld, hp: u32) {
    let pid = w.player_id;
    w.arena.actors[pid].hp = hp;
    w.arena.actors[pid].max_hp = hp;
}

// C: potion.c peffect_acid
#[test]
fn a_quaffed_acid_burns() {
    let mut w = hero();
    hit_points(&mut w, 100);
    let acid = carry_spe(&mut w, K::POT_ACID, Buc::Uncursed, 0);
    let quaff = ActionAst::Quaff(Some(index(&w, acid)));
    act(&mut w, quaff);
    let hurt = 100 - w.arena.actors[w.player_id].hp;
    assert!((1..=8).contains(&hurt), "d(1,8): {hurt}");
}

// C: hack.c domove_attackmon_at (displaceu), domove_core
#[test]
fn a_displacer_beast_swaps_places_with_who_walks_into_it() {
    let mut swaps = 0;
    for seed in 0..20 {
        let mut w = hero();
        hit_points(&mut w, 100);
        let beast = spawn(&mut w, M::DISPLACER_BEAST, at(11, 5));
        w.arena.actors[beast].hp = 500;
        let m = &mut w.arena.actors[beast].mon;
        (m.mux, m.muy) = (10, 5);
        one_hero::dice(&mut w, seed);
        let said = act(&mut w, ActionAst::Move(Direction::East));
        if has(&said, "The displacer beast swaps places with you...") {
            swaps += 1;
            assert_eq!(w.hero_coord(), at(11, 5));
        }
    }
    assert!((4..=16).contains(&swaps), "one in two: {swaps}");
}

// C: teleport.c u_teleport_mon; makemon.c noteleport_level
#[test]
fn a_wand_of_stasis_holds_who_would_be_teleported() {
    let mut w = hero();
    let newt = spawn(&mut w, M::NEWT, at(11, 5));
    w.level.flags.stasis_until = w.scheduler.turn as i64 + 5;
    let mut events = Vec::new();
    assert!(!w.u_teleport_mon(newt, true, &mut events));
    assert_eq!(w.arena.actors[newt].coord, at(11, 5));
    let said = lines(&events);
    let line = "A mysterious force prevents you teleporting the newt!";
    assert!(has(&said, line), "{said:?}");
}

// C: mon.c see_monster_closeup
#[test]
fn a_tourist_learns_from_the_first_photograph_of_a_kind() {
    let mut w = hero();
    w.role_id = Some(RoleId::Tourist);
    w.startingpet_mid = 77;
    let ant = spawn(&mut w, M::GIANT_ANT, at(11, 5));
    let other = spawn(&mut w, M::GIANT_ANT, at(9, 5));
    let before = w.progress.exp;
    w.see_monster_closeup(ant, true, &mut Vec::new());
    let learnt = w.progress.exp - before;
    assert!(learnt > 0);
    w.see_monster_closeup(other, true, &mut Vec::new());
    assert_eq!(w.progress.exp - before, learnt, "only once for each kind");
}

// C: lock.c doopen_indir: `if (u_at(cc.x, cc.y) ...) return doloot()`
#[test]
fn opening_ones_own_square_loots_the_box_there() {
    let mut w = hero();
    let here = w.hero_coord();
    new_object(
        &mut w,
        K::LARGE_BOX,
        ItemLocation::Floor(here),
        Buc::Uncursed,
        0,
    );
    let said = act(&mut w, ActionAst::OpenDoor(here));
    assert!(has(&said, "The large box is empty."), "{said:?}");
}

// C: objnam.c readobjnam: ZOMBIFY_MON
#[test]
fn a_wished_zombifying_corpse_rises() {
    let mut w = hero();
    let Wished::Object(corpse) = w.readobjnam(Some("zombifying human corpse"), true) else {
        panic!("a corpse");
    };
    let body = ObjectTimerTarget::Active(corpse);
    let mut timers = w.object_timers.entries().iter();
    assert!(timers.any(|t| t.target == body && t.kind == ObjectTimerKind::ZombifyMon));
}

// C: sit.c rndcurse; mkobj.c curse: drop_uswapwep
#[test]
fn a_curse_makes_her_drop_the_second_weapon() {
    let mut w = hero();
    let long = carry_spe(&mut w, K::LONG_SWORD, Buc::Cursed, 0);
    let short = carry_spe(&mut w, K::SHORT_SWORD, Buc::Uncursed, 0);
    w.setworn(Some(long), WornMask::W_WEP);
    w.set_uswapwep(Some(short));
    w.set_twoweap(true);
    let mut said = Vec::new();
    for _ in 0..20 {
        let mut events = Vec::new();
        w.rndcurse(&mut events);
        said.extend(lines(&events));
    }
    assert_eq!(w.uswapwep(), None, "{said:?}");
    assert!(matches!(
        w.arena.items[short].location,
        ItemLocation::Floor(_)
    ));
}

// C: hack.c doorless_door: Is_rogue_level
#[test]
fn an_empty_doorway_takes_a_diagonal_step_unless_on_the_rogue_level() {
    let mut w = hero();
    let doorway = Tile::Door {
        state: DoorState::NoDoor,
        trapped: false,
    };
    w.level.set_tile(at(11, 6), doorway);
    act(&mut w, ActionAst::Move(Direction::SouthEast));
    assert_eq!(w.hero_coord(), Coord::new_unchecked(11, 6));
    let mut w = hero();
    let doorway = Tile::Door {
        state: DoorState::NoDoor,
        trapped: false,
    };
    w.level.set_tile(at(11, 6), doorway);
    w.dungeon.topology.rogue_level = w.u_uz();
    act(&mut w, ActionAst::Move(Direction::SouthEast));
    assert_eq!(w.hero_coord(), at(10, 5));
}
