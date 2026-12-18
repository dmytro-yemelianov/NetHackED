//! D2: a monster grows up (C makemon.c `grow_up`; mondata.c `little_to_big`).
//! The growths of the traces come first; below them the lines of C that no
//! trace reaches.

#[path = "support/death.rs"]
mod death;
#[path = "support/gear.rs"]
mod gear;
#[path = "support/pack_hero.rs"]
mod pack_hero;

use death::{agrees, deaths_with, AFTER};
use gear::{monster, said};
use nethacked_arena::ActorId;
use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_sim::mdeath::KilledHow;
use nethacked_sim::SimulationWorld;
use nethacked_types::DamageType;
use pack_hero::hero;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// [`AFTER`] without `grow_up`: the growth is the death's here.
fn after_growth() -> Vec<&'static str> {
    AFTER.into_iter().filter(|c| *c != "grow_up").collect()
}

/// The tame monster of a world.
fn the_pet(w: &SimulationWorld) -> ActorId {
    let mut pets = w.fmon().into_iter().filter(|m| w.arena.actors[*m].is_tame);
    pets.next().expect("a pet")
}

// C: mhitm.c mdamagem (monkilled, then grow_up), makemon.c:2051 grow_up
#[test]
fn every_growth_of_a_pet_by_a_kill_agrees() {
    let after = after_growth();
    let mut replayed = 0;
    for trace in ["death-growup", "death-wraith"] {
        for d in deaths_with(trace, |m| m == "The newt is killed!", &after, None) {
            let gone = d.gone();
            let [m_id] = gone.as_slice() else {
                continue; // which newt it was is not known
            };
            let Some(newt) = nethacked_sim::oracle::mon_by_id(&d.world, *m_id) else {
                continue;
            };
            let pet = the_pet(&d.world);
            let how = KilledHow::Attack(DamageType::Phys);
            agrees(&d, |w, ev| {
                w.monkilled(newt, Some(""), how, ev);
                w.grow_up(pet, Some(newt), ev);
            });
            replayed += 1;
        }
    }
    assert!(replayed >= 10, "{replayed} growths replayed");
}

// C: dogmove.c dog_eat (grow_up(mtmp, NULL) for a wraith), makemon.c:2100
#[test]
fn a_wraith_corpse_raises_the_pet_of_the_trace() {
    let after = after_growth();
    let ate = |m: &str| m.ends_with("eats a wraith corpse.");
    let meals = deaths_with("death-wraith", ate, &after, Some("grow_up"));
    assert!(!meals.is_empty());
    for d in meals {
        let pet = the_pet(&d.world);
        let level = d.world.arena.actors[pet].level;
        let r = agrees(&d, |w, ev| {
            w.grow_up(pet, None, ev);
        });
        assert_eq!(r.world.arena.actors[pet].level, level + 1);
    }
}

/// The C index of a monster's species.
fn species(w: &SimulationWorld, mon: ActorId) -> Pm {
    let def = w.ruleset.monster_for_actor(&w.arena.actors[mon]);
    def.and_then(|d| d.id).expect("a species of C")
}

/// A tame monster of the species next to the hero.
fn pet(w: &mut SimulationWorld, name: &str) -> ActorId {
    let mon = monster(w, name, 11);
    let m = &mut w.arena.actors[mon];
    (m.is_tame, m.tameness, m.is_peaceful) = (true, 10, true);
    mon
}

// C: makemon.c:2120-2152 (a new species when the level allows it)
#[test]
fn a_kitten_grows_into_a_housecat() {
    let mut w = hero();
    let kitten = pet(&mut w, "kitten");
    let lines = said(&mut w, |w, ev| {
        for _ in 0..40 {
            if species(w, kitten) != Pm::KITTEN {
                break;
            }
            w.grow_up(kitten, None, ev);
        }
    });
    assert_eq!(species(&w, kitten), Pm::HOUSECAT);
    assert!(
        lines.contains(&"Your kitten grows up into a housecat.".to_string()),
        "{lines:?}"
    );
}

// C: makemon.c:2085-2102 (the threshold of a level), makemon.c:2120 (one
// level at a time)
#[test]
fn a_pet_grows_one_level_at_a_time() {
    let mut w = hero();
    let dog = pet(&mut w, "little dog");
    let newt = monster(&mut w, "newt", 12);
    w.arena.actors[newt].level = 30; // a big victim gives many points
    for _ in 0..20 {
        let before = w.arena.actors[dog].level;
        said(&mut w, |w, ev| {
            w.grow_up(dog, Some(newt), ev);
        });
        let m = &w.arena.actors[dog];
        assert!(m.level <= before + 1, "{} after {before}", m.level);
        assert!(m.hp <= m.max_hp);
    }
}

// C: makemon.c:2122-2131 (the bigger species is genocided: it dies, and
// grow_up gives no species, GR4-10)
#[test]
fn a_genocided_adult_kills_the_young_one() {
    let mut w = hero();
    let kitten = pet(&mut w, "kitten");
    w.genocide_registry
        .genocided_species
        .insert("housecat".into());
    let mut last = Some(0);
    let lines = said(&mut w, |w, ev| {
        for _ in 0..40 {
            last = w.grow_up(kitten, None, ev);
            if last.is_none() {
                break;
            }
        }
    });
    assert_eq!(last, None, "it died of it");
    assert_eq!(w.arena.actors[kitten].hp, 0);
    let line = "As the kitten grows up into a housecat, it dies!";
    assert!(lines.iter().any(|l| l == line), "{lines:?}");
    assert_eq!(
        species(&w, kitten),
        Pm::HOUSECAT,
        "it died as what it became"
    );
}

// C: makemon.c:2125-2132 mondied; mon.c:892-893 (genocide sets G_NOCORPSE,
// read.c:2964): a horse, big enough for a corpse always, leaves none
#[test]
fn a_young_one_dead_of_a_genocided_adult_leaves_no_corpse() {
    let mut w = hero();
    let pony = pet(&mut w, "pony");
    let at = w.arena.actors[pony].coord;
    w.genocide_registry.genocided_species.insert("horse".into());
    said(&mut w, |w, ev| while w.grow_up(pony, None, ev).is_some() {});
    assert_eq!(w.arena.actors[pony].hp, 0);
    assert_eq!(w.arena.items_at_floor(at), Vec::new(), "no horse corpse");
}

// C: mhitm.c mdamagem (d(1, 6) at mhitm.c:1025, monkilled, then grow_up of
// the killer); makemon.c:2095 (rnd(m_lev + 1) of a level 0 newt is 1:
// the maximum grows by one)
#[test]
fn a_pet_that_kills_grows() {
    let mut w = hero();
    let dog = pet(&mut w, "little dog");
    let newt = monster(&mut w, "newt", 12);
    let hp = w.arena.actors[dog].max_hp;
    let draw = |func: &str, args: Vec<i64>, result| nethacked_sim::oracle::Draw {
        func: func.into(),
        args,
        result,
        site: String::new(),
    };
    // the bite hits (rnd(20) of mattackm) for six
    w.attach_open_tape(vec![draw("rnd", vec![20], 1), draw("d", vec![1, 6], 6)]);
    said(&mut w, |w, ev| {
        w.mattackm(dog, newt, ev);
    });
    assert_eq!(w.tape_taken(), 2);
    assert_eq!(w.arena.actors.get(newt).map_or(0, |m| m.hp), 0);
    assert_eq!(w.arena.actors[dog].max_hp, hp + 1);
}
