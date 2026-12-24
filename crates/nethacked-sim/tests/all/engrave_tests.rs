//! `#engrave` and the magic marker by the action API, where no trace goes: a
//! monster that stops her, what a question may tell of an unknown wand, and
//! the marker's two questions. The traces `engrave-*` and `marker-*`
//! (tests/oracle/magic/G1.tsv) replay the rest.

use nethacked_core::{EngravingMedium, Reply};
use nethacked_data::{create_monster_record, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, Buc, SimulationWorld};
use nethacked_types::{Direction, Locale};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;

use pack_hero::{act, carry_spe, hero, index};

fn text_here(w: &SimulationWorld) -> String {
    let at = w.arena.actors[w.player_id].coord;
    let there = w.level.get_engraving(at);
    there.map(|e| e.text.clone()).unwrap_or_default()
}

fn write(w: &mut SimulationWorld, text: &str) -> Vec<String> {
    let (text, medium) = (text.into(), EngravingMedium::Dust);
    act(w, ActionAst::Engrave { text, medium })
}

// C: engrave.c engrave; allmain.c stop_occupation
#[test]
fn a_monster_stops_her_after_ten_letters_and_she_adds_the_rest() {
    let mut w = hero();
    let at = w.arena.actors[w.player_id].coord;
    let east = at.step(Direction::East).unwrap();
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    let orc = create_monster_record(M::HILL_ORC, east, &mut rng);
    let orc = w.arena.spawn_actor(orc);
    let said = write(&mut w, "abcdefghijklmno");
    assert_eq!(text_here(&w).len(), 10, "{said:?}");
    assert!(said.contains(&"You stop engraving.".into()), "{said:?}");
    w.arena.actors.remove(orc);
    write(&mut w, "klmno");
    let said = act(&mut w, ActionAst::Answer(Reply::Yes));
    assert_eq!(text_here(&w).len(), 15);
    let adds = "You add to the writing in the dust with your fingertip.";
    assert_eq!(said[0], adds);
}

// C: engrave.c doengrave, ynq
#[test]
fn she_is_asked_whether_to_add_to_the_writing() {
    let mut w = hero();
    write(&mut w, "x");
    let answered = |reply: Reply| {
        let mut w = w.clone();
        write(&mut w, "y");
        let asked = w.pending_question().map(|q| q.text);
        let text = "Do you want to add to the current engraving?";
        assert_eq!(asked.as_deref(), Some(text));
        (act(&mut w, ActionAst::Answer(reply)), text_here(&w))
    };
    let (said, text) = answered(Reply::Quit);
    assert_eq!((said[0].as_str(), text.as_str()), ("Never mind.", "x"));
    let (said, text) = answered(Reply::No);
    let wiped = "You wipe out the message that was written in the dust here.";
    assert_eq!((said[0].as_str(), text.as_str()), (wiped, "y"));
    assert_eq!(answered(Reply::Yes).1, "xy");
}

// C: engrave.c doengrave_sfx_item_WAN
#[test]
fn an_unknown_wand_is_known_by_its_work_and_not_by_the_question() {
    let mut w = hero();
    let wand = carry_spe(&mut w, K::WAN_DIGGING, Buc::Uncursed, 4);
    let prompt = w.engrave_prompt(Some(wand));
    assert_eq!(prompt, "What do you want to write in the dust here?");
    let (item_index, text) = (index(&w, wand), "x".into());
    let said = act(&mut w, ActionAst::EngraveWith { item_index, text });
    assert!(said[0].ends_with(" is a wand of digging!"), "{said:?}");
    assert!(said.contains(&"Gravel flies up from the floor.".into()));
    assert_eq!(text_here(&w), "x");
    let prompt = w.engrave_prompt(Some(wand));
    assert!(prompt.contains("add to the engraving in"), "{prompt}");
}

// C: write.c dowrite
#[test]
fn the_marker_asks_for_the_paper_and_for_the_scroll() {
    let mut w = hero();
    w.set_locale(Locale::Uk);
    let pen = carry_spe(&mut w, K::MAGIC_MARKER, Buc::Uncursed, 80);
    let apply = ActionAst::Apply(index(&w, pen));
    let said = act(&mut w, apply.clone());
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(w.pending.is_none(), "she has nothing to write on");
    let paper = carry_spe(&mut w, K::SCR_BLANK_PAPER, Buc::Uncursed, 0);
    w.makeknown(K::SCR_LIGHT);
    act(&mut w, apply);
    let letter = w.inv_letter(paper).to_string();
    act(&mut w, ActionAst::Answer(Reply::Text(letter)));
    assert_eq!(w.scheduler.turn, 1, "no time goes by while she is asked");
    let name = Reply::Text("scroll of light".into());
    act(&mut w, ActionAst::Answer(name));
    assert!(!w.arena.items.contains_key(paper));
    let written = w.invent().into_iter().find(|&o| o != pen);
    assert_eq!(w.otyp(written.expect("a scroll")), Some(K::SCR_LIGHT));
    let ink = 80 - i32::from(w.arena.items[pen].enchantment);
    assert!((4..8).contains(&ink), "{ink}");
}
