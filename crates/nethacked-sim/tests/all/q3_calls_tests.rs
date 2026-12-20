//! The C calls that card Q3 makes in the ports of cards E1 to Y1: muse.c's
//! `mhe`, which is `pronoun_gender(mtmp, PRONOUN_HALLU)` and draws `rn2(4)`
//! for a hallucinating hero (mondata.c:1199).

use nethacked_arena::{ActorId, ActorSex, ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_sim::{Buc, SimulationWorld};

#[path = "support/gear.rs"]
mod gear;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack_hero.rs"]
mod pack_hero;
use gear::{give, monster, said, tape};
use pack_hero::{hero, new_object};

/// C's `MUSE_BAG` of `has_misc` (muse.c:2092).
const BAG: i32 = 10;

/// A male gnome next to the hero with a sack of three things.
fn gnome_with_sack(w: &mut SimulationWorld) -> (ActorId, ItemId) {
    let gnome = monster(w, "gnome", 11);
    let a = &mut w.arena.actors[gnome];
    (a.hp, a.max_hp, a.sex) = (50, 50, Some(ActorSex::Male));
    (a.mon.mux, a.mon.muy) = (10, 5);
    let sack = give(w, gnome, K::SACK, Buc::Uncursed, 0);
    for kind in [K::DART, K::ARROW, K::DAGGER] {
        new_object(w, kind, ItemLocation::InContainer(sack), Buc::Uncursed, 0);
    }
    (gnome, sack)
}

/// `use_misc` of the bag: its answer and its lines.
fn loot(w: &mut SimulationWorld, mon: ActorId, sack: ItemId) -> (i32, Vec<String>) {
    (w.attack.muse.misc, w.attack.muse.has_misc) = (Some(sack), BAG);
    let mut ret = 0;
    let lines = said(w, |w, ev| ret = w.use_misc(mon, ev));
    (ret, lines)
}

// C: muse.c mloot_container (muse.c:2296-2301, 2350-2352)
#[test]
fn a_hallucinating_hero_hears_a_random_pronoun_drawn_once_for_the_loot() {
    let mut w = hero();
    let (gnome, sack) = gnome_with_sack(&mut w);
    w.hero.afflictions.transient.hallucinating = 50;
    // two things; between the count and the first pick, mhe's rn2(4): 1 is
    // genders[1], "she", for the male gnome
    let draws = [
        ("rn2", 10, 5),
        ("rn2", 4, 1),
        ("rn2", 4, 1),
        ("rn2", 3, 2),
        ("rn2", 3, 1),
        ("rn2", 2, 0),
    ];
    tape(&mut w, &draws);
    let (ret, lines) = loot(&mut w, gnome, sack);
    assert_eq!((ret, w.tape_left()), (2, 0), "{lines:?}");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[1].starts_with("She removes "), "{lines:?}");
}

// C: muse.c mloot_container (muse.c:2297: mpronounbuf only if vismon)
#[test]
fn an_unseen_looter_draws_no_pronoun() {
    let mut w = hero();
    let (gnome, sack) = gnome_with_sack(&mut w);
    w.hero.afflictions.transient.hallucinating = 50;
    w.arena.actors[gnome].mon.minvis = true;
    let draws = [
        ("rn2", 10, 5),
        ("rn2", 4, 1),
        ("rn2", 3, 2),
        ("rn2", 3, 1),
        ("rn2", 2, 0),
    ];
    tape(&mut w, &draws);
    let (ret, lines) = loot(&mut w, gnome, sack);
    assert_eq!((ret, w.tape_left()), (2, 0), "{lines:?}");
    assert!(lines.is_empty(), "{lines:?}");
}
