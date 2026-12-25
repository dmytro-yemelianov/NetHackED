//! Growing up and the species of an egg: C `little_to_big`, `big_to_little`
//! (mondata.c), `can_be_hatched` and `dead_species` (mon.c).

use super::*;
use crate::oracle::Draw;
use nethacked_core::genocide::apply_genocide;
use nethacked_types::{GenocideRegistry, GenocideTarget};

fn world() -> SimulationWorld {
    SimulationWorld::new_with_seed(1)
}

fn at(w: &SimulationWorld, pm: M) -> Mndx {
    w.species_index(pm).expect("a C species")
}

fn registry_without(species: &str) -> GenocideRegistry {
    let mut registry = GenocideRegistry::default();
    apply_genocide(&mut registry, GenocideTarget::Species(species.into()));
    registry
}

/// `can_be_hatched(pm)` with `breeder` as the result of its `rn2(77)`, or
/// with no draw allowed.
fn hatched(pm: M, breeder: Option<i64>) -> Option<M> {
    let mut w = world();
    let draw = |result| Draw {
        func: "rn2".into(),
        args: vec![77],
        result,
        site: "can_be_hatched mon.c:5561".into(),
    };
    w.attach_tape(breeder.into_iter().map(draw).collect());
    let m = at(&w, pm);
    let egg = w.can_be_hatched(m);
    assert_eq!(w.tape_left(), 0, "{pm:?} takes C's draw");
    egg.map(|m| w.ruleset.monsters[m].id.expect("a C species"))
}

#[test]
fn every_row_of_grownups_grows_by_its_first_match() {
    for (i, &(little, big)) in GROWNUPS.iter().enumerate() {
        // C's loops break at the first row: an earlier one wins
        let up = GROWNUPS[..i].iter().find(|r| r.0 == little);
        let down = GROWNUPS[..i].iter().find(|r| r.1 == big);
        assert_eq!(little_to_big(little), up.map_or(big, |r| r.1));
        assert_eq!(big_to_little(big), down.map_or(little, |r| r.0));
    }
    // one step of a longer line, and the first of five rows
    assert_eq!(little_to_big(M::LITTLE_DOG), M::DOG);
    assert_eq!(big_to_little(M::LARGE_DOG), M::DOG);
    assert_eq!(little_to_big(M::URUK_HAI), M::ORC_CAPTAIN);
    assert_eq!(big_to_little(M::ORC_CAPTAIN), M::ORC);
    assert_eq!(big_to_little(M::ELF_NOBLE), M::ELF);
}

#[test]
fn a_species_without_a_row_is_its_own_form() {
    let w = world();
    let ids: Vec<M> = w.ruleset.monsters.iter().filter_map(|d| d.id).collect();
    let (mut no_big, mut no_little) = (0, 0);
    for m in ids {
        if !GROWNUPS.iter().any(|r| r.0 == m) {
            assert_eq!(little_to_big(m), m);
            no_big += 1;
        }
        if !GROWNUPS.iter().any(|r| r.1 == m) {
            assert_eq!(big_to_little(m), m);
            no_little += 1;
        }
    }
    assert!(no_big > 300 && no_little > 300);
    assert_eq!(little_to_big(M::KILLER_BEE), M::KILLER_BEE);
    assert_eq!(little_to_big(M::GARGOYLE), M::GARGOYLE);
}

#[test]
fn a_baby_and_its_adult_lay_the_adults_egg() {
    // C draws BREEDER_EGG for every layer, whatever comes of it
    for roll in [0, 1] {
        for (baby, adult) in [
            (M::CHICKATRICE, M::COCKATRICE),
            (M::BABY_RED_DRAGON, M::RED_DRAGON),
            (M::BABY_CROCODILE, M::CROCODILE),
        ] {
            assert_eq!(hatched(baby, Some(roll)), Some(adult));
            assert_eq!(hatched(adult, Some(roll)), Some(adult));
        }
        // the ranger's nemesis lays a plain scorpion's
        assert_eq!(hatched(M::SCORPIUS, Some(roll)), Some(M::SCORPION));
    }
    assert_eq!(hatched(M::LITTLE_DOG, None), None);
}

#[test]
fn bees_and_gargoyles_hatch_as_c_says() {
    for common in [M::KILLER_BEE, M::GARGOYLE] {
        assert_eq!(hatched(common, None), Some(common));
    }
    for breeder in [M::QUEEN_BEE, M::WINGED_GARGOYLE] {
        assert_eq!(hatched(breeder, Some(0)), Some(breeder));
        for roll in [1, 76] {
            assert_eq!(hatched(breeder, Some(roll)), None);
        }
    }
}

#[test]
fn genocide_of_the_little_form_kills_the_egg() {
    let mut w = world();
    let (little, big) = (at(&w, M::CHICKATRICE), at(&w, M::COCKATRICE));
    assert!(!w.dead_species(big, true));
    w.genocide_registry = registry_without("chickatrice");
    assert!(w.dead_species(big, true) && !w.dead_species(big, false));
    assert!(w.dead_species(little, true) && w.dead_species(little, false));
    // not the other way: big_to_little(little) is itself
    w.genocide_registry = registry_without("cockatrice");
    assert!(w.dead_species(big, true) && !w.dead_species(little, true));
}

// C: mkobj.c:1325 set_corpsenm keeps the time an egg has left; timeout.c:994
// attach_egg_hatch_timeout draws one only when there is none
#[test]
fn an_egg_given_a_species_twice_draws_its_hatching_once() {
    let mut w = world();
    let place = w.birthplace();
    let floor = nethacked_arena::ItemLocation::Floor(w.hero_coord());
    let egg = (w.ruleset)
        .create_item_record_by_id(K::EGG, floor, nethacked_types::Buc::Uncursed)
        .expect("an egg");
    let egg = w.arena.spawn_item(egg);
    let hatch = |arg, result| Draw {
        func: "rnd".into(),
        args: vec![arg],
        result,
        site: "attach_egg_hatch_timeout timeout.c:996".into(),
    };
    let (chick, dragon) = (at(&w, M::CHICKATRICE), at(&w, M::YELLOW_DRAGON));
    let due = w.scheduler.turn + 152;
    w.attach_tape(vec![hatch(151, 7), hatch(152, 151)]);
    w.set_corpsenm(egg, Some(chick), place);
    assert_eq!((w.tape_left(), hatch_at(&w, egg)), (0, due));
    // no draw is left on the tape: another would panic
    w.set_corpsenm(egg, Some(dragon), place);
    assert_eq!(hatch_at(&w, egg), due);
    assert_eq!(w.corpsenm(egg), Some(dragon));
    w.set_corpsenm(egg, None, place);
    assert_eq!(hatch_at(&w, egg), 0, "an egg of nothing never hatches");
}

/// The turn the egg's `HATCH_EGG` timer runs out, 0 without one.
fn hatch_at(w: &SimulationWorld, egg: ItemId) -> u64 {
    let egg = crate::object_timers::ObjectTimerTarget::Active(egg);
    w.peek_timer(crate::object_timers::ObjectTimerKind::HatchEgg, egg)
}
