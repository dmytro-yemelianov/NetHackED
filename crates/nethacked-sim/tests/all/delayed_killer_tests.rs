//! Q4, F160: the killer that waits for the end of a slow death (C end.c
//! `delayed_killer`, `find_delayed_killer`, `dealloc_killer`; potion.c
//! `make_stoned`, `make_slimed`, `make_sick`; timeout.c `nh_timeout`).

use nethacked_arena::ActorId;
use nethacked_data::Prop;
use nethacked_sim::end::EndHow;
use nethacked_sim::mhitm_ad::MhitmData;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Attack, AttackType, DamageType, Locale};
use rand::SeedableRng;

use crate::elements_tests::{lines, naked};

/// C `KILLED_BY_AN`, `KILLED_BY`.
const AN: i32 = 0;
const BY: i32 = 1;
/// C `SICK_VOMITABLE`, `SICK_NONVOMITABLE` (you.h:399-400).
const FOOD: i32 = 1;
const ILL: i32 = 2;

/// The chain as (id, name), its head first.
fn chain(w: &SimulationWorld) -> Vec<(i32, &str)> {
    let list = w.ending.delayed_killers.iter();
    list.map(|k| (k.id, k.killer.name.as_str())).collect()
}

fn monster(w: &mut SimulationWorld, name: &str) -> ActorId {
    let here = w.hero_coord();
    w.spawn_monster_by_name(name, here).unwrap()
}

/// Rests until the hero dies: how, and the end's line in both languages.
fn death(w: &mut SimulationWorld) -> (EndHow, String, String) {
    for _ in 0..12 {
        if w.game_end().is_some() {
            break;
        }
        w.step_menu_requested(ActionAst::Wait);
    }
    assert!(w.ending.delayed_killers.is_empty(), "the killer was used");
    let end = w.game_end().expect("the hero is dead");
    let text = |locale| end.killer.text(end.how, locale);
    (end.how, text(Locale::En), text(Locale::Uk))
}

// C: end.c delayed_killer, dealloc_killer; potion.c make_stoned
#[test]
fn a_new_killer_heads_the_chain_and_a_cure_takes_only_its_own() {
    let (mut w, ev) = (naked(), &mut Vec::new());
    w.make_stoned(5, None, AN, Some("cockatrice"), ev);
    w.make_sick(20, Some("Demogorgon"), false, ILL, ev);
    let (stoned, sick) = (Prop::Stoned as i32, Prop::Sick as i32);
    assert_eq!((stoned, sick), (18, 17)); // prop.h:36-37
    assert_eq!(chain(&w), [(sick, "Demogorgon"), (stoned, "cockatrice")]);
    // already turning to stone: the first cause stays
    w.make_stoned(3, None, BY, Some("Medusa"), ev);
    assert_eq!(chain(&w)[1], (stoned, "cockatrice"));
    // sick again: the new cause, in its place
    w.make_sick(10, Some("Juiblex"), false, FOOD, ev);
    assert_eq!(chain(&w), [(sick, "Juiblex"), (stoned, "cockatrice")]);
    // the food poisoning passes, the illness and its killer stay
    w.make_sick(0, None, false, FOOD, ev);
    assert_eq!(chain(&w)[0], (sick, "Juiblex"));
    w.make_sick(0, None, false, ILL, ev);
    assert_eq!(chain(&w), [(stoned, "cockatrice")]);
    w.make_stoned(0, None, 0, None, ev);
    assert_eq!(chain(&w), []);
}

// C: uhitm.c do_stone_u; timeout.c nh_timeout (STONED)
#[test]
fn a_statue_was_petrified_by_who_touched_her() {
    let mut w = naked();
    let trice = monster(&mut w, "cockatrice");
    assert_eq!(w.do_stone_u(trice, &mut Vec::new()), 1);
    w.mondead(trice, &mut Vec::new());
    let (how, en, uk) = death(&mut w);
    assert_eq!(how, EndHow::Stoning);
    assert_eq!(en, "petrified by a cockatrice");
    assert!(!uk.contains("cockatrice"), "{uk}");

    // Medusa is unique, and her name a proper one: KILLED_BY without "the"
    let mut w = naked();
    let medusa = monster(&mut w, "Medusa");
    w.do_stone_u(medusa, &mut Vec::new());
    w.mondead(medusa, &mut Vec::new());
    assert_eq!(death(&mut w).1, "petrified by Medusa");

    // an egg names no one (mthrowu.c:783): C's default
    let mut w = naked();
    w.make_stoned(5, None, BY, Some(""), &mut Vec::new());
    assert_eq!(death(&mut w).1, "killed by petrification");
}

// C: uhitm.c mhitm_ad_slim; timeout.c slimed_to_death
#[test]
fn a_slimed_hero_was_turned_by_the_slime() {
    let mut w = naked();
    let pid = w.player_id;
    let slime = monster(&mut w, "green slime");
    let touch = Attack {
        at: AttackType::Touch,
        ad: DamageType::Slime,
        n: 1,
        d: 4,
    };
    let mut mhm = MhitmData::default();
    w.mhitm_adtyping(slime, &touch, pid, &mut mhm, &mut Vec::new());
    assert_eq!(chain(&w), [(Prop::Slimed as i32, "green slime")]);
    w.mondead(slime, &mut Vec::new());
    let (how, en, _) = death(&mut w);
    assert_eq!(how, EndHow::TurnedSlime);
    assert_eq!(en, "turned to slime by a green slime");

    // sucked in with the tentacles (uhitm.c:3199) it names no one
    let mut w = naked();
    w.make_slimed(4, None, &mut Vec::new());
    assert_eq!(death(&mut w).1, "turned into green slime");
}

// C: timeout.c nh_timeout (SICK): name_to_mon of the killer
#[test]
fn an_illness_names_its_cause_with_the_article_of_its_kind() {
    for (cause, want) in [
        (Some("Demogorgon"), "poisoned by Demogorgon"),
        (Some("Oracle"), "poisoned by the Oracle"),
        (Some("giant louse"), "poisoned by a giant louse"),
        (None, "poisoned"),
    ] {
        let mut w = naked();
        w.make_sick(2, cause, false, ILL, &mut Vec::new());
        let (how, en, _) = death(&mut w);
        assert_eq!(how, EndHow::Poisoning);
        match cause {
            Some(_) => assert_eq!(en, want),
            // done()'s deaths[POISONING] (end.c:78)
            None => assert_eq!(w.game_end().unwrap().killer.name, want),
        }
    }
}

// C: timeout.c nh_timeout (SICK): she may get over food poisoning
#[test]
fn a_recovered_hero_forgets_the_killer() {
    let recovers = |seed: u64| {
        let mut w = naked();
        w.rng = SeedableRng::seed_from_u64(seed);
        w.make_sick(1, Some("rotted newt corpse"), false, FOOD, &mut Vec::new());
        assert_eq!(chain(&w).len(), 1);
        let said = lines(&w.step_menu_requested(ActionAst::Wait));
        assert_eq!(chain(&w), []);
        said.contains(&"You have recovered from your illness.".to_string())
            && w.game_end().is_none()
    };
    assert!((0..200).any(recovers));
}
