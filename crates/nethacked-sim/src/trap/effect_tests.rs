//! The branches of the traps that no trace reaches (`coverage.tsv`), against
//! the lines of C trap.c. The draws are the tape's, in C's order.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_types::{Coord, TrapRecord, TrapType, TrapVl};

use super::parts::Part;
use super::tests::{monster, said, tape, world};
use crate::events::GameEvent;
use crate::mon_types::MTrap;
use crate::mtrap::mintrapflags::{FORCETRAP, NO_TRAP_FLAGS, VIASITTING};
use crate::oracle::Draw;
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

/// The tape of [`tape`], a `d(n, x)` first.
fn tape_d(w: &mut SimulationWorld, d: (i64, i64, i64), draws: &[(&str, i64, i64)]) {
    let one = |func: &str, args: Vec<i64>, result| Draw {
        func: func.into(),
        args,
        result,
        site: "test trap.c:0".into(),
    };
    let mut all = vec![one("d", vec![d.0, d.1], d.2)];
    all.extend(draws.iter().map(|&(f, a, r)| one(f, vec![a], r)));
    w.attach_tape(all);
}

/// A trap at `at`, seen and gone off before when `old`.
fn trap(w: &mut SimulationWorld, at: Coord, typ: TrapType, old: bool) {
    let mut t = TrapRecord::new(typ, at);
    (t.once, t.tseen) = (old, old);
    if typ == TrapType::SqueakyBoard {
        t.vl = TrapVl::Tnote(6);
    }
    w.level.traps.insert(at, t);
}

/// The hero on a trap of `typ` that she does not know, or knows (`old`).
fn hero_on(typ: TrapType, old: bool) -> (SimulationWorld, Coord) {
    let (mut w, _) = world();
    let here = w.hero_coord();
    trap(&mut w, here, typ, old);
    (w, here)
}

fn spring(w: &mut SimulationWorld, flags: u32) -> Vec<GameEvent> {
    let mut e = Vec::new();
    let here = w.hero_coord();
    w.dotrap(here, flags, &mut e);
    assert_eq!(w.tape_left(), 0, "{e:?}");
    e
}

fn worn(w: &mut SimulationWorld, kind: K) -> ItemId {
    let obj = w.mksobj(kind, false, false);
    w.arena
        .set_location(obj, ItemLocation::CarriedBy(w.player_id));
    obj
}

fn intrinsic(w: &mut SimulationWorld, p: Prop) {
    w.hero_props.get_mut(p).intrinsic = 1 << 26; // FROMOUTSIDE
}

fn hp(w: &SimulationWorld, who: ActorId) -> u32 {
    w.arena.actors[who].hp
}

// C: trap.c:1200, 1263 the missiles run out; 1334 so does the rock trap
#[test]
fn a_spent_trap_is_gone() {
    for (typ, line) in [
        (TrapType::Arrow, "You hear a loud click!"),
        (TrapType::Dart, "You hear a soft click."),
        (
            TrapType::RockFall,
            "A trap door in the ceiling opens, but nothing falls out!",
        ),
    ] {
        let (mut w, here) = hero_on(typ, true);
        // C dotrap: !rn2(5) escapes; then !rn2(15)
        tape(&mut w, &[("rn2", 5, 1), ("rn2", 15, 0)]);
        let e = spring(&mut w, NO_TRAP_FLAGS);
        assert_eq!(said(&e), [line]);
        assert!(w.trap_at(here).is_none());
        // of a monster, trap.c:1229, 1300, 1381
        let (mut w, east) = world();
        let mon = monster(&mut w, M::HILL_ORC, east);
        trap(&mut w, east, typ, true);
        tape(&mut w, &[("rn2", 15, 0)]);
        let mut e = Vec::new();
        assert_eq!(w.mintrap(mon, FORCETRAP, &mut e), MTrap::NotCaught);
        let line = match typ {
            TrapType::RockFall => "A trap door above the hill orc opens, but nothing falls out!",
            _ => "The hill orc triggers a trap but nothing happens.",
        };
        assert_eq!(said(&e), [line]);
        assert!(w.trap_at(east).is_none());
    }
}

// C: trap.c:3021 dotrap: 3023 she is over it, 3040 she escapes
#[test]
fn a_known_trap_is_passed_by() {
    let (mut w, _) = hero_on(TrapType::Arrow, true);
    tape(&mut w, &[("rn2", 5, 0)]);
    let e = spring(&mut w, NO_TRAP_FLAGS);
    assert_eq!(said(&e), ["You escape an arrow trap."]);
    intrinsic(&mut w, Prop::Levitation);
    let e = spring(&mut w, NO_TRAP_FLAGS);
    assert_eq!(said(&e), ["You float over an arrow trap."]);
}

// C: trap.c:1351 the hard helmet, 1358 another hat
#[test]
fn a_helmet_stops_the_rock() {
    let fall = |hat: Option<K>| {
        let (mut w, _) = hero_on(TrapType::RockFall, false);
        w.worn.uarmh = hat.map(|k| worn(&mut w, k));
        let before = hp(&w, w.player_id);
        let mut e = Vec::new();
        let here = w.hero_coord();
        w.dotrap(here, NO_TRAP_FLAGS, &mut e);
        let lines: Vec<String> = said(&e).into_iter().map(str::to_owned).collect();
        (lines, before - hp(&w, w.player_id).min(before))
    };
    let (lines, lost) = fall(Some(K::DWARVISH_IRON_HELM));
    assert_eq!(lines[1], "Fortunately, you are wearing a hard helmet.");
    assert_eq!(lost, 2);
    let (lines, lost) = fall(Some(K::FEDORA));
    assert_eq!(lines[1], "Your fedora does not protect you.");
    assert!(lost >= 2);
}

// C: trap.c:1420 she floats over it; 1435 deaf; 1454-1471 a monster
#[test]
fn the_squeaky_board() {
    let (mut w, here) = hero_on(TrapType::SqueakyBoard, false);
    intrinsic(&mut w, Prop::Deaf);
    let e = spring(&mut w, NO_TRAP_FLAGS);
    assert_eq!(said(&e), ["A board beneath you vibrates."]);
    assert!(w.level.traps[&here].tseen);
    let (mut w, east) = world();
    let mon = monster(&mut w, M::HILL_ORC, east);
    trap(&mut w, east, TrapType::SqueakyBoard, false);
    let mut e = Vec::new();
    w.mintrap(mon, FORCETRAP, &mut e);
    assert_eq!(
        said(&e)[0],
        "A board beneath the hill orc squeaks an F sharp loudly."
    );
    w.level.traps.get_mut(&east).unwrap().tseen = false;
    w.arena.actors[mon].mon.minvis = true;
    let mut e = Vec::new();
    w.mintrap(mon, FORCETRAP, &mut e);
    assert_eq!(said(&e), ["You hear an F sharp squeak nearby."]);
    assert!(!w.level.traps[&east].tseen);
}

// C: trap.c:1493 over it, 1497 a body it goes through, 1518 iron shoes
#[test]
fn the_bear_trap_and_who_it_does_not_hurt() {
    let (mut w, _) = hero_on(TrapType::BearTrap, false);
    intrinsic(&mut w, Prop::Flying);
    assert!(spring(&mut w, NO_TRAP_FLAGS).is_empty());
    // sitting down on it is no flight
    let shoes = worn(&mut w, K::IRON_SHOES);
    w.worn.uarmf = Some(shoes);
    let before = hp(&w, w.player_id);
    tape_d(&mut w, (2, 4, 5), &[("rn2", 4, 2), ("rn2", 2, 0)]);
    let e = spring(&mut w, VIASITTING);
    let lines = said(&e);
    assert_eq!(lines[0], "A bear trap closes on your foot!");
    assert!(lines[1].ends_with("protects your leg."), "{lines:?}");
    assert_eq!(hp(&w, w.player_id), before);
    assert_eq!(
        (w.plight.utrap, w.plight.utraptype),
        (6, UTrapType::BearTrap)
    );
}

// C: trap.c:1539 a small monster; 3754-3788 mintrap of one that is held
#[test]
fn a_monster_in_a_bear_trap() {
    let (mut w, east) = world();
    let small = monster(&mut w, M::JACKAL, east);
    trap(&mut w, east, TrapType::BearTrap, false);
    let mut e = Vec::new();
    assert_eq!(w.mintrap(small, FORCETRAP, &mut e), MTrap::NotCaught);
    assert_eq!(said(&e), ["The jackal evades a bear trap!"]);
    w.arena.actors.remove(small);
    let mon = monster(&mut w, M::RUST_MONSTER, east);
    w.arena.actors[mon].mon.mtrapped = true;
    tape(&mut w, &[("rn2", 40, 0)]);
    let mut e = Vec::new();
    assert_eq!(w.mintrap(mon, NO_TRAP_FLAGS, &mut e), MTrap::NotCaught);
    assert_eq!(said(&e), ["The rust monster pulls free of the bear trap."]);
    w.arena.actors[mon].mon.mtrapped = true;
    tape(&mut w, &[("rn2", 40, 1)]);
    let mut e = Vec::new();
    assert_eq!(w.mintrap(mon, NO_TRAP_FLAGS, &mut e), MTrap::NotCaught);
    assert_eq!(said(&e), ["The rust monster eats a bear trap!"]);
    assert!(w.trap_at(east).is_none());
    assert_eq!(w.arena.actors[mon].mon.meating, 5);
    trap(&mut w, east, TrapType::SpikedPit, true);
    w.arena.actors[mon].mon.mtrapped = true;
    tape(&mut w, &[("rn2", 40, 1)]);
    let mut e = Vec::new();
    assert_eq!(w.mintrap(mon, NO_TRAP_FLAGS, &mut e), MTrap::Caught);
    assert_eq!(said(&e), ["The rust monster munches on some spikes!"]);
    assert_eq!(w.trap_at(east), Some(TrapType::Pit));
}

// C: trap.c:1571 the gas does not put her to sleep
#[test]
fn gas_for_who_does_not_sleep() {
    let (mut w, _) = hero_on(TrapType::SleepingGas, false);
    intrinsic(&mut w, Prop::SleepRes);
    tape(&mut w, &[]);
    let e = spring(&mut w, NO_TRAP_FLAGS);
    assert_eq!(said(&e), ["You are enveloped in a cloud of gas!"]);
}

// C: trap.c:1612-1643 what the gush hits; 1713 a golem falls to pieces
#[test]
fn the_rust_trap() {
    for (roll, line) in [
        (0, "A gush of water hits you on the head!"),
        (1, "A gush of water hits your left arm!"),
        (2, "A gush of water hits your right arm!"),
        (3, "A gush of water hits you!"),
    ] {
        let (mut w, _) = hero_on(TrapType::Rust, false);
        tape(&mut w, &[("rn2", 5, roll)]);
        let e = spring(&mut w, NO_TRAP_FLAGS);
        assert_eq!(said(&e)[0], line);
    }
    let (mut w, east) = world();
    let golem = monster(&mut w, M::IRON_GOLEM, east);
    trap(&mut w, east, TrapType::Rust, false);
    let mut e = Vec::new();
    assert_eq!(w.mintrap(golem, FORCETRAP, &mut e), MTrap::Killed);
    assert_eq!(said(&e)[1], "The iron golem falls to pieces!");
}

// C: trap.c:1756 a fireproof monster; 1769 a paper golem burns up
#[test]
fn the_fire_trap_and_monsters() {
    let (mut w, east) = world();
    trap(&mut w, east, TrapType::Fire, false);
    let hound = monster(&mut w, M::HELL_HOUND, east);
    let before = hp(&w, hound);
    let mut e = Vec::new();
    assert_eq!(w.mintrap(hound, FORCETRAP, &mut e), MTrap::NotCaught);
    assert_eq!(
        said(&e)[..2],
        [
            "A tower of flame erupts from the floor under the hell hound!",
            "The hell hound is uninjured."
        ]
    );
    assert_eq!(hp(&w, hound), before);
    w.arena.actors.remove(hound);
    let paper = monster(&mut w, M::PAPER_GOLEM, east);
    let mut e = Vec::new();
    assert_eq!(w.mintrap(paper, FORCETRAP, &mut e), MTrap::Killed);
}

// C: trap.c:4260 dofiretrap, fire resistance: rn2(2) points
#[test]
fn fire_does_little_to_who_resists_it() {
    let (mut w, _) = hero_on(TrapType::Fire, false);
    intrinsic(&mut w, Prop::FireRes);
    let before = hp(&w, w.player_id);
    let mut e = Vec::new();
    w.dofiretrap(None, &mut e);
    let lines = said(&e);
    assert_eq!(lines[0], "A tower of flame erupts from the floor!");
    let lost = before - hp(&w, w.player_id);
    assert_eq!(lines.contains(&"You are uninjured."), lost == 0);
    assert!(lost < 2);
}

// C: trap.c:4317 domagictrap, the fates of trap.c:4354-4440
#[test]
fn the_fates_of_a_magic_trap() {
    for (fate, line) in [
        (13, "A shiver runs up and down your spine!"),
        (14, "You hear distant howling."),
        (15, "You suddenly yearn for your distant homeland."),
        (16, "Your pack shakes violently!"),
        (17, "You smell charred flesh."),
        (18, "You feel tired."),
    ] {
        let (mut w, _) = hero_on(TrapType::Magic, false);
        tape(&mut w, &[("rn2", 30, 1), ("rnd", 20, fate)]);
        let e = spring(&mut w, NO_TRAP_FLAGS);
        assert_eq!(said(&e), [line]);
    }
    // 11: her invisibility comes, and goes
    let (mut w, _) = hero_on(TrapType::Magic, false);
    let mut e = Vec::new();
    tape(&mut w, &[("rnd", 20, 11)]);
    w.domagictrap(&mut e);
    assert!(w.invis());
    assert_eq!(said(&e)[0], "You hear a low hum.");
    tape(&mut w, &[("rnd", 20, 11)]);
    let mut e = Vec::new();
    w.domagictrap(&mut e);
    assert!(!w.invis());
    assert_eq!(said(&e)[1], "You can see yourself again!");
}

// C: trap.c:2301 the explosion: more energy, and no trap
#[test]
fn a_magical_explosion() {
    let (mut w, here) = hero_on(TrapType::Magic, false);
    let (max, before) = (w.player_max_pw, hp(&w, w.player_id));
    tape(&mut w, &[("rn2", 30, 0), ("rnd", 10, 3)]);
    let e = spring(&mut w, NO_TRAP_FLAGS);
    assert_eq!(
        said(&e),
        [
            "You are caught in a magical explosion!",
            "Your body absorbs some of the magical energy!"
        ]
    );
    assert_eq!((w.player_pw, w.player_max_pw), (max + 2, max + 2));
    assert_eq!(hp(&w, w.player_id), before - 3);
    assert!(w.trap_at(here).is_none());
}

// C: trap.c:2333 the shoes lose a point; 2352 the hero resists magic
#[test]
fn the_anti_magic_field() {
    let (mut w, _) = hero_on(TrapType::AntiMagic, false);
    let shoes = worn(&mut w, K::IRON_SHOES);
    w.arena.items[shoes].enchantment = 1;
    w.worn.uarmf = Some(shoes);
    tape(&mut w, &[]);
    let e = spring(&mut w, NO_TRAP_FLAGS);
    assert!(
        said(&e)[0].starts_with("A lethargic aura surrounds your "),
        "{e:?}"
    );
    assert_eq!(w.arena.items[shoes].enchantment, 0);
    let (mut w, _) = hero_on(TrapType::AntiMagic, false);
    intrinsic(&mut w, Prop::Antimagic);
    (w.player_pw, w.player_max_pw) = (30, 30);
    let me = w.player_id;
    (w.arena.actors[me].hp, w.arena.actors[me].max_hp) = (30, 30);
    let mut e = Vec::new();
    let here = w.hero_coord();
    w.dotrap(here, NO_TRAP_FLAGS, &mut e);
    let lines = said(&e);
    assert_eq!(lines[0], "You feel sluggish."); // rnd(4) < 30 / 4
    assert_eq!(lines[1], "You feel your magical energy drain away!");
    assert!(hp(&w, me) < 30 && w.player_max_pw < 30);
}

// C: trap.c:2487 she is not changed, and the trap stays
#[test]
fn a_polymorph_trap_and_unchanging() {
    let (mut w, here) = hero_on(TrapType::Polymorph, false);
    intrinsic(&mut w, Prop::Unchanging);
    tape(&mut w, &[]);
    let e = spring(&mut w, VIASITTING);
    assert_eq!(
        said(&e),
        [
            "You trigger a polymorph trap!",
            "You feel momentarily different."
        ]
    );
    assert!(w.trap_at(here).is_some());
}

// C: polyself.c mbodypart
#[test]
fn the_parts_of_bodies() {
    let (mut w, east) = world();
    for (m, arm, foot, spine) in [
        (M::HILL_ORC, "arm", "foot", "spine"),
        (M::JACKAL, "foreleg", "rear paw", "spine"),
        (M::HORSE, "foreleg", "rear hoof", "backbone"),
        (M::KRAKEN, "tentacle", "tentacle", "dorsal fin"),
        (M::YELLOW_LIGHT, "ray", "beam", "beam"),
        (M::PYTHON, "vestigial limb", "rear region", "length"),
        (M::GRID_BUG, "forelimb", "rear claw", "spine"),
    ] {
        let mon = monster(&mut w, m, east);
        let of = |p| w.body_part(mon, p);
        assert_eq!(
            (of(Part::Arm), of(Part::Foot), of(Part::Spine)),
            (arm, foot, spine),
            "{m:?}"
        );
        w.arena.actors.remove(mon);
    }
}
