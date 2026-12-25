//! The horn, the pie, the jelly, what can be read that is no scroll, and glass
//! armor that cracks (C apply.c, read.c, dothrow.c), through the public API.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Direction};
use walk::{at, room};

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

fn step(w: &mut SimulationWorld, action: ActionAst) -> String {
    let events = w.step_player_action(action);
    let texts = events.into_iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    });
    texts.collect::<Vec<_>>().join("\n")
}

// C: apply.c use_cream_pie
#[test]
fn a_cream_pie_blinds_the_face_it_covers() {
    let mut w = room();
    let pie = carried(&mut w, K::CREAM_PIE, 'p');
    let index = index(&w, pie);
    let said = step(&mut w, ActionAst::Apply(index));
    assert!(said.contains("immerse your face"), "{said}");
    assert!(w.blind());
    assert!(w.arena.items.get(pie).is_none());
}

// C: apply.c use_royal_jelly, jelly_ok
#[test]
fn royal_jelly_is_rubbed_on_an_egg_and_kept_after_a_refusal() {
    let mut w = room();
    let jelly = carried(&mut w, K::LUMP_OF_ROYAL_JELLY, 'j');
    let egg = carried(&mut w, K::EGG, 'e');
    for (reply, used) in [(Reply::Quit, false), (Reply::Text("e".into()), true)] {
        let rub = ActionAst::Rub(index(&w, jelly));
        w.step_player_action(rub);
        let asked = w.pending_question().expect("what to rub it on").text;
        assert!(asked.contains("rub the royal jelly on"), "{asked}");
        step(&mut w, ActionAst::Answer(reply));
        assert_eq!(w.arena.items.get(jelly).is_none(), used);
    }
    assert!(w.arena.items.get(egg).is_some());
}

// C: read.c doread
#[test]
fn a_credit_card_and_a_can_have_words() {
    let mut w = room();
    let card = carried(&mut w, K::CREDIT_CARD, 'c');
    let can = carried(&mut w, K::CAN_OF_GREASE, 'g');
    let turn = w.scheduler.turn;
    for id in [card, can] {
        let read = ActionAst::Read(index(&w, id));
        assert!(!step(&mut w, read).is_empty());
    }
    assert_eq!(w.scheduler.turn, turn + 1, "only the card takes a move");
}

// C: trap.c erode_obj (ERODE_CRACK), dothrow.c breakobj
#[test]
fn a_thrown_crystal_helmet_cracks_before_it_shatters() {
    let mut w = room();
    let helmet = carried(&mut w, K::HELM_OF_BRILLIANCE, 'h');
    w.arena.items[helmet].buc = Buc::Uncursed;
    let mut said = String::new();
    for _ in 0..40 {
        let Some(item) = w.arena.items.get_mut(helmet) else {
            break;
        };
        item.location = ItemLocation::CarriedBy(w.player_id);
        let throw = ActionAst::Throw {
            item: index(&w, helmet),
            count: None,
            shotlimit: None,
            dir: Some(Direction::East),
        };
        said += &step(&mut w, throw);
        said.push('\n');
    }
    assert!(w.arena.items.get(helmet).is_none(), "{said}");
    let cracked = said.find("cracks").expect("a crack first");
    assert!(cracked < said.find("shatters").expect("then the end"));
}
