//! The webs, and what else holds the hero, against C trap.c and hack.c where
//! no trace goes. The draws are the tape's.

use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_types::{Coord, Direction, Tile, TrapType};

use super::effects::{TRAP_CAUGHT_MON, TRAP_EFFECT_FINISHED};
use super::pit_tests::{on_trap, springs, turns_into};
use super::tests::{monster, said, tape, world};
use crate::events::GameEvent;
use crate::mtrap::mintrapflags::{FORCETRAP, NOWEBMSG, NO_TRAP_FLAGS};
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

fn wields(w: &mut SimulationWorld, otyp: K, artifact: Option<&str>) {
    let id = w.mksobj(otyp, false, false);
    w.arena.items[id].artifact_id = artifact.map(String::from);
    w.arena.items[id].quantity = 1;
    let carried = nethacked_arena::ItemLocation::CarriedBy(w.player_id);
    w.arena.set_location(id, carried);
    w.worn.uwep = Some(id);
}

// C: trap.c:982-1012 mu_maybe_destroy_web, 2121-2131 trapeffect_web
#[test]
fn the_form_that_burns_dissolves_flows_or_walks() {
    let web = SimulationWorld::trapeffect_web;
    for (form, line, gone) in [
        (M::FIRE_ELEMENTAL, "You burn a spider web!", true),
        (M::OCHRE_JELLY, "You dissolve a spider web!", true),
        (M::FOG_CLOUD, "You flow through a spider web.", false),
        (M::GIANT_SPIDER, "There is a spider web here.", false),
    ] {
        let (mut w, here) = on_trap(TrapType::Web);
        turns_into(&mut w, form);
        let (lines, _) = springs(&mut w, (web, None, here, NO_TRAP_FLAGS), &[]);
        assert_eq!(lines, [line]);
        assert_eq!((w.trap_at(here).is_none(), w.plight.utrap), (gone, 0));
    }
}

// C: trap.c:2136-2201 trapeffect_web
#[test]
fn the_web_holds_the_weak_longer() {
    let web = SimulationWorld::trapeffect_web;
    let into = "You stumble into a spider web!";
    for (str, draw, tim) in [
        (3, Some(("rn2", 6, 5)), 11),
        (5, Some(("rn2", 6, 5)), 9),
        (8, Some(("rn2", 4, 3)), 7),
        (11, Some(("rn2", 4, 3)), 5),
        (14, Some(("rn2", 2, 1)), 3),
        (17, Some(("rnd", 2, 2)), 2),
        (18, None, 1),
    ] {
        let (mut w, here) = on_trap(TrapType::Web);
        w.progress.attr_base[0] = str;
        let draws: Vec<_> = draw.into_iter().collect();
        let (lines, _) = springs(&mut w, (web, None, here, NO_TRAP_FLAGS), &draws);
        assert_eq!(lines, [into]);
        let held = (w.plight.utrap, w.plight.utraptype);
        assert_eq!(held, (tim, UTrapType::Web), "strength {str}");
    }
    let (mut w, here) = on_trap(TrapType::Web);
    w.progress.attr_base[0] = 18;
    let (lines, _) = springs(&mut w, (web, None, here, FORCETRAP), &[]);
    assert_eq!(lines, ["You are caught by a spider web!"]);
    let (lines, _) = springs(&mut w, (web, None, here, NOWEBMSG), &[]);
    assert!(lines.is_empty());
}

// C: trap.c:2204-2272 trapeffect_web
#[test]
fn who_tears_a_web_and_who_is_caught() {
    let web = SimulationWorld::trapeffect_web;
    for (m, line, gone, ret) in [
        (M::GIANT_SPIDER, None, false, TRAP_EFFECT_FINISHED),
        (
            M::STONE_GIANT,
            Some("The stone giant tears through a spider web!"),
            true,
            0,
        ),
        (
            M::OWLBEAR,
            Some("The owlbear is caught in a spider web."),
            false,
            TRAP_CAUGHT_MON,
        ),
        (
            M::BALUCHITHERIUM,
            Some("The baluchitherium tears through a spider web!"),
            true,
            0,
        ),
        (
            M::ACID_BLOB,
            Some("The acid blob dissolves a spider web!"),
            true,
            0,
        ),
    ] {
        let (mut w, east) = world();
        w.maketrap(east, TrapType::Web, &mut Vec::new());
        let mon = monster(&mut w, m, east);
        let (lines, got) = springs(&mut w, (web, Some(mon), east, NO_TRAP_FLAGS), &[]);
        assert_eq!(lines.first().map(String::as_str), line);
        assert_eq!((w.trap_at(east).is_none(), got), (gone, ret), "{m:?}");
    }
    let (mut w, east) = world();
    w.maketrap(east, TrapType::Web, &mut Vec::new());
    let bear = monster(&mut w, M::BUGBEAR, east);
    w.hero.afflictions.transient.blinded = 50;
    let (lines, ret) = springs(&mut w, (web, Some(bear), east, NO_TRAP_FLAGS), &[]);
    assert_eq!(lines, ["You hear the roaring of a confused bear!"]);
    assert_eq!(ret, TRAP_CAUGHT_MON);
}

// C: hack.c:2020-2095 domove_fight_web; weapon.c:90 weapon_descr
#[test]
fn she_fights_a_web_she_has_seen() {
    let cant = |what: &str| format!("You can't cut a web with {what}!");
    for (otyp, artifact, roll, line, gone) in [
        (
            Some(K::ELVEN_DAGGER),
            Some("ART_STING"),
            19,
            "Sting cuts through the web!".into(),
            true,
        ),
        (
            Some(K::LONG_SWORD),
            Some("ART_FIRE_BRAND"),
            19,
            "Fire Brand burns through the web!".into(),
            true,
        ),
        (Some(K::MACE), None, 0, cant("a mace"), false),
        (Some(K::GRAPPLING_HOOK), None, 0, cant("a hook"), false),
        // obj.h is_blade: the skills from P_DAGGER to P_SABER, the axe's too
        (
            Some(K::AXE),
            None,
            0,
            "You cut through the web.".into(),
            true,
        ),
        (Some(K::ROCK), None, 0, cant("a stone"), false),
        (Some(K::CORPSE), None, 0, cant("a corpse"), false),
        (
            Some(K::LONG_SWORD),
            None,
            0,
            "You cut through the web.".into(),
            true,
        ),
        (
            Some(K::LONG_SWORD),
            None,
            19,
            "You hack ineffectually at some of the strands.".into(),
            false,
        ),
        (None, None, 0, "You punch through the web.".into(), true),
        (
            None,
            None,
            44,
            "You thrash ineffectually at some of the strands.".into(),
            false,
        ),
    ] {
        let (mut w, east) = world();
        w.progress.attr_base[0] = 10;
        w.worn.uwep = None;
        w.maketrap(east, TrapType::Web, &mut Vec::new());
        let mut events = Vec::new();
        assert!(!w.domove_fight_web(east, &mut events), "not seen yet");
        w.level.traps.get_mut(&east).unwrap().tseen = true;
        if let Some(otyp) = otyp {
            wields(&mut w, otyp, artifact);
        }
        let die = if otyp.is_some() {
            20
        } else {
            45 - 5 * bare_hands(&w)
        };
        tape(&mut w, &[("rn2", die, roll)]);
        assert!(w.domove_fight_web(east, &mut events));
        assert_eq!(said(&events), [line.as_str()]);
        assert_eq!(w.trap_at(east).is_none(), gone, "{line}");
    }
}

/// `max(P_SKILL(wtype), P_UNSKILLED) - 2` without a weapon.
fn bare_hands(w: &SimulationWorld) -> i64 {
    let skill = w.uwep_skill_type().unwrap();
    (w.hero.skills.level(skill) as i64).max(1) - 2
}

fn tries(w: &mut SimulationWorld, to: Coord, draws: &[(&str, i64, i64)]) -> (Vec<String>, bool) {
    tape(w, draws);
    let mut events = Vec::new();
    let moved = w.trapmove(to, None, &mut events);
    assert_eq!(w.tape_left(), 0);
    let lines = said(&events).into_iter().map(String::from).collect();
    w.event_log.extend(events);
    (lines, moved)
}

// C: hack.c:1550-1690 trapmove
#[test]
fn the_ways_out_of_what_holds_her() {
    let (mut w, east) = world();
    let here = w.hero_coord();
    let diagonal = Coord::new_unchecked(here.x + 1, here.y + 1);
    let caught = "You are caught in a bear trap.";
    wields(&mut w, K::ELVEN_DAGGER, Some("ART_STING"));
    let blade = w.worn.uwep.take().unwrap();
    w.set_utrap(2, UTrapType::BearTrap);
    assert_eq!(
        tries(&mut w, east, &[("rn2", 5, 1)]),
        (vec![caught.into()], false)
    );
    assert_eq!(w.plight.utrap, 2);
    assert_eq!(tries(&mut w, diagonal, &[]), (vec![], false), "Norep");
    let free = "You finally wriggle free.";
    assert_eq!(tries(&mut w, diagonal, &[]).0, [free]);
    assert_eq!(w.plight.utrap, 0);
    assert!(w.trapmove(east, None, &mut Vec::new()), "nothing holds her");

    w.set_utrap(2, UTrapType::Web);
    assert_eq!(tries(&mut w, east, &[]).0, ["You are stuck to the web."]);
    assert_eq!(tries(&mut w, east, &[]).0, ["You disentangle yourself."]);
    let sting = w.worn.uwep.replace(blade);
    assert!(sting.is_none());
    w.set_utrap(9, UTrapType::Web);
    assert_eq!(tries(&mut w, east, &[]).0, ["Sting cuts through the web!"]);
    assert_eq!(w.plight.utrap, 0);

    // the lava lets go only towards a square without any
    w.level.set_tile(east, Tile::Lava);
    w.set_utrap(0x101, UTrapType::Lava);
    assert_eq!(tries(&mut w, east, &[]).0, ["You are stuck in the lava."]);
    assert_eq!(w.plight.utrap, 0x101);
    let west = Coord::new_unchecked(here.x - 1, here.y);
    w.level.set_tile(west, Tile::Room);
    let edge = "You pull yourself to the edge of the lava.";
    assert_eq!(tries(&mut w, west, &[]).0, [edge]);
    assert_eq!(w.plight.utrap, 0);

    w.set_utrap(2, UTrapType::InFloor);
    assert_eq!(tries(&mut w, east, &[]).0, ["You are stuck in the floor."]);
    assert_eq!(tries(&mut w, east, &[]).0, [free]);
}

// C: trap.c:4188-4224 climb_pit, 3942-3969 float_up
#[test]
fn she_leaves_the_pit_as_her_form_does() {
    for (form, draws, line) in [
        (Some(M::XORN), vec![], "You ascend from the pit."),
        (Some(M::RAVEN), vec![("rn2", 2, 1)], "You fly from the pit."),
        (
            Some(M::STONE_GIANT),
            vec![("rn2", 2, 1)],
            "You crawl to the edge of the pit.",
        ),
        (None, vec![("rn2", 2, 1)], "You are still in a pit."),
    ] {
        let (mut w, _) = on_trap(TrapType::Pit);
        if let Some(form) = form {
            turns_into(&mut w, form);
        }
        w.set_utrap(5, UTrapType::Pit);
        tape(&mut w, &draws);
        let mut events = Vec::new();
        w.climb_pit(&mut events);
        assert_eq!(said(&events), [line]);
        assert_eq!(w.tape_left(), 0);
        assert_eq!(w.plight.utrap, if form.is_some() { 0 } else { 4 });
    }
    let slightly = "You float up slightly, but your leg is still stuck.";
    for (held, line) in [
        (UTrapType::Pit, "You float up, out of the pit!"),
        (UTrapType::BearTrap, slightly),
        (UTrapType::Web, slightly), // C compares with WEB, not with TT_WEB
        (
            UTrapType::InFloor,
            "Your body pulls upward, but your legs are still stuck.",
        ),
    ] {
        let (mut w, _) = world();
        w.set_utrap(3, held);
        w.hero_props.get_mut(Prop::Levitation).intrinsic = 50;
        let mut events = Vec::new();
        w.float_up(&mut events);
        assert_eq!(said(&events), [line]);
        assert_eq!(w.plight.utrap == 0, held == UTrapType::Pit);
    }
}

/// A step or an answer, and what is asked after it.
fn act(w: &mut SimulationWorld, action: ActionAst) -> (Vec<GameEvent>, Option<String>) {
    let events = w.step_player_action(action);
    (events, w.pending_question().map(|q| q.text))
}

// C: hack.c:2511-2586 avoid_trap_andor_region, 2826 domove_core
#[test]
fn she_is_asked_before_a_trap_she_knows() {
    let (mut start, east) = world();
    start.maketrap(east, TrapType::BearTrap, &mut Vec::new());
    let walk = ActionAst::Move(Direction::East);
    start.level.traps.get_mut(&east).unwrap().tseen = true;
    let (here, turn) = (start.hero_coord(), start.scheduler.turn);
    let energy = start.scheduler.hero_energy;
    let asks = |q: &Option<String>| q.as_ref().is_some_and(|q| q.contains("that bear trap?"));

    let mut w = start.clone();
    let (events, asked) = act(&mut w, walk.clone());
    assert!(asks(&asked) && said(&events).is_empty(), "{asked:?}");
    assert_eq!((w.hero_coord(), w.scheduler.hero_energy), (here, energy));
    let save = serde_json::to_string(&w).unwrap();
    let mut loaded: SimulationWorld = serde_json::from_str(&save).unwrap();
    // no: she stays, and the monsters do not move
    let (_, asked) = act(&mut w, ActionAst::Answer(Reply::No));
    assert!(asked.is_none());
    assert_eq!((w.hero_coord(), w.scheduler.turn), (here, turn));
    assert_eq!(w.scheduler.hero_energy, energy);
    // yes, in the saved game
    let (_, asked) = act(&mut loaded, ActionAst::Answer(Reply::Yes));
    assert!(asked.is_none());
    assert_eq!(loaded.hero_coord(), east);

    // the `m` prefix, confusion, a trap that cannot hurt: she walks on
    let mut w = start.clone();
    w.step_menu_requested(walk.clone());
    assert!(w.pending.is_none() && w.hero_coord() == east);
    let mut w = start.clone();
    w.hero_props.get_mut(Prop::Levitation).intrinsic = 50;
    assert!(act(&mut w, walk.clone()).1.is_none());
    let mut w = start.clone();
    w.level.traps.get_mut(&east).unwrap().tseen = false;
    assert!(act(&mut w, walk).1.is_none());
}

// C: hack.c:2830-2843 domove_core; do.c:1309 doup
#[test]
fn a_saved_game_in_a_pit_loads_in_it() {
    let (mut w, here) = on_trap(TrapType::Pit);
    w.set_utrap(4, UTrapType::Pit);
    let save = serde_json::to_string(&w).unwrap();
    let mut w: SimulationWorld = serde_json::from_str(&save).unwrap();
    assert_eq!((w.plight.utrap, w.plight.utraptype), (4, UTrapType::Pit));
    for action in [ActionAst::Move(Direction::East), ActionAst::Ascend] {
        let before = w.plight.utrap;
        let events = w.step_player_action(action);
        assert!(said(&events).contains(&"You are still in a pit.") || before < 4);
        assert_eq!((w.hero_coord(), w.plight.utrap), (here, before - 1));
    }
}
