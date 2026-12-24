//! M7a Y1: the hit points of a form, and what ends one (GR28-1, 3 to 6).

use nethacked_data::MonsterSpeciesId as M;
use nethacked_sim::{ActionAst, SimulationWorld, Tile};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, hero};

/// A hero of 45 (50) hit points of her own in the form of `pm`, whose `hp`
/// the player actor holds; she was last hit at 10 of them.
fn in_form(pm: M, hp: (u32, u32)) -> SimulationWorld {
    let mut w = hero();
    let mndx = w.ruleset.monsters.iter().position(|d| d.id == Some(pm));
    (w.hero.macurr, w.hero.mamax) = (w.progress.attr_base, w.progress.attr_max);
    (w.hero.base_hp, w.hero.base_max_hp, w.hero.mfemale) = (45, 50, true);
    w.hero.set_form(mndx.unwrap(), hp.1 as i32, 500);
    w.hero.mh = 10;
    w.set_ulycn(None); // set_uasmon
    let you = &mut w.arena.actors[w.player_id];
    (you.hp, you.max_hp) = hp;
    w
}

fn form_hp(w: &SimulationWorld) -> (u32, u32) {
    let you = &w.arena.actors[w.player_id];
    (you.hp, you.max_hp)
}

// C: potion.c healup, u.mh
#[test]
fn healing_counts_from_the_points_a_form_has() {
    let mut w = in_form(M::TROLL, (38, 40));
    let her = w.player_id;
    assert_eq!(w.healmon(her, 15, 0), 2);
    assert_eq!(form_hp(&w), (40, 40));
}

// C: sit.c throne_sit_effect, case 4
#[test]
fn a_throne_heals_a_form_from_the_points_it_has() {
    let mut base = in_form(M::TROLL, (36, 40));
    let throne = Tile::Throne { looted: false };
    base.level
        .set_tile(base.arena.actors[base.player_id].coord, throne);
    let healed = (0..1500).find_map(|seed| {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let said = act(&mut w, ActionAst::Sit);
        let better = said.iter().any(|l| l == "You feel much, much better!");
        better.then(|| form_hp(&w))
    });
    assert_eq!(healed, Some((44, 44)));
}
