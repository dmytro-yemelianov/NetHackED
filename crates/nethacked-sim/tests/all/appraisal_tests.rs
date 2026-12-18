//! What a shopkeeper asks and offers for a thing the hero does not know
//! (C shk.c get_cost, set_cost).

use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, Buc, Coord};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{carry_spe, hero, index, lines};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The shopkeeper's line for one `kind` in the pack of a game of `seed`.
fn appraised(seed: u64, kind: K, known: bool) -> String {
    let mut w = hero();
    w.seed = seed;
    let at = Coord::new_unchecked(12, 5);
    let keeper = w.spawn_monster_by_name("newt", at).unwrap();
    w.arena.actors[keeper].name = "shopkeeper".into();
    let id = carry_spe(&mut w, kind, Buc::Uncursed, 0);
    w.arena.items[id].obj.o_id = 5;
    if known {
        w.makeknown(kind);
    }
    let i = index(&w, id);
    lines(&w.step_player_action(ActionAst::PriceCheck(i))).join(" ")
}

/// C charges an unknown piece of glass as a ruby or as a jasper, the same for
/// a whole game, and offers for both by their place in the list of gems.
#[test]
fn an_appraisal_does_not_tell_glass_from_a_gem() {
    let asks = |line: &str, zm: u32| line.contains(&format!("sell it for {zm} zm"));
    let mut passed = [false; 2];
    for seed in 0..600 {
        let line = appraised(seed, K::WORTHLESS_RED_GLASS, false);
        assert!(line.contains("red gem"), "{line}");
        // CHA 10: a third more than the 3500 of a ruby, the 500 of a jasper
        let (ruby, jasper) = (asks(&line, 4667), asks(&line, 667));
        assert!(ruby != jasper, "{line}");
        passed[usize::from(jasper)] = true;
    }
    assert_eq!(passed, [true; 2]);
    assert!(asks(&appraised(1, K::RUBY, false), 4667));
    let known = appraised(1, K::WORTHLESS_RED_GLASS, true);
    assert!(asks(&known, 7), "{known}"); // nothing costs 5
}

/// An offer for an unknown gem says nothing of its price.
#[test]
fn an_offer_for_an_unknown_gem_is_a_few_coins() {
    for kind in [K::DIAMOND, K::RUBY, K::WORTHLESS_RED_GLASS] {
        let line = appraised(1, kind, false);
        let (_, rest) = line.split_once("I'll give you ").unwrap();
        let zm: u32 = rest.split_once(' ').unwrap().0.parse().unwrap();
        assert!((3..=8).contains(&zm), "{line}");
    }
    assert!(appraised(1, K::DIAMOND, true).contains("give you 2000 zm"));
}
