//! M5b C2: a foocubus's seduction (C mhitu.c `doseduce`, `mayberem`), and
//! her question in the middle of the monsters' move.

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ActorSex, ItemId};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm, Prop, WornMask};
use nethacked_sim::attributes::Attr;
use nethacked_sim::oracle::Draw;
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::SimulationWorld;
use nethacked_types::Locale;

use crate::elements_tests::{carry, draw, lines};

/// C's draws, in order.
fn tape(draws: &[(&str, &[i64], i64)]) -> Vec<Draw> {
    draws.iter().map(|(f, a, r)| draw(f, a, *r)).collect()
}

/// A succubus east of the hero, rested; the hero has `cha` Cha.
fn succubus(cha: i32) -> (SimulationWorld, ActorId) {
    let mut w = walk::room();
    w.set_locale(Locale::En);
    w.progress.attr_base[Attr::Cha.index()] = cha;
    w.progress.attr_max[Attr::Cha.index()] = cha;
    let mon = walk::spawn(&mut w, Pm::AMOROUS_DEMON, walk::at(21, 10));
    let m = &mut w.arena.actors[mon];
    m.sex = Some(ActorSex::Female);
    (m.mspec_used, m.is_cancelled, m.mon.msleeping) = (0, false, false);
    w.vision_recalc();
    (w, mon)
}

/// A piece of armor the hero wears.
fn wear(w: &mut SimulationWorld, kind: K, mask: WornMask) -> ItemId {
    let id = carry(w, kind, 1);
    w.setworn(Some(id), mask);
    id
}

/// `doseduce` on C's draws `first`, then the world's own.
fn seduce(
    w: &mut SimulationWorld,
    mon: ActorId,
    first: &[(&str, &[i64], i64)],
) -> (i32, Vec<String>) {
    w.attach_open_tape(tape(first));
    let mut events = Vec::new();
    let ret = w.doseduce(mon, &mut events);
    (ret, lines(&events))
}

/// C mhitu.c:2337: `rn2(20) >= ACURR(A_CHA)`: she says why and takes the
/// cloak off without asking.
#[test]
fn a_plain_hero_hears_take_off_your() {
    let (mut w, mon) = succubus(10);
    let cloak = wear(&mut w, K::LEATHER_CLOAK, WornMask::W_ARMC);
    let (ret, said) = seduce(&mut w, mon, &[("rn2", &[20], 10)]);
    assert_eq!(ret, 1);
    assert_eq!(said[0], "You feel very attracted to the succubus.");
    assert_eq!(
        said[1],
        "The succubus murmurs in your ear, while helping you undress."
    );
    assert_eq!(said[2], "\"Take off your cloak; it's in the way.\"");
    assert_eq!(w.owornmask(cloak).bits(), 0, "the cloak is off");
    assert!(said[3]
        .starts_with("Time stands still while you and the succubus lie in each other's arms..."));
}

/// C mhitu.c:2326-2330: her question answered no: no word, the armor on,
/// and her regret (mhitu.c:2138-2164).
#[test]
fn a_refused_succubus_leaves_the_armor_on() {
    let (mut w, mon) = succubus(18);
    let cloak = wear(&mut w, K::LEATHER_CLOAK, WornMask::W_ARMC);
    let (ret, said) = seduce(
        &mut w,
        mon,
        &[("rn2", &[20], 3), ("rn2", &[2], 1), ("rn2", &[2], 0)],
    );
    assert_eq!(ret, 1, "C's answer cannot make it 0");
    assert_eq!(said.len(), 2, "{said:?}");
    let Some(PendingQuestion::Monster(q)) = &w.pending else {
        panic!("mayberem's y_n");
    };
    assert_eq!(q.prompt, "\"Shall I remove your cloak, dear?\"");
    let mut events = Vec::new();
    let ret = w.finish_monster_question(Reply::No, &mut events);
    assert_eq!(ret, Some(1));
    let said = lines(&events);
    assert_eq!(said[0], "\"You're such a sweet lady; I wish...\"");
    assert!(!said.iter().any(|l| l.contains("Take off")));
    assert_ne!(w.owornmask(cloak).bits(), 0, "the cloak is on");
    assert!(w.pending.is_none());
}

/// C mhitu.c:2322-2324: deafness overrides the question.
#[test]
fn a_deaf_hero_hears_takes_off_your() {
    let (mut w, mon) = succubus(18);
    walk::grant(&mut w, Prop::Deaf);
    let cloak = wear(&mut w, K::LEATHER_CLOAK, WornMask::W_ARMC);
    let (_, said) = seduce(&mut w, mon, &[]);
    assert_eq!(
        said[1],
        "The succubus seems to murmur into your ear, while helping you undress."
    );
    assert_eq!(said[2], "The succubus takes off your cloak.");
    assert_eq!(w.owornmask(cloak).bits(), 0);
}

/// C mhitu.c:2024-2052: a tired or cancelled seducer, and an unresponsive
/// hero, end it with 0.
#[test]
fn a_tired_succubus_has_a_headache() {
    let (mut w, mon) = succubus(10);
    w.arena.actors[mon].mspec_used = 5;
    let (ret, said) = seduce(&mut w, mon, &[]);
    assert_eq!(
        (ret, said),
        (
            0,
            vec!["The succubus acts as though she has got a headache.".to_string()]
        )
    );
    let (mut w, mon) = succubus(10);
    w.arena.actors[mon].is_cancelled = true;
    let (_, said) = seduce(&mut w, mon, &[]);
    assert_eq!(
        said,
        ["The succubus acts as though she has got a severe headache."]
    );
}

/// A world where an incubus's ring question waits (the hero of `one_hero`
/// is female: `could_seduce`): the jackal, born before him, comes after him
/// in `fmon` and has not moved.
fn ring_question(burns: u32) -> Option<(SimulationWorld, ActorId, ActorId, ItemId)> {
    let mut w = walk::room();
    w.set_locale(Locale::En);
    w.progress.attr_base[Attr::Cha.index()] = 18;
    w.progress.attr_max[Attr::Cha.index()] = 18;
    let jackal = walk::spawn(&mut w, Pm::JACKAL, walk::at(28, 10));
    let (mut w, mon) = {
        let mon = walk::spawn(&mut w, Pm::AMOROUS_DEMON, walk::at(21, 10));
        let m = &mut w.arena.actors[mon];
        m.sex = Some(ActorSex::Male);
        (m.mspec_used, m.is_cancelled, m.mon.msleeping) = (0, false, false);
        (w, mon)
    };
    let ring = carry(&mut w, K::RIN_ADORNMENT, 1);
    w.arena.actors[jackal].mon.msleeping = false;
    w.vision_recalc();
    for _ in 0..burns {
        w.rn2(2);
    }
    // the monsters have no movement on the first turn
    for _ in 0..3 {
        w.step_menu_requested(ActionAst::Search);
        if w.pending.is_some() {
            break;
        }
    }
    matches!(w.pending, Some(PendingQuestion::Monster(_))).then_some((w, mon, jackal, ring))
}

/// The first of 80 worlds in which he asks her to wear the ring.
fn first_ring_question() -> (SimulationWorld, ActorId, ActorId, ItemId) {
    (0..80)
        .find_map(ring_question)
        .expect("no ring question in 80 tries")
}

/// C asks in `doseduce` and waits there (mhitu.c:2078): the monsters after
/// him wait too; the answer ends the seduction, then they move.
#[test]
fn a_seduction_question_stops_the_monsters_and_resumes_them() {
    let (mut w, _, jackal, ring) = first_ring_question();
    let Some(PendingQuestion::Monster(q)) = &w.pending else {
        unreachable!()
    };
    // xname before makeknown (mhitu.c:2033-2036): its look, not its name
    assert!(
        q.prompt.starts_with("\"That ")
            && q.prompt
                .ends_with(" ring looks pretty.  Would you wear it for me?\"")
    );
    assert!(!q.prompt.contains("adornment"), "{}", q.prompt);
    let (at, moves, turn) = (
        w.arena.actors[jackal].coord,
        w.arena.actors[jackal].movement,
        w.scheduler.turn,
    );
    // another command is refused while she asks
    w.step_menu_requested(ActionAst::Search);
    assert_eq!((w.arena.actors[jackal].coord, w.scheduler.turn), (at, turn));
    let said = lines(&w.step_player_action(ActionAst::Answer(Reply::Yes)));
    assert!(w.pending.is_none(), "{said:?}");
    assert!(
        w.owornmask(ring).intersects(WornMask::W_RING),
        "she wears it: {said:?}"
    );
    assert!(
        said.iter()
            .any(|l| l.starts_with("The incubus puts the ring of adornment on your ")),
        "{said:?}"
    );
    assert!(
        said.iter().any(|l| l.starts_with("Time stands still")),
        "{said:?}"
    );
    let j = &w.arena.actors[jackal];
    assert!(
        j.coord != at || j.movement != moves,
        "the jackal had its move"
    );
}

/// Her question is saved with the world, and its answer is the same after.
#[test]
fn a_pending_seduction_survives_save_and_load() {
    let (mut w, mon, _, ring) = first_ring_question();
    let json = w.to_save_json().unwrap();
    let mut back =
        SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert_eq!(back.pending, w.pending);
    let said = lines(&w.step_player_action(ActionAst::Answer(Reply::No)));
    let again = lines(&back.step_player_action(ActionAst::Answer(Reply::No)));
    assert_eq!(said, again);
    assert_eq!(
        back.arena.items[ring].location,
        w.arena.items[ring].location
    );
    assert_eq!(back.arena.actors[mon].coord, w.arena.actors[mon].coord);
}
