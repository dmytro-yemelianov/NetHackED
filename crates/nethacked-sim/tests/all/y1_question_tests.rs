//! M7a Y1: a question asked inside the turn or inside a prayer stops them
//! until its answer (GR28-2, GR28-7).

use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_sim::question::{MagicAsk, PendingQuestion};
use nethacked_sim::{ActionAst, Coord, SimulationWorld};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::y1_form_tests::{in_form, pack_hero};
use pack_hero::{act, hero};

fn grant(w: &mut SimulationWorld, props: &[Prop]) {
    for p in props {
        w.hero_props.get_mut(*p).intrinsic |= FROMOUTSIDE;
    }
}

/// A lycanthrope with polymorph control: the werewolf's kinds `form` or none.
fn were(form: bool) -> SimulationWorld {
    let mut w = match form {
        true => in_form(M::WEREWOLF, (30, 30)),
        false => hero(),
    };
    let mut kinds = w.ruleset.monsters.iter();
    let beast = kinds.position(|d| d.id == Some(M::WEREWOLF));
    w.set_ulycn(beast);
    grant(&mut w, &[Prop::PolymorphControl]);
    w
}

/// The first of the seeds whose rest of a turn ends in a question that `is` right.
fn asked(base: &SimulationWorld, is: impl Fn(&SimulationWorld) -> bool) -> SimulationWorld {
    let found = (0..20_000).find_map(|seed| {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        w.step_menu_requested(ActionAst::Wait);
        (w.pending.is_some() && is(&w)).then_some(w)
    });
    found.expect("a turn that stops in the question")
}

/// The lines of the answer; the game saved in the question goes on the same.
fn answer(w: &mut SimulationWorld, reply: Reply) -> Vec<String> {
    let save = serde_json::to_string(w).unwrap();
    let mut loaded: SimulationWorld = serde_json::from_str(&save).unwrap();
    let said = act(w, ActionAst::Answer(reply.clone()));
    assert_eq!(act(&mut loaded, ActionAst::Answer(reply)), said);
    let after = |w: &SimulationWorld| {
        let hero = &w.arena.actors[w.player_id];
        let (now, rng) = (&w.scheduler, w.rng.get_word_pos());
        (
            rng,
            now.turn,
            now.hero_energy,
            hero.coord,
            hero.hp,
            w.player_nutrition,
        )
    };
    assert_eq!(after(&loaded), after(w));
    said
}

fn is_ask(w: &SimulationWorld, right: fn(&MagicAsk) -> bool) -> bool {
    matches!(&w.pending, Some(PendingQuestion::Magic(q)) if right(&q.ask))
}

// C: timeout.c nh_timeout, were.c you_unwere, allmain.c moveloop_core
#[test]
fn the_turn_waits_for_the_answer_about_the_beast_form() {
    let mut w = were(true);
    w.hero.mtimedone = 1;
    let (turn, fed) = (w.scheduler.turn, w.player_nutrition);
    act(&mut w, ActionAst::Wait);
    assert!(is_ask(&w, |a| matches!(a, MagicAsk::RemainBeast)));
    assert_eq!((w.scheduler.turn, w.player_nutrition), (turn + 1, fed));
    let mut back = w.clone();
    assert!(answer(&mut w, Reply::Yes).is_empty());
    assert!(w.hero.upolyd() && (200..400).contains(&w.hero.mtimedone));
    assert_eq!(answer(&mut back, Reply::No)[0], "You return to human form!");
    for w in [w, back] {
        assert_eq!(w.scheduler.turn, turn + 1);
        assert!(w.pending.is_none() && w.player_nutrition < fed); // gethungry
    }
}

// C: allmain.c moveloop_core, were.c you_were
#[test]
fn the_turn_waits_for_the_answer_about_the_change_into_a_beast() {
    let base = were(false);
    let fed = base.player_nutrition;
    let mut w = asked(&base, |w| {
        is_ask(w, |a| matches!(a, MagicAsk::WereChange { .. }))
    });
    assert_eq!(w.player_nutrition, fed);
    answer(&mut w, Reply::Yes);
    assert!(w.hero.upolyd() && w.player_nutrition < fed);
}

// C: allmain.c moveloop_core, teleport.c scrolltele
#[test]
fn the_turn_waits_for_the_place_of_a_teleportitis() {
    let mut base = hero();
    grant(&mut base, &[Prop::Teleport, Prop::TeleportControl]);
    let fed = base.player_nutrition;
    let mut w = asked(&base, |w| {
        matches!(w.pending, Some(PendingQuestion::Position(_)))
    });
    assert_eq!(w.player_nutrition, fed);
    let there = Coord::new_unchecked(8, 3);
    answer(&mut w, Reply::Position(there));
    assert_eq!(w.arena.actors[w.player_id].coord, there);
    assert!(w.player_nutrition < fed);
    assert_eq!(w.scheduler.turn, base.scheduler.turn + 1);
}

// C: mon.c movemon, mhitu.c mhitu_adtyping (AD_TLPT)
#[test]
fn the_other_monsters_wait_while_one_makes_her_choose_a_place() {
    let mut base = hero();
    grant(&mut base, &[Prop::TeleportControl]);
    let mechanics = [(9, 5), (11, 5)].map(|(x, y)| {
        let at = Coord::new_unchecked(x, y);
        let mon = base.spawn_monster_by_name("quantum mechanic", at).unwrap();
        base.arena.actors[mon].movement = 12;
        mon
    });
    let waiting = |w: &SimulationWorld| {
        let mut left = mechanics.iter().map(|m| w.arena.actors[*m].movement);
        matches!(w.pending, Some(PendingQuestion::Position(_))) && left.any(|m| m == 12)
    };
    let mut w = asked(&base, waiting);
    assert_eq!(w.scheduler.turn, base.scheduler.turn);
    answer(&mut w, Reply::Quit);
    assert!(w.scheduler.turn > base.scheduler.turn || w.pending.is_some());
}

/// The prayer of a beast, up to the question of the god who purifies her.
fn prays() -> SimulationWorld {
    let mut w = were(true);
    w.rng = ChaCha8Rng::seed_from_u64(1);
    (w.alignment_record, w.gods.ublesscnt) = (10, 0);
    act(&mut w, ActionAst::Pray);
    while w.hero.afflictions.transient.helpless > 0 {
        act(&mut w, ActionAst::Wait);
    }
    assert!(is_ask(&w, |a| matches!(a, MagicAsk::RemainBeast)));
    w
}

// C: pray.c pleased, fix_worst_trouble
#[test]
fn a_prayer_waits_for_the_answer_about_the_beast_form() {
    let mut w = prays();
    assert_eq!(w.gods.ublesscnt, 0); // rnz(350) comes after
    let fed = w.player_nutrition;
    let mut beast = w.clone();
    let said = answer(&mut w, Reply::No);
    let back = said.iter().filter(|l| *l == "You return to human form!");
    assert_eq!(back.count(), 1, "{said:?}");
    assert!(!w.hero.upolyd());
    answer(&mut beast, Reply::Yes);
    assert!(beast.hero.upolyd());
    for w in [w, beast] {
        assert!(w.pending.is_none() && w.gods.ublesscnt > 0);
        assert!(w.player_nutrition <= fed);
    }
}
