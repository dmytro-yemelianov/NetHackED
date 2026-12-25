//! M7a Y1: the hit points of a form, and what ends one (GR28-1, 3 to 6).

use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{ActionAst, Buc, Coord, Direction, SimulationWorld, Tile};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
pub mod pack_hero;
use pack_hero::{act, carry_spe, hero, lines};

use crate::by_zap_tests::zap;

/// A hero of 45 (50) hit points of her own in the form of `pm`, whose `hp`
/// the player actor holds; she was last hit at 10 of them.
pub fn in_form(pm: M, hp: (u32, u32)) -> SimulationWorld {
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

/// The hero in the form of `pm`, Unchanging.
fn stuck_in(pm: M) -> SimulationWorld {
    let mut w = in_form(pm, (30, 40));
    w.hero_props.get_mut(Prop::Unchanging).intrinsic = FROMOUTSIDE;
    w
}

/// She zaps herself with a wand of cancellation.
fn cancels_herself(w: &mut SimulationWorld) -> Vec<String> {
    let wand = carry_spe(w, K::WAN_CANCELLATION, Buc::Uncursed, 5);
    lines(&zap(w, wand, Direction::None))
}

// C: zap.c cancel_monst, polyself.c rehumanize
#[test]
fn a_cancelled_clay_golem_dies_unchanging() {
    let mut w = stuck_in(M::CLAY_GOLEM);
    let said = cancels_herself(&mut w);
    assert!(w.ending.game.is_some() && w.hero.upolyd(), "{said:?}");
    let mut w = stuck_in(M::TROLL);
    let said = cancels_herself(&mut w);
    let cools = "Your amulet grows hot for a moment, then cools.";
    assert!(said.iter().any(|l| l == cools), "{said:?}");
    assert!(w.ending.game.is_none() && w.hero.upolyd());
}

// C: hack.c domove_fight_empty, polyself.c rehumanize
#[test]
fn a_form_that_explodes_at_nothing_dies_unchanging() {
    let mut w = stuck_in(M::YELLOW_LIGHT);
    let said = act(&mut w, ActionAst::MeleeAttack(Coord::new_unchecked(11, 5)));
    assert!(w.ending.game.is_some() && w.hero.upolyd(), "{said:?}");
}

/// A lycanthrope of experience level 8 in her own form.
fn lycanthrope() -> SimulationWorld {
    let mut w = hero();
    w.wiz_level_change(8);
    let were = w.ruleset.monsters.iter();
    let were = were.clone().position(|d| d.id == Some(M::HUMAN_WEREWOLF));
    w.set_ulycn(were);
    w
}

// C: exper.c losexp, pray.c angrygods
#[test]
fn an_angry_god_takes_no_level_of_one_who_resists_the_drain() {
    let base = lycanthrope();
    let taught = (0..200).find_map(|seed| {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        w.gods.ublesscnt = 1000; // too soon
        let mut said = act(&mut w, ActionAst::Pray);
        while w.hero.afflictions.transient.helpless > 0 {
            said.extend(act(&mut w, ActionAst::Wait));
        }
        let taught = said
            .iter()
            .any(|l| l.contains("Thou must relearn thy lessons!"));
        taught.then(|| (w.arena.actors[w.player_id].level, said))
    });
    let (level, said) = taught.expect("a god who teaches her");
    assert_eq!(level, 8);
    assert!(!said.iter().any(|l| l.contains("level 8")), "{said:?}");
    // C "#levelchange" overrides the resistance
    let mut w = base;
    w.wiz_level_change(3);
    assert_eq!(w.arena.actors[w.player_id].level, 3);
}

// C: trap.c drown
#[test]
fn an_iron_golem_rusts_for_good() {
    let mut w = in_form(M::IRON_GOLEM, (80, 80));
    w.level.set_tile(Coord::new_unchecked(11, 5), Tile::Pool);
    let events = w.step_menu_requested(ActionAst::Move(Direction::East));
    assert!(lines(&events).contains(&"You rust!".to_string()));
    let (hp, max) = form_hp(&w);
    assert!((68..=78).contains(&hp) && hp == max, "{hp} of {max}");
}

// C: trap.c sink_into_lava, u.uhp
#[test]
fn lava_takes_two_thirds_of_her_own_points_not_of_the_form() {
    let mut w = in_form(M::TROLL, (60, 60));
    w.level.set_tile(w.hero_coord(), Tile::Lava);
    (w.plight.utrap, w.plight.utraptype) = (5 << 8, UTrapType::Lava);
    act(&mut w, ActionAst::Wait);
    assert_eq!((w.hero.base_hp, form_hp(&w)), (15, (60, 60)));
}
