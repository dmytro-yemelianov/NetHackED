//! `#engrave` and the magic marker by the action API, where no trace goes: a
//! monster that stops her, what a question may tell of an unknown wand, and
//! the marker's two questions. The traces `engrave-*` and `marker-*`
//! (tests/oracle/magic/G1.tsv) replay the rest.

use nethacked_arena::ItemId;
use nethacked_core::{EngravingMedium, Reply};
use nethacked_data::{create_monster_record, ItemKindId as K, MonsterSpeciesId as M, Prop};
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

fn engrave_with(w: &mut SimulationWorld, wand: ItemId, text: &str) -> Vec<String> {
    let (item_index, text) = (index(w, wand), text.into());
    act(w, ActionAst::EngraveWith { item_index, text })
}

fn load(w: &SimulationWorld) -> SimulationWorld {
    let saved = w.to_save_json().unwrap();
    SimulationWorld::from_save_json(&saved, w.ruleset.clone(), &w.ruleset_ref).unwrap()
}

fn asks(w: &SimulationWorld, what: &str) -> bool {
    w.pending_question().is_some_and(|q| q.text.contains(what))
}

const ADD: &str = "add to the current engraving?";

// C: engrave.c doengrave_sfx_item_WAN; zap.c zapnodir, makewish
#[test]
fn the_wish_of_an_engraving_wand_is_made_before_the_writing() {
    let mut w = hero();
    write(&mut w, "x");
    let wand = carry_spe(&mut w, K::WAN_WISHING, Buc::Uncursed, 1);
    let said = engrave_with(&mut w, wand, "y");
    assert_eq!(said, ["You may wish for an object."]);
    assert!(asks(&w, "For what do you wish?"), "{:?}", w.pending);
    assert_eq!(
        (w.arena.items[wand].enchantment, text_here(&w)),
        (0, "x".into())
    );
    let turn = w.scheduler.turn;
    let mut w = load(&w); // a game saved while the wish waits
    let before = w.invent().len();
    act(&mut w, ActionAst::Answer(Reply::Text("dagger".into())));
    assert_eq!(w.invent().len(), before + 1, "she holds her wish");
    assert!(w.oc_name_known(K::WAN_WISHING));
    assert!(asks(&w, ADD), "{:?}", w.pending);
    assert_eq!(w.scheduler.turn, turn, "no time goes by yet");
    let mut w = load(&w);
    act(&mut w, ActionAst::Answer(Reply::Yes));
    assert_eq!(text_here(&w), "xy");
}

// C: zap.c makewish, MAXWISHTRY; engrave.c doengrave
#[test]
fn a_wish_refused_or_left_lets_the_engraving_go_on() {
    let mut w = hero();
    write(&mut w, "x");
    let wand = carry_spe(&mut w, K::WAN_WISHING, Buc::Uncursed, 1);
    engrave_with(&mut w, wand, "y");
    for reply in [Reply::Quit, Reply::Text("nothing".into())] {
        let mut w = w.clone();
        act(&mut w, ActionAst::Answer(reply));
        assert!(asks(&w, ADD), "{:?}", w.pending);
        act(&mut w, ActionAst::Answer(Reply::Yes));
        assert_eq!(text_here(&w), "xy");
    }
    for _ in 0..4 {
        act(&mut w, ActionAst::Answer(Reply::Text("qwzx".into())));
        assert!(asks(&w, "wish"), "{:?}", w.pending);
        w = load(&w);
    }
    act(&mut w, ActionAst::Answer(Reply::Text("qwzx".into())));
    assert!(asks(&w, ADD), "five tries: {:?}", w.pending);
}

// C: engrave.c doengrave: the wish takes no move of its own, and a wrested
// wand is dust only after it
#[test]
fn the_wish_costs_no_move_and_a_wrested_wand_is_known_before_it_is_dust() {
    let start = |spe| {
        let mut w = hero();
        let wand = carry_spe(&mut w, K::WAN_WISHING, Buc::Uncursed, spe);
        one_hero::dice(&mut w, 2); // dice that wrest the wand
        (w, wand)
    };
    let (mut w, wand) = start(1);
    let turn = w.scheduler.turn;
    engrave_with(&mut w, wand, "y");
    assert_eq!(w.moveloop.occupation, None, "nothing is written yet");
    act(&mut w, ActionAst::Answer(Reply::Text("nothing".into())));
    let wished = w.scheduler.turn - turn;
    let (mut w, _) = start(1);
    write(&mut w, "y");
    assert_eq!(wished, w.scheduler.turn - turn);

    let (mut w, wand) = start(0);
    for _ in 0..2000 {
        engrave_with(&mut w, wand, "y");
        if w.pending.is_some() {
            break;
        }
    }
    assert!(asks(&w, "For what do you wish?"), "never wrested");
    assert!(w.arena.items.contains_key(wand), "no dust before the wish");
    let said = act(&mut w, ActionAst::Answer(Reply::Text("nothing".into())));
    assert!(said[0].contains("turns to dust"), "{said:?}");
    assert!(!w.arena.items.contains_key(wand));
    assert!(w.oc_name_known(K::WAN_WISHING));
    assert_eq!(text_here(&w), "");
}

// C: engrave.c doengrave_sfx_item_WAN: de->ptext = TRUE of four wands
#[test]
fn four_wands_write_for_her_who_cannot_reach_the_floor() {
    for (kind, writes) in [
        (K::WAN_FIRE, true),
        (K::WAN_LIGHTNING, true),
        (K::WAN_DIGGING, true),
        (K::WAN_MAGIC_MISSILE, true),
        (K::WAN_STRIKING, false),
    ] {
        let mut w = hero();
        let ring = nethacked_data::WornMask::W_RINGL.bits();
        w.hero_props.get_mut(Prop::Levitation).extrinsic = ring;
        let wand = carry_spe(&mut w, kind, Buc::Uncursed, 4);
        let said = engrave_with(&mut w, wand, "x");
        assert!(
            said[0].starts_with("You gesture, with your wand"),
            "{said:?}"
        );
        let refused = said.iter().any(|l| l.contains("can't reach"));
        assert_eq!(
            (!text_here(&w).is_empty(), !refused),
            (writes, writes),
            "{said:?}"
        );
    }
}

// C: engrave.c u_wipe_engr, can_reach_floor(TRUE)
#[test]
fn her_blows_wear_no_writing_while_she_is_held() {
    let fights = |held: bool| {
        let mut w = hero();
        write(&mut w, "x");
        let at = w.arena.actors[w.player_id].coord;
        w.level.engravings.get_mut(&at).unwrap().text = "Vlad was here".into();
        let east = at.step(Direction::East).unwrap();
        let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
        let owlbear = create_monster_record(M::OWLBEAR, east, &mut rng);
        let owlbear = w.arena.spawn_actor(owlbear);
        for _ in 0..12 {
            let foe = &mut w.arena.actors[owlbear];
            (foe.hp, foe.max_hp, foe.mon.mcanmove, foe.mon.mfrozen) = (200, 200, false, 100);
            w.plight.ustuck = held.then_some(owlbear);
            act(&mut w, ActionAst::MeleeAttack(east));
        }
        text_here(&w)
    };
    assert_eq!(fights(true), "Vlad was here");
    assert_ne!(fights(false), "Vlad was here");
}
