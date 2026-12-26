//! Card H1 of M7c: the hero in another form, where no trace goes.

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_sim::{ActionAst, Buc, Direction, SimulationWorld};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::in_form;
use crate::y1_form_tests::pack_hero::{act, carry_spe, index};
use walk::spawn;

fn hp(w: &SimulationWorld) -> u32 {
    w.arena.actors[w.player_id].hp
}

/// She throws a flint stone up: what is said, and the points she loses.
fn tosses_a_stone(pm: M, helmet: bool) -> (Vec<String>, u32) {
    let mut w = in_form(pm, (38, 40));
    if helmet {
        let helm = carry_spe(&mut w, K::DWARVISH_IRON_HELM, Buc::Uncursed, 0);
        w.setworn(Some(helm), WornMask::W_ARMH);
    }
    let stone = carry_spe(&mut w, K::FLINT, Buc::Uncursed, 0);
    let item = index(&w, stone);
    w.attach_raw(vec![81; 4096]);
    let throw = ActionAst::Throw {
        item,
        count: None,
        shotlimit: None,
        dir: Some(Direction::Up),
    };
    let said = act(&mut w, throw);
    (said, 38 - hp(&w))
}

// C: dothrow.c toss_up, harmless
#[test]
fn a_stone_falls_through_a_xorn_unless_it_wears_a_helmet() {
    let has = |said: &[String], text: &str| said.iter().any(|l| l.contains(text));
    let (said, lost) = tosses_a_stone(M::XORN, false);
    assert!(has(&said, "you but doesn't hurt."), "{said:?}");
    assert_eq!(lost, 0);
    let (said, lost) = tosses_a_stone(M::XORN, true);
    let helm = "Unfortunately, you are wearing a helm.";
    assert!(has(&said, helm), "{said:?}");
    assert!(lost > 0);
    let (said, lost) = tosses_a_stone(M::TROLL, false);
    assert!(!has(&said, "doesn't hurt"), "{said:?}");
    assert!(lost > 0);
}

// C: monmove.c itsstuck
#[test]
fn a_monster_that_her_form_holds_cannot_leave() {
    let flees = |pm: M| {
        let mut w = in_form(pm, (38, 40));
        let mon = spawn(&mut w, M::NEWT, walk::at(11, 5));
        (w.arena.actors[mon].is_fleeing, w.plight.ustuck) = (true, Some(mon));
        let said: Vec<String> = (0..4).flat_map(|_| act(&mut w, ActionAst::Sit)).collect();
        said.iter().any(|l| l == "The newt cannot escape from you!")
    };
    assert!(flees(M::OWLBEAR));
    assert!(!flees(M::TROLL));
}
