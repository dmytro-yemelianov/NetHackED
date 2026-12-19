//! M5a V2: waking, anger and hiding, against C's traces and C's lines
//! (mon.c `wakeup`, `wake_nearto`, `setmangry`, `peacefuls_respond`,
//! `restrap`, `hideunder`, `seemimic`).

use nethacked_arena::{ActorId, ItemLocation, MApType};
use nethacked_core::{Engraving, EngravingMedium};
use nethacked_data::symbols::cmap::S_hcdoor;
use nethacked_data::{create_item_record, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::oracle::{self, replay_calls, stub_call, Draw};
use nethacked_sim::{Buc, GameEvent, SimulationWorld};
use nethacked_types::{Coord, Tile};

#[path = "support/walk.rs"]
mod walk;

use walk::{at, room, spawn, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn said(events: &[GameEvent], text: &str) -> bool {
    events
        .iter()
        .any(|e| matches!(e, GameEvent::LogMessage { text: t } if t.contains(text)))
}

fn asleep(w: &mut SimulationWorld, species: M, c: Coord) -> ActorId {
    let id = spawn(w, species, c);
    w.arena.actors[id].mon.msleeping = true;
    id
}

fn peaceful(w: &mut SimulationWorld, species: M, c: Coord) -> ActorId {
    let id = spawn(w, species, c);
    w.arena.actors[id].is_peaceful = true;
    id
}

/// Every recorded call of the traces of sleepers and hiders agrees, or
/// waits in a stub of another lane (`postmov`, T1); `walk-angry`'s call 17
/// is walls nobody digs (M6).
#[test]
fn the_traces_of_sleepers_and_hiders() {
    let traces = [
        "sleep-noise",
        "sleep-room",
        "walk-hider",
        "walk-hidden",
        "walk-mimic",
        "walk-shrieker",
        "walk-angry",
        "walk-unseen-bump",
    ];
    let mut agreed = 0;
    for name in traces {
        let t = oracle::load(name);
        for f in ["m_move", "postmov", "mfndpos", "set_apparxy", "onscary"] {
            let r = replay_calls(&t, f, stub_call(f));
            agreed += r.agreed;
            let odd: Vec<_> = (r.differed.iter())
                .filter(|d| !(name == "walk-angry" && f == "m_move" && d.call == 17))
                .collect();
            assert!(odd.is_empty(), "{name} {f}: {:?}", odd.first());
            let mine = [
                "wakeup",
                "hideunder",
                "restrap",
                "seemimic",
                "maybe_unhide_at",
            ];
            assert!(
                !r.entered.keys().any(|k| mine.contains(&k.as_str())),
                "{name}"
            );
        }
    }
    assert!(agreed > 0);
}

#[test]
fn a_struck_sleeper_wakes_and_growls() {
    let mut w = room();
    let dog = asleep(&mut w, M::JACKAL, at(HERO.0 + 1, HERO.1));
    w.arena.actors[dog].is_peaceful = true;
    w.take_entered_stubs();
    let mut events = Vec::new();
    w.wakeup(dog, true, &mut events);
    assert!(said(&events, "wakes up!"), "{events:?}");
    let m = &w.arena.actors[dog];
    assert!(!m.mon.msleeping && !m.is_peaceful);
    // a sleeper struck growls (mon.c wakeup -> sounds.c growl): a jackal
    // barks, MS_BARK's verb is "growl" (growl_sound), "%s %s!" (sounds.c:416)
    assert!(said(&events, "The jackal growls!"), "{events:?}");
    assert!(!w.take_entered_stubs().contains(&"growl"));
}

#[test]
fn noise_wakes_the_near_and_not_the_far() {
    let mut w = room();
    let near = asleep(&mut w, M::JACKAL, at(HERO.0 + 2, HERO.1));
    let far = asleep(&mut w, M::JACKAL, at(HERO.0 + 8, HERO.1));
    let mut events = Vec::new();
    // within 20 times the hero's level, squared (mon.c:4370)
    w.wake_nearby(false, &mut events);
    assert!(!w.arena.actors[near].mon.msleeping);
    assert!(w.arena.actors[far].mon.msleeping);
    assert!(said(&events, "wakes up."), "{events:?}");
    w.wake_nearto(w.hero_coord(), 0, &mut events);
    assert!(!w.arena.actors[far].mon.msleeping, "0 is the whole level");
}

#[test]
fn paralysis_is_not_sleep() {
    let mut w = room();
    let frozen = spawn(&mut w, M::JACKAL, at(HERO.0 + 1, HERO.1));
    let m = &mut w.arena.actors[frozen].mon;
    (m.mfrozen, m.mcanmove) = (5, false);
    w.wake_nearby(false, &mut Vec::new());
    let m = &w.arena.actors[frozen].mon;
    assert_eq!((m.mfrozen, m.mcanmove), (5, false));
}

#[test]
fn striking_from_elbereth_costs_alignment_and_the_engraving() {
    let mut w = room();
    let here = w.hero_coord();
    let engraving = Engraving::new("Elbereth", EngravingMedium::Dust(8));
    w.level.set_engraving(here, engraving);
    w.alignment_record = 10;
    let jackal = spawn(&mut w, M::JACKAL, at(HERO.0 + 1, HERO.1));
    let mut events = Vec::new();
    w.wakeup(jackal, true, &mut events);
    assert!(said(&events, "You feel like a hypocrite."), "{events:?}");
    assert!(said(&events, "The engraving beneath you fades."));
    assert_eq!(w.alignment_record, 5);
    assert!(w.level.get_engraving(here).is_none());
}

#[test]
fn a_peaceful_gnome_flees_when_its_friend_is_struck() {
    let mut w = room();
    w.alignment_record = 10;
    let struck = peaceful(&mut w, M::GNOME, at(HERO.0 + 1, HERO.1));
    let friend = peaceful(&mut w, M::GNOME, at(HERO.0 + 3, HERO.1 + 2));
    w.take_entered_stubs();
    // C's draws of peacefuls_respond for the friend (mon.c:4187, 4213,
    // 4217): no gasp (`!rn2(5)`), `rn2(10)` beats its level 1, it flees
    // `rn2(50) + 25` turns. The seed of `room()` no longer gives them since
    // a new game makes its pet (P1, makedog's draws).
    let draw = |func: &str, arg: i64, result: i64| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: String::new(),
    };
    let draws = vec![draw("rn2", 5, 1), draw("rn2", 10, 5), draw("rn2", 50, 3)];
    w.attach_tape(draws);
    let mut events = Vec::new();
    w.wakeup(struck, true, &mut events);
    assert_eq!(w.tape_left(), 0);
    assert!(said(&events, "gets angry!"), "{events:?}");
    assert!(!w.arena.actors[struck].is_peaceful);
    // the friend saw it: it flees (monmove.c monflee, "%s turns to flee."),
    // and it is angry too, each costing the hero one point; the line of
    // monflee is its exclamation, so it does not say it gets angry
    assert!(!w.arena.actors[friend].is_peaceful);
    assert_eq!(w.alignment_record, 8);
    let f = &w.arena.actors[friend];
    assert!(f.is_fleeing && f.mon.mfleetim == 28, "{events:?}");
    assert!(said(&events, "The gnome turns to flee."), "{events:?}");
    let angry = (events.iter())
        .filter(|e| matches!(e, GameEvent::LogMessage { text } if text.contains("gets angry!")))
        .count();
    assert_eq!(angry, 1, "{events:?}");
    assert!(!w.take_entered_stubs().contains(&"monflee"));
}

#[test]
fn a_snake_hides_under_a_rock_and_is_found_when_it_is_taken() {
    let mut w = room();
    let c = at(HERO.0 + 3, HERO.1);
    let rock = create_item_record(K::ROCK, ItemLocation::Floor(c), Buc::Uncursed);
    let rock = w.arena.spawn_item(rock);
    let snake = spawn(&mut w, M::SNAKE, c);
    let mut events = Vec::new();
    assert!(w.hideunder(snake, &mut events));
    assert!(w.arena.actors[snake].mon.mundetected);
    assert!(said(&events, "under a rock."), "{events:?}");
    w.arena.destroy_item(rock);
    w.maybe_unhide_at(c, &mut events);
    assert!(!w.arena.actors[snake].mon.mundetected);
}

#[test]
fn a_mimic_takes_its_shape_again_unseen() {
    let mut w = room();
    // a square of floor in the stone, out of the hero's sight
    let hidden = at(50, 3);
    w.level.set_tile(hidden, Tile::Room);
    let mimic = spawn(&mut w, M::SMALL_MIMIC, hidden);
    assert!(!w.cansee(hidden));
    let mut tries = 0;
    while !w.restrap(mimic) {
        tries += 1;
        assert!(tries < 50, "rn2(3) gives 0 at last");
    }
    assert_ne!(w.arena.actors[mimic].mon.m_ap_type, MApType::Nothing);
    // seen, it does not even draw (mon.c:4666)
    let seen = spawn(&mut w, M::SMALL_MIMIC, at(HERO.0 + 2, HERO.1));
    let before = w.rng.clone();
    assert!(!w.restrap(seen));
    assert_eq!(format!("{:?}", w.rng), format!("{before:?}"));
}

#[test]
fn a_found_door_mimic_no_longer_blocks_the_view() {
    let mut w = room();
    let door = at(HERO.0 + 2, HERO.1);
    let beyond = at(HERO.0 + 6, HERO.1);
    let mimic = spawn(&mut w, M::SMALL_MIMIC, door);
    let m = &mut w.arena.actors[mimic].mon;
    (m.m_ap_type, m.mappearance) = (MApType::Furniture, S_hcdoor as u32);
    w.block_point(door);
    w.vision_recalc();
    assert!(w.does_block(door) && !w.couldsee(beyond));
    w.seemimic(mimic, &mut Vec::new());
    w.vision_recalc();
    assert_eq!(w.arena.actors[mimic].mon.m_ap_type, MApType::Nothing);
    assert!(!w.does_block(door) && w.couldsee(beyond));
}

#[test]
fn aggravate_wakes_the_level_and_frees_some_frozen() {
    let mut w = room();
    let sleeper = asleep(&mut w, M::JACKAL, at(28, 14));
    let frozen: Vec<ActorId> = (0..10)
        .map(|i| {
            let id = spawn(&mut w, M::JACKAL, at(6 + i, 6));
            let m = &mut w.arena.actors[id].mon;
            (m.mfrozen, m.mcanmove) = (9, false);
            id
        })
        .collect();
    w.aggravate(&mut Vec::new());
    assert!(!w.arena.actors[sleeper].mon.msleeping);
    // `rn2(5)` frees one in five (wizard.c:507)
    let freed = frozen
        .iter()
        .filter(|m| w.arena.actors[**m].mon.mcanmove)
        .count();
    assert!(freed < frozen.len(), "{freed}");
}

// C: mon.c:4245-4254 (exclaimed is `iflags.last_msg == PLNMSG_GROWL`),
// sounds.c:415-420 (growl's wake_nearto says "wakes up" after the growl,
// pline.c:280-281 clears last_msg): monflee says its own line
#[test]
fn a_growl_that_wakes_another_is_not_the_last_line() {
    let mut w = room();
    let struck = peaceful(&mut w, M::LITTLE_DOG, at(HERO.0 + 1, HERO.1));
    let friend = peaceful(&mut w, M::LITTLE_DOG, at(HERO.0 + 4, HERO.1));
    asleep(&mut w, M::JACKAL, at(HERO.0 + 6, HERO.1 + 2));
    let draw = |func: &str, arg: i64, result: i64| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: String::new(),
    };
    // the friend: rn2(3) of the kin, rn2(4) growls, rn2(6) flees, rn2(25)
    let draws = [(3, 0), (4, 0), (6, 1), (25, 3)];
    w.attach_tape(draws.iter().map(|&(n, r)| draw("rn2", n, r)).collect());
    let mut events = Vec::new();
    w.peacefuls_respond(struck, &mut events);
    assert_eq!(w.tape_left(), 0);
    assert!(said(&events, "The little dog growls!"), "{events:?}");
    assert!(said(&events, "The jackal wakes up."), "{events:?}");
    assert!(said(&events, "The little dog turns to flee."), "{events:?}");
    assert!(!said(&events, "And then starts to flee."), "{events:?}");
    assert_eq!(w.arena.actors[friend].mon.mfleetim, 18);
}

// GR8-2: mon.c:4243-4252 (exclaimed is `iflags.last_msg == PLNMSG_GROWL`);
// a helpless kin's growl says nothing (sounds.c:406-407) and leaves
// last_msg to the struck one's growl (mon.c:4308, sounds.c:417)
#[test]
fn a_paralysed_kin_after_the_struck_ones_growl_starts_to_flee() {
    let mut w = room();
    let struck = peaceful(&mut w, M::LITTLE_DOG, at(HERO.0 + 1, HERO.1));
    let kin = peaceful(&mut w, M::LITTLE_DOG, at(HERO.0 + 3, HERO.1));
    for dog in [struck, kin] {
        w.arena.actors[dog].tameness = 0;
    }
    w.arena.actors[kin].mon.mcanmove = false;
    let draw = |(n, result): (i64, i64)| Draw {
        func: "rn2".into(),
        args: vec![n],
        result,
        site: String::new(),
    };
    // the kin: rn2(3) of the kin, rn2(4) growls, rn2(6) flees, rn2(25)
    w.attach_tape([(3, 0), (4, 0), (6, 1), (25, 3)].map(draw).to_vec());
    let mut events = Vec::new();
    w.setmangry(struck, true, &mut events);
    assert_eq!(w.tape_left(), 0);
    let lines: Vec<&str> = (events.iter())
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        lines,
        ["The little dog growls!", "And then starts to flee."]
    );
    assert_eq!(w.arena.actors[kin].mon.mfleetim, 18);
}

// F140: mon.c:4243-4252 reads iflags.last_msg, which a growl of the last
// command leaves set (pline.c:281 clears it only with a later line), also
// across a save: a kin whose growl says nothing exclaims after it
#[test]
fn a_growl_that_ended_the_last_command_makes_a_silent_kin_exclaim() {
    for told_since in [false, true] {
        let mut w = room();
        let struck = peaceful(&mut w, M::LITTLE_DOG, at(HERO.0 + 1, HERO.1));
        let kin = peaceful(&mut w, M::LITTLE_DOG, at(HERO.0 + 3, HERO.1));
        let barker = spawn(&mut w, M::JACKAL, at(HERO.0 - 2, HERO.1));
        for dog in [struck, kin] {
            w.arena.actors[dog].tameness = 0;
            w.arena.actors[dog].mon.mcanmove = false; // its growl says nothing
        }
        let mut last = Vec::new();
        w.growl(barker, &mut last);
        if told_since {
            let text = "You hear some noises in the distance.".to_string();
            last.push(GameEvent::LogMessage { text });
        }
        w.record_events(&last);
        assert!(said(&last, "growls"), "{last:?}");
        // the flag and its line are saved between the commands
        let json = w.to_save_json().unwrap();
        let mut w =
            SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
        let draw = |(n, result): (i64, i64)| Draw {
            func: "rn2".into(),
            args: vec![n],
            result,
            site: String::new(),
        };
        // the kin: rn2(3) of the kin, rn2(4) growls, rn2(6) flees, rn2(25)
        w.attach_tape([(3, 0), (4, 0), (6, 1), (25, 3)].map(draw).to_vec());
        let mut events = Vec::new();
        w.setmangry(struck, true, &mut events);
        assert_eq!(w.tape_left(), 0);
        let exclaims = said(&events, "And then starts to flee.");
        assert_eq!(exclaims, !told_since, "{events:?}");
        // monflee's own line for one that cannot move
        assert_eq!(said(&events, "seems to flinch"), told_since, "{events:?}");
    }
}
