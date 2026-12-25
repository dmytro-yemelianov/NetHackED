//! The questions of M7c's tools that are whole without their cards, each
//! through the public API.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::Buc;
use walk::{at, put_hero, room, spawn};

fn carried(w: &mut SimulationWorld, kind: K, letter: char) -> ItemId {
    let id = walk::drop_at(w, at(10, 10), kind);
    w.arena.items[id].location = ItemLocation::CarriedBy(w.player_id);
    w.arena.items[id].obj.invlet = letter;
    id
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let pack = w.arena.items_carried_by(w.player_id);
    pack.iter().position(|&i| i == id).expect("carried")
}

fn asked(w: &SimulationWorld) -> String {
    w.pending_question().map(|q| q.text).unwrap_or_default()
}

// C: dig.c use_pick_axe2: do_attack's TRUE at "Really attack?" takes the move (F210)
#[test]
fn no_to_the_attack_of_a_swung_pick_takes_the_move() {
    let mut w = room();
    put_hero(&mut w, at(10, 10));
    let pick = carried(&mut w, K::PICK_AXE, 'p');
    let gnome = spawn(&mut w, M::GNOME, at(11, 10));
    w.arena.actors[gnome].is_peaceful = true;
    let apply = ActionAst::Apply(index(&w, pick));
    w.step_player_action(apply.clone()); // she wields it first
    if asked(&w).is_empty() {
        w.step_player_action(ActionAst::Wait);
    }
    assert!(asked(&w).starts_with("In what direction"), "{}", asked(&w));
    let turn = w.scheduler.turn;
    w.step_player_action(ActionAst::Answer(Reply::Text("l".into())));
    assert_eq!(asked(&w), "Really attack the gnome?");
    assert_eq!(w.scheduler.turn, turn);
    w.step_player_action(ActionAst::Answer(Reply::No));
    assert_eq!(w.scheduler.turn, turn + 1);
    assert!(w.arena.actors[gnome].is_peaceful);
}

// C: eat.c use_tin_opener
#[test]
fn a_known_cursed_opener_is_asked_about_before_it_is_wielded() {
    let mut w = room();
    put_hero(&mut w, at(10, 10));
    carried(&mut w, K::TIN, 't');
    let opener = carried(&mut w, K::TIN_OPENER, 'o');
    w.arena.items[opener].buc = Buc::Cursed;
    w.arena.items[opener].obj.bknown = true;
    let turn = w.scheduler.turn;
    let apply = ActionAst::Apply(index(&w, opener));
    w.step_player_action(apply.clone());
    assert!(asked(&w).starts_with("Really wield "), "{}", asked(&w));
    w.step_player_action(ActionAst::Answer(Reply::No));
    assert_eq!(w.scheduler.turn, turn);
    w.step_player_action(apply);
    w.step_player_action(ActionAst::Answer(Reply::Yes));
    // what she opens is asked; the wield's move waits for the answer
    assert!(!asked(&w).is_empty(), "what she opens");
    w.step_player_action(ActionAst::Answer(Reply::Quit));
    assert_eq!(w.scheduler.turn, turn + 1);
}

// C: mkobj.c curse, uncurse: attach_fig_transform_timeout and its stop_timer
#[test]
fn a_held_figurine_has_its_timer_while_it_is_cursed() {
    let mut w = room();
    let figurine = carried(&mut w, K::FIGURINE, 'f');
    w.arena.items[figurine].obj.corpsenm =
        Some(nethacked_arena::CorpseSpecies::Vanilla("GNOME".into()));
    let timed = |w: &SimulationWorld| w.to_save_json().unwrap().contains("FigTransform");
    w.curse(figurine);
    assert!(timed(&w));
    w.uncurse(figurine);
    assert!(!timed(&w));
}
