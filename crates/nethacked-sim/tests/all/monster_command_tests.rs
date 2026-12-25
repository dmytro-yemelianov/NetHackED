//! Card H2 of M7c: the hero who hides or poses, where no trace goes.

use nethacked_arena::MApType;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, SimulationWorld};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::in_form;
use crate::y1_form_tests::pack_hero::act;
use walk::{at, drop_at, spawn};

/// The hero in the form of `pm` who hides; a jackal beside her knows her square.
fn hidden(pm: M) -> SimulationWorld {
    let mut w = in_form(pm, (38, 40));
    w.arena.actors.retain(|id, _| id == w.player_id);
    let here = w.hero_coord();
    spawn(&mut w, M::JACKAL, at(here.x + 1, here.y));
    w.plight.uundetected = true;
    w
}

/// What is said until a monster has come upon her.
fn turns(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    (0..3).flat_map(|_| act(w, action.clone())).collect()
}

fn says(said: &[String], start: &str, end: &str) {
    let found = |l: &String| l.starts_with(start) && l.ends_with(end);
    assert!(said.iter().any(found), "{start} .. {end}: {said:?}");
}

// A piercer and a mimic have no eyes: what finds them is "it".
// C: mhitu.c mattacku, u.uundetected
#[test]
fn a_piercer_falls_on_the_monster_that_finds_it() {
    let mut w = hidden(M::ROCK_PIERCER);
    let here = w.hero_coord();
    let said = turns(&mut w, ActionAst::Search);
    says(&said, "You fall from the ", "!");
    says(&said, "It is ", "hit by a falling piercer (you)!");
    assert!(!w.plight.uundetected);
    assert_ne!(w.hero_coord(), here, "the jackal has her place");
}

// C: mhitu.c mattacku, u.uundetected
#[test]
fn a_snake_is_found_under_its_object() {
    let mut w = hidden(M::SNAKE);
    let here = w.hero_coord();
    drop_at(&mut w, here, K::FOOD_RATION);
    let said = turns(&mut w, ActionAst::Sit);
    says(
        &said,
        "Wait, jackal!  There's a snake named ",
        " hiding under an uncursed food ration!",
    );
}

// C: mhitu.c mattacku, U_AP_TYPE
#[test]
fn a_mimic_holds_the_monster_that_touches_it() {
    let mut w = hidden(M::LARGE_MIMIC);
    w.plight.uundetected = false;
    w.arena.actors[w.player_id].mon.pose(MApType::Object, 0);
    let said = turns(&mut w, ActionAst::Search);
    says(&said, "It gets stuck on you.", "");
    assert!(w.plight.ustuck.is_some());
    assert_eq!(w.arena.actors[w.player_id].mon.m_ap_type, MApType::Nothing);
}

// C: pickup.c pickup, hideunder
#[test]
fn who_takes_what_she_hides_under_is_not_hidden() {
    let mut w = in_form(M::CENTIPEDE, (38, 40));
    let here = w.hero_coord();
    drop_at(&mut w, here, K::FOOD_RATION);
    act(&mut w, ActionAst::Monster);
    assert!(w.plight.uundetected);
    act(&mut w, ActionAst::PickUp);
    assert!(!w.plight.uundetected);
}
