//! The kick of a tree, where no trace goes.

use nethacked_arena::ActorRecord;
use nethacked_core::ActionAst;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

use crate::y1_form_tests::pack_hero::{act, hero};

const TREE: Coord = Coord::new_unchecked(11, 5);
const FRUIT: [K; 5] = [K::APPLE, K::ORANGE, K::PEAR, K::BANANA, K::EUCALYPTUS_LEAF];

/// One kick by the dice of `seed` at a tree in this state, and its state then.
fn kicked(seed: u64, was: (bool, bool)) -> (SimulationWorld, Vec<String>, (bool, bool)) {
    let mut w = hero();
    let (looted, swarm) = was;
    w.level.set_tile(TREE, Tile::Tree { looted, swarm });
    one_hero::dice(&mut w, seed);
    let said = act(&mut w, ActionAst::Kick(TREE));
    let Tile::Tree { looted, swarm } = *w.level.get_tile(TREE) else {
        panic!("a tree stays")
    };
    (w, said, (looted, swarm))
}

/// How many pieces of fruit lie about.
fn fruit(w: &SimulationWorld) -> u32 {
    (w.arena.items.iter())
        .filter(|(_, i)| w.otyp_of(i).is_some_and(|k| FRUIT.contains(&k)))
        .map(|(_, i)| i.quantity)
        .sum()
}

fn bees(w: &SimulationWorld) -> usize {
    let bee = |a: &ActorRecord| w.ruleset.monster_for_actor(a).and_then(|d| d.id);
    (w.arena.actors.values())
        .filter(|a| bee(a) == Some(M::KILLER_BEE) && !a.is_peaceful)
        .count()
}

/// How many the line of what is caught names.
fn caught(said: &[String]) -> u32 {
    let line = said.iter().find(|l| l.contains("caught in the branches"));
    line.map_or(0, |l| l.split(' ').next().unwrap().parse().unwrap())
}

// C: dokick.c kick_nondoor: nothing, fruit or trouble? 75:23.5:1.5%
#[test]
fn a_tree_gives_its_fruit_once_or_its_bees() {
    let (mut shed, mut swarmed, mut ouch, mut hummed) = (0, 0, 0, 0);
    for seed in 0..300 {
        let (w, said, now) = kicked(seed, (false, false));
        let says = |part: &str| said.iter().any(|l| l.contains(part));
        assert_eq!(w.scheduler.turn, hero().scheduler.turn + 1, "{said:?}");
        hummed += usize::from(says("a low buzzing."));
        match now {
            (true, false) => {
                assert!(says("fall from the tree!"), "{said:?}");
                let all = fruit(&w) + caught(&said);
                assert!((2..=8).contains(&fruit(&w)), "{said:?}");
                // what flew but came back to the tree lies under it as well
                assert!((2..=16).contains(&all), "{said:?}");
                shed += 1;
            }
            (false, true) => {
                assert!(says("You've attracted the tree's former occupants!"));
                assert!((2..=5).contains(&bees(&w)), "{}", bees(&w));
                swarmed += 1;
            }
            (false, false) => {
                assert!(says("Ouch!  That hurts!"), "{said:?}");
                ouch += 1;
            }
            both => panic!("{both:?}"),
        }
    }
    assert!((60..130).contains(&shed), "{shed}");
    assert!((160..240).contains(&ouch), "{ouch}");
    assert!(swarmed > 0 && hummed > 0, "{swarmed} {hummed}");
}

// C: dokick.c kick_nondoor: TREE_LOOTED, TREE_SWARM
#[test]
fn a_looted_tree_has_only_its_bees_left_and_then_nothing() {
    let swarms = (0..60).filter(|s| kicked(*s, (true, false)).2 == (true, true));
    assert!(swarms.count() > 5);
    for seed in 0..60 {
        let (w, said, now) = kicked(seed, (true, true));
        assert_eq!((now, fruit(&w), bees(&w)), ((true, true), 0, 0));
        assert!(said.iter().any(|l| l == "Ouch!  That hurts!"), "{said:?}");
    }
}
