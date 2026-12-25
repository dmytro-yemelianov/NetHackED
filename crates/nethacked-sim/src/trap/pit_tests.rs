//! The pits and the holes against C trap.c, where no trace goes. The draws
//! are the tape's; a draw C does not make has none left for it.

use nethacked_arena::ActorId;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_types::{BranchId, Coord, TrapType, TrapVl};

use super::effects::{TRAP_CAUGHT_MON, TRAP_EFFECT_FINISHED};
use super::tests::{monster, said, tape, world};
use crate::dig::check::DigBy;
use crate::events::GameEvent;
use crate::mtrap::mintrapflags::{FORCETRAP, NO_TRAP_FLAGS, TOOKPLUNGE, VIASITTING};
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

#[allow(clippy::duplicate_mod)] // each includer names its own
#[path = "../../tests/all/support/made.rs"]
mod made;
use nethacked_data::props::intrinsic::FROMFORM;

pub(super) fn turns_into(w: &mut SimulationWorld, m: M) {
    w.hero.set_form(usize::from(m.0), 50, 500);
    // what C's set_uasmon gives with the form
    if m == M::RAVEN || m == M::XORN {
        let prop = if m == M::RAVEN {
            Prop::Flying
        } else {
            Prop::PassesWalls
        };
        w.hero_props.get_mut(prop).intrinsic = FROMFORM;
    }
}

/// The hero on a `typ` trap that somebody else made.
pub(super) fn on_trap(typ: TrapType) -> (SimulationWorld, Coord) {
    let (mut w, _) = world();
    let here = w.hero_coord();
    assert!(w.maketrap(here, typ, &mut Vec::new()));
    w.plight.set_u0(here);
    w.arena.actors[w.player_id].hp = 90;
    (w, here)
}

type Effect = fn(&mut SimulationWorld, ActorId, Coord, u32, &mut Vec<GameEvent>) -> i32;

/// What `effect` says and returns, with exactly these draws.
pub(super) fn springs(
    w: &mut SimulationWorld,
    (effect, mon, at, flags): (Effect, Option<ActorId>, Coord, u32),
    draws: &[(&str, i64, i64)],
) -> (Vec<String>, i32) {
    tape(w, draws);
    let mut events = Vec::new();
    let mon = mon.unwrap_or(w.player_id);
    let ret = effect(w, mon, at, flags, &mut events);
    assert_eq!(w.tape_left(), 0, "{events:?}");
    (said(&events).into_iter().map(String::from).collect(), ret)
}

const EXERCISE: (&str, i64, i64) = ("rn2", 2, 0);

// C: trap.c:1851-1897 trapeffect_pit
#[test]
fn who_clings_or_flies_does_not_fall_in_unless_she_plunges() {
    let pit = SimulationWorld::trapeffect_pit;
    let (mut w, here) = on_trap(TrapType::SpikedPit);
    turns_into(&mut w, M::GIANT_MIMIC); // a clinger
    let (lines, _) = springs(&mut w, (pit, None, here, NO_TRAP_FLAGS), &[]);
    let opens = "A pit full of spikes opens up under you!";
    assert_eq!(lines, [opens, "You don't fall in!"]);
    let (lines, _) = springs(&mut w, (pit, None, here, NO_TRAP_FLAGS), &[]);
    assert_eq!(lines, ["You see a spiked pit below you."]);
    assert_eq!(w.plight.utrap, 0);

    let (mut w, here) = on_trap(TrapType::Pit);
    turns_into(&mut w, M::RAVEN);
    let (lines, _) = springs(&mut w, (pit, None, here, NO_TRAP_FLAGS), &[]);
    assert!(lines.is_empty() && !w.level.traps[&here].tseen);
    // a plunging flyer takes no damage of a pit without spikes
    let draws = [("rn2", 6, 1)]; // nor exercise in another form
    let (lines, _) = springs(&mut w, (pit, None, here, TOOKPLUNGE), &draws);
    assert_eq!(lines, ["You dive into a pit!"]);
    assert_eq!((w.plight.utrap, w.plight.utraptype), (3, UTrapType::Pit));
}

// C: trap.c:1876-1890, 1919-1959 trapeffect_pit
#[test]
fn with_care_she_lowers_herself_into_a_pit_she_knows() {
    let pit = SimulationWorld::trapeffect_pit;
    let (mut w, here) = on_trap(TrapType::Pit);
    w.level.traps.get_mut(&here).unwrap().tseen = true;
    w.move_ctx.nopick = true;
    let hp = w.arena.actors[w.player_id].hp;
    let draws = [("rn2", 6, 5), EXERCISE, EXERCISE];
    let (lines, _) = springs(&mut w, (pit, None, here, VIASITTING), &draws);
    assert_eq!(lines, ["You carefully lower yourself into the pit."]);
    assert_eq!((w.plight.utrap, w.arena.actors[w.player_id].hp), (7, hp));
}

// C: trap.c:1879-1884, 1920-1950 trapeffect_pit
#[test]
fn from_pit_to_pit_she_steps_or_stumbles() {
    let pit = SimulationWorld::trapeffect_pit;
    for joined in [true, false] {
        let (mut w, here) = on_trap(TrapType::SpikedPit);
        let west = Coord::new_unchecked(here.x - 1, here.y);
        w.level.set_tile(west, nethacked_types::Tile::Room);
        w.maketrap(west, TrapType::Pit, &mut Vec::new());
        if joined {
            for (at, side) in [(west, 4), (here, 0)] {
                w.level.traps.get_mut(&at).unwrap().vl = TrapVl::Conjoined(1 << side);
            }
        }
        w.plight.set_u0(west);
        let fall = (pit as Effect, None, here, NO_TRAP_FLAGS);
        w.set_utrap(4, UTrapType::Pit);
        let (lines, damage) = if joined {
            let draws = [
                ("rn2", 6, 0),
                ("rnd", 4, 4),
                ("rn2", 6, 1),
                EXERCISE,
                EXERCISE,
            ];
            let lines = springs(&mut w, fall, &draws).0;
            (
                lines,
                [
                    "You move into an adjacent pit.",
                    "You step on a set of sharp iron spikes!",
                ],
            )
        } else {
            let draws = [
                ("rn2", 5, 0),
                ("rn2", 6, 0),
                ("rnd", 6, 4),
                ("rn2", 6, 1),
                EXERCISE,
                EXERCISE,
            ];
            let lines = springs(&mut w, fall, &draws).0;
            let debris = "You stumble over debris between the pits.";
            (lines, [debris, "You land on a set of sharp iron spikes!"])
        };
        assert_eq!(lines, damage, "joined: {joined}");
        assert_eq!(w.arena.actors[w.player_id].hp, 86);
        assert_eq!(w.plight.utrap, 2);
    }
}

// C: trap.c:1903-1905, 1978-2003 trapeffect_pit
#[test]
fn a_monster_falls_floats_or_dies_in_the_pit() {
    let pit = SimulationWorld::trapeffect_pit;
    let (mut w, east) = world();
    w.maketrap(east, TrapType::Pit, &mut Vec::new());
    let raven = monster(&mut w, M::RAVEN, east);
    let (lines, ret) = springs(&mut w, (pit, Some(raven), east, NO_TRAP_FLAGS), &[]);
    assert_eq!((lines.len(), ret), (0, TRAP_EFFECT_FINISHED));
    let (lines, _) = springs(&mut w, (pit, Some(raven), east, FORCETRAP), &[]);
    assert_eq!(lines, ["The raven doesn't fall into the pit."]);
    // Sokoban's pits pull down who flies
    w.level.flags.sokoban_rules = true;
    w.arena.actors[raven].hp = 50;
    let (lines, ret) = springs(
        &mut w,
        (pit, Some(raven), east, NO_TRAP_FLAGS),
        &[("rnd", 6, 2)],
    );
    assert_eq!(lines, ["The raven is dragged into a pit!"]);
    assert_eq!((w.arena.actors[raven].hp, ret), (48, TRAP_CAUGHT_MON));
}

// C: trap.c:620-662 fall_through
#[test]
fn what_keeps_the_hero_up_over_a_hole() {
    let hole = SimulationWorld::trapeffect_hole;
    let gaping = "There's a gaping hole under you!";
    let door = "A trap door opens up under you!";
    for (typ, form, line) in [
        (TrapType::Hole, M::RAVEN, [gaping, "You don't fall in."]),
        (
            TrapType::TrapDoor,
            M::GIANT_MIMIC,
            [door, "You don't fall in."],
        ),
        (
            TrapType::TrapDoor,
            M::STONE_GIANT,
            [door, "You don't fit through."],
        ),
    ] {
        let (mut w, here) = on_trap(typ);
        turns_into(&mut w, form);
        let (lines, _) = springs(&mut w, (hole, None, here, NO_TRAP_FLAGS), &[]);
        assert_eq!(lines, line, "{typ:?}");
    }
    // blind in the air she would not be told either
    let (mut w, here) = on_trap(TrapType::Hole);
    w.hero_props.get_mut(Prop::Levitation).intrinsic = 50;
    w.hero.afflictions.transient.blinded = 50;
    let (lines, _) = springs(&mut w, (hole, None, here, NO_TRAP_FLAGS), &[]);
    assert!(lines.is_empty());
}

// C: trap.c:664-685 fall_through
#[test]
fn a_deep_shaft_and_a_flight_down_it() {
    let hole = SimulationWorld::trapeffect_hole;
    // without the invocation the bottom is Gehennom's 19th level; the table's numbers count
    // from the 14th above it
    let (branch, bottom, above) = (BranchId::Gehennom, 5, 14);
    for (from, form, flags, said) in [
        (
            3,
            None,
            0,
            vec!["There's a gaping hole under you!", "You fall down a shaft!"],
        ),
        (
            2,
            None,
            0,
            vec![
                "There's a gaping hole under you!",
                "You fall down a deep shaft!",
            ],
        ),
        (
            1,
            None,
            TOOKPLUNGE,
            vec!["You fall down a very deep shaft!"],
        ),
        (
            3,
            Some(M::RAVEN),
            TOOKPLUNGE,
            vec![
                "You swoop down into the gaping hole!",
                "You fly down a shaft!",
            ],
        ),
        (
            4,
            Some(M::GIANT_MIMIC),
            TOOKPLUNGE,
            vec!["You deliberately drop down into the gaping hole!"],
        ),
    ] {
        let (mut w, here) = on_trap(TrapType::Hole);
        made::stand_on(&mut w, branch, above + from);
        w.level.traps.get_mut(&here).unwrap().dst = Some((branch as i16, above as i16 + 9));
        if let Some(form) = form {
            turns_into(&mut w, form);
        }
        let (lines, _) = springs(&mut w, (hole, None, here, flags), &[]);
        assert_eq!(lines, said, "from {from} to {bottom}");
    }
}

// C: trap.c:2034-2063 trapeffect_hole
#[test]
fn who_does_not_fit_the_hole_or_flies_stays() {
    let hole = SimulationWorld::trapeffect_hole;
    for (typ, m, flags, line) in [
        (TrapType::Hole, M::RAVEN, 0, None),
        (
            TrapType::Hole,
            M::RAVEN,
            FORCETRAP,
            Some("The raven doesn't fall through the hole."),
        ),
        (
            TrapType::TrapDoor,
            M::STONE_GIANT,
            FORCETRAP,
            Some("A trap door opens, but the stone giant doesn't fall through."),
        ),
    ] {
        let (mut w, east) = world();
        w.maketrap(east, typ, &mut Vec::new());
        let mon = monster(&mut w, m, east);
        let (lines, ret) = springs(&mut w, (hole, Some(mon), east, flags), &[]);
        assert_eq!(lines.first().map(String::as_str), line);
        let seen = typ == TrapType::Hole || line.is_some();
        assert_eq!(
            (ret, w.level.traps[&east].tseen),
            (TRAP_EFFECT_FINISHED, seen)
        );
    }
}

// C: trap.c:2538-2562, 2576-2600 trapeffect_landmine
#[test]
fn a_mine_below_a_hero_in_the_air() {
    let mine = SimulationWorld::trapeffect_landmine;
    let discover = "You discover a trigger in a pile of soil below you.";
    let there_is = "There is a trigger in a pile of soil below you.";
    let over = "You float over a pit."; // the mine's pit, by dotrap
    for (tseen, draws, lines) in [
        (false, vec![("rnd", 16, 5), ("rn2", 3, 1)], vec![]),
        (true, vec![("rnd", 16, 5), ("rn2", 3, 2)], vec![there_is]),
        (
            true,
            vec![("rnd", 16, 5), ("rn2", 3, 0)],
            vec![
                there_is,
                "KAABLAMM!!!  The air currents set a land mine off!",
                over,
            ],
        ),
        (
            false,
            vec![("rnd", 16, 5), ("rn2", 3, 0)],
            vec![discover, "KAABLAMM!!!  The air currents set it off!", over],
        ),
    ] {
        let (mut w, here) = on_trap(TrapType::Landmine);
        w.hero_props.get_mut(Prop::Levitation).intrinsic = 50;
        w.level.traps.get_mut(&here).unwrap().tseen = tseen;
        let (heard, _) = springs(&mut w, (mine, None, here, NO_TRAP_FLAGS), &draws);
        assert_eq!(heard, lines);
        let blown = lines.len() == 3;
        assert_eq!(w.trap_at(here) == Some(TrapType::Pit), blown);
        assert_eq!(w.arena.actors[w.player_id].hp, if blown { 85 } else { 90 });
    }
}

// C: trap.c:2601-2660 trapeffect_landmine, 3180 blow_up_landmine
#[test]
fn a_light_monster_and_one_in_the_air_over_a_mine() {
    let mine = SimulationWorld::trapeffect_landmine;
    let (mut w, east) = world();
    w.maketrap(east, TrapType::Landmine, &mut Vec::new());
    let raven = monster(&mut w, M::RAVEN, east); // cwt 40
    let light = [("rnd", 16, 9), ("rn2", 41, 40)];
    let (lines, ret) = springs(&mut w, (mine, Some(raven), east, NO_TRAP_FLAGS), &light);
    assert_eq!((lines.len(), ret), (0, TRAP_EFFECT_FINISHED));
    let (mut w, east) = world();
    w.maketrap(east, TrapType::Landmine, &mut Vec::new());
    let dragon = monster(&mut w, M::RED_DRAGON, east); // cwt 4500
    w.arena.actors[dragon].hp = 9;
    let soil = "A trigger appears in a pile of soil below the red dragon.";
    let floats = [("rnd", 16, 9), ("rn2", 4501, 400), ("rn2", 3, 1)];
    let (lines, _) = springs(&mut w, (mine, Some(dragon), east, NO_TRAP_FLAGS), &floats);
    assert_eq!(lines, [soil]);
    let sets = [("rnd", 16, 9), ("rn2", 4501, 400), ("rn2", 3, 0)];
    w.arena.actors[dragon].hp = 60;
    let mut events = Vec::new();
    tape(&mut w, &sets);
    w.trapeffect_landmine(dragon, east, NO_TRAP_FLAGS, &mut events);
    assert_eq!(said(&events)[0], "The air currents set a land mine off!");
    assert_eq!(w.arena.actors[dragon].hp, 51);
    let t = &w.level.traps[&east];
    assert!(t.trap_type == TrapType::Pit && t.tseen && !t.madeby_u);
}

// C: trap.c:2682-2708 trapeffect_rolling_boulder_trap
#[test]
fn a_trap_without_its_boulder_releases_nothing() {
    let rolling = SimulationWorld::trapeffect_rolling_boulder_trap;
    let (mut w, here) = on_trap(TrapType::Pit);
    let t = w.level.traps.get_mut(&here).unwrap();
    (t.trap_type, t.launch) = (TrapType::RollingBoulder, None);
    let (lines, _) = springs(&mut w, (rolling, None, here, NO_TRAP_FLAGS), &[]);
    let click = "Click!  You trigger a rolling boulder trap!";
    assert_eq!(
        lines,
        [click, "Fortunately for you, no boulder was released."]
    );
}

// C: trap.c:3588 feeltrap, from trap.c:1852 and dig.c:699
#[test]
fn a_blind_hero_keeps_the_pit_she_falls_into_and_the_one_she_digs() {
    let (mut w, here) = on_trap(TrapType::Pit);
    let east = Coord::new_unchecked(here.x + 1, here.y);
    w.hero.afflictions.transient.blinded = 50;
    let map = |w: &SimulationWorld, at| w.level.last_seen.get(&at).and_then(|s| s.trap);
    assert!(!w.cansee(here) && map(&w, here).is_none());
    let mut e = Vec::new();
    w.trapeffect_pit(w.player_id, here, NO_TRAP_FLAGS, &mut e);
    let pit = Some(TrapType::Pit);
    assert_eq!(map(&w, here), pit);
    // nobody else's pit is seen
    let gnome = monster(&mut w, M::GNOME, Coord::new_unchecked(here.x - 1, here.y));
    w.digactualhole(east, DigBy::Monster(gnome), TrapType::Pit, &mut e);
    assert_eq!((map(&w, east), w.level.traps[&east].tseen), (None, false));
    w.digactualhole(east, DigBy::You, TrapType::Pit, &mut e);
    assert_eq!((map(&w, east), w.level.traps[&east].tseen), (pit, true));
    assert_eq!(w.remembered_glyph(east), w.trap_glyph(east));
}

// C: trap.c trapeffect_pit, the wumpus reference
#[test]
fn the_first_pit_of_a_rangers_quest_has_a_bottom() {
    let pit = SimulationWorld::trapeffect_pit;
    let (mut w, here) = on_trap(TrapType::Pit);
    w.role_id = Some(nethacked_data::RoleId::Ranger);
    made::stand_at(&mut w, "x-loca");
    let draws = [("rn2", 6, 1), ("rnd", 6, 1), EXERCISE, EXERCISE];
    let (lines, _) = springs(&mut w, (pit, None, here, NO_TRAP_FLAGS), &draws);
    assert_eq!(lines[1], "Fortunately it has a bottom after all...");
    let (lines, _) = springs(&mut w, (pit, None, here, NO_TRAP_FLAGS), &draws);
    assert_eq!(lines.len(), 1, "{lines:?}");
}
