//! Q2, F191: the disintegration breath turns the hero's shield, or her suit
//! and cloak, to dust (C zap.c `zhitu`, do_wear.c `disintegrate_arm`).

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};

use walk::{give, room, spawn};

fn lines(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The hero wears `armor`; a black dragon four squares east breathes at
/// her until the first of `armor` is gone. Returns what was said then.
fn breathed_at(armor: &[(K, WornMask)]) -> (SimulationWorld, Vec<ItemId>, Vec<String>) {
    let mut w = room();
    w.vision_recalc();
    let pid = w.player_id;
    let worn: Vec<ItemId> = armor
        .iter()
        .map(|&(kind, mask)| {
            let id = give(&mut w, pid, kind);
            w.setworn(Some(id), mask);
            id
        })
        .collect();
    let here = w.hero_coord();
    let dragon = spawn(&mut w, M::BLACK_DRAGON, walk::at(here.x + 4, here.y));
    for _ in 0..200 {
        w.arena.actors[dragon].coord = walk::at(here.x + 4, here.y);
        w.arena.actors[dragon].mspec_used = 0;
        let events = w.step_menu_requested(ActionAst::Wait);
        if w.arena.items.get(worn[0]).is_none() {
            return (w, worn, lines(&events));
        }
    }
    panic!("the dragon never disintegrated the armor");
}

// C: zap.c:4476-4479 zhitu; do_wear.c:3243 disintegrate_arm
#[test]
fn a_disintegration_breath_takes_the_shield_and_spares_the_hero() {
    let (w, _, said) = breathed_at(&[(K::SMALL_SHIELD, WornMask::W_ARMS)]);
    assert!(
        said.contains(&"Your shield crumbles away!".to_string()),
        "{said:?}"
    );
    assert!(w.arena.actors[w.player_id].hp > 0);
}

// C: zap.c:4480-4485 zhitu; do_wear.c:3215, 3226 disintegrate_arm
#[test]
fn a_disintegration_breath_takes_the_cloak_then_the_suit() {
    let armor = [
        (K::CLOAK_OF_PROTECTION, WornMask::W_ARMC),
        (K::PLATE_MAIL, WornMask::W_ARM),
    ];
    let (w, worn, said) = breathed_at(&armor);
    let cloak = said
        .iter()
        .position(|l| l == "Your cloak crumbles and turns to dust!");
    let suit = said
        .iter()
        .position(|l| l == "Your mail turns to dust and falls to the floor!");
    assert!(cloak.is_some() && suit > cloak, "{said:?}");
    assert!(w.arena.items.get(worn[1]).is_none());
}
