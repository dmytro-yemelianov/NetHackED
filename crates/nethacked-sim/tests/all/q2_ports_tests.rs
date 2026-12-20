//! Q2: the markers that named the attacks' milestone, ported where C has
//! them (C dokick.c `ghitm`, dothrow.c `thitmonst`, end.c `done_in_by`).

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/stacks.rs"]
mod stacks;

use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, GoldUse, SimulationWorld};
use nethacked_types::{Coord, Direction, Locale};
use stacks::{act, carry, hero, index};

/// The hero with 10 gold and a hostile `name` one square east of her.
fn next_to(name: &str) -> (SimulationWorld, nethacked_arena::ActorId) {
    let mut w = hero();
    w.player_gold = 10;
    let mon = w
        .spawn_monster_by_name(name, Coord::new_unchecked(11, 5))
        .unwrap();
    w.arena.actors[mon].is_peaceful = false;
    (w, mon)
}

fn throw_gold(w: &mut SimulationWorld) -> Vec<String> {
    let (count, dir) = (Some(10), Some(Direction::East));
    act(w, ActionAst::Gold(GoldUse::Throw { count, dir }))
}

// C: dokick.c ghitm
#[test]
fn a_sleeping_soldier_awakens_and_catches_the_gold() {
    let (mut w, soldier) = next_to("soldier");
    w.arena.actors[soldier].mon.msleeping = true;
    let said = throw_gold(&mut w);
    assert_eq!(said[0], "The soldier awakens and catches the gold.");
    assert!(!w.arena.actors[soldier].mon.msleeping);
}

// C: dokick.c ghitm
#[test]
fn gold_hits_a_paralysed_soldier_harmlessly() {
    let (mut w, soldier) = next_to("soldier");
    w.arena.actors[soldier].mon.mcanmove = false;
    let said = throw_gold(&mut w);
    assert_eq!(said[0], "The gold pieces harmlessly hit the soldier.");
    assert_eq!(w.arena.items_carried_by(soldier).len(), 0, "{said:?}");
}

// C: dothrow.c thitmonst, tmiss
#[test]
fn a_sleeping_unicorn_lets_the_gem_by() {
    let (mut w, unicorn) = next_to("gray unicorn");
    w.arena.actors[unicorn].mon.msleeping = true;
    w.makeknown(K::RUBY);
    let ruby = carry(&mut w, K::RUBY, 1);
    let throw = ActionAst::Throw {
        item: index(&w, ruby),
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    };
    let said = act(&mut w, throw);
    assert_eq!(said[0], "The ruby misses the gray unicorn.");
    assert!(!said.iter().any(|l| l.contains("catches")), "{said:?}");
}

// C: end.c done_in_by
#[test]
fn an_invisible_named_jackal_is_named_so_by_the_killer() {
    let (mut w, jackal) = next_to("jackal");
    let m = &mut w.arena.actors[jackal].mon;
    (m.minvis, m.mgivenname) = (true, Some("Fang".into()));
    w.arena.actors[w.player_id].hp = 1;
    for _ in 0..100 {
        if w.game_end().is_some() {
            break;
        }
        w.step_player_action(ActionAst::Search);
    }
    let killer = w.killer_text();
    let text = "killed by an invisible jackal called Fang";
    assert_eq!(killer.as_deref(), Some(text));
    w.locale = Locale::Uk;
    let uk = w.killer_text().unwrap();
    assert!(
        uk.contains("невидимка") && uk.contains("на ім'я Fang"),
        "{uk}"
    );
}
