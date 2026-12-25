//! The figurine, the traps she sets, the grease and the gray stone (C
//! apply.c), through the public API.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Tile, TrapType};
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

fn answer(w: &mut SimulationWorld, text: &str) -> String {
    step(w, ActionAst::Answer(Reply::Text(text.into())))
}

fn apply(w: &mut SimulationWorld, id: ItemId) -> String {
    let index = index(w, id);
    step(w, ActionAst::Apply(index))
}

// C: apply.c use_figurine, figurine_location_checks
#[test]
fn a_figurine_needs_a_free_place_and_comes_to_life_there() {
    let mut w = room();
    let here = w.hero_coord();
    let figurine = carried(&mut w, K::FIGURINE, 'f');
    w.arena.items[figurine].obj.corpsenm = Some(CorpseSpecies::Vanilla("NEWT".into()));
    w.level.set_tile(at(here.x + 1, here.y), Tile::Stone);
    walk::drop_at(&mut w, at(here.x - 1, here.y), K::BOULDER);
    for (key, line) in [
        ("l", "You cannot place a figurine in solid rock!"),
        ("h", "You cannot fit the figurine on the boulder."),
    ] {
        let turn = w.scheduler.turn;
        apply(&mut w, figurine);
        assert!(answer(&mut w, key).contains(line), "{key}");
        assert_eq!(w.scheduler.turn, turn + 1, "the refusal takes the move");
    }
    let turn = w.scheduler.turn;
    apply(&mut w, figurine);
    step(&mut w, ActionAst::Answer(Reply::Quit));
    assert_eq!(w.scheduler.turn, turn, "no direction, no move");
    apply(&mut w, figurine);
    let said = answer(&mut w, "j");
    let line = "You set the figurine beside you and it transforms.";
    assert!(said.contains(line), "{said}");
    assert!(w.arena.items.get(figurine).is_none());
    assert_eq!(w.arena.actors.len(), 2);
}

// C: apply.c use_trap, set_trap; t1-trap-*-interrupted has the break
#[test]
fn a_bear_trap_is_set_over_turns() {
    let mut w = room();
    let here = w.hero_coord();
    let trap = carried(&mut w, K::BEARTRAP, 't');
    let turn = w.scheduler.turn;
    let said = apply(&mut w, trap);
    assert!(said.contains("You begin setting"), "{said}");
    assert!(w.scheduler.turn > turn + 1, "it takes more than a turn");
    let set = w.level.traps.get(&here).expect("the trap");
    assert_eq!(set.trap_type, TrapType::BearTrap);
    assert!(set.madeby_u && set.tseen);
    assert!(w.arena.items.get(trap).is_none());
    let more = carried(&mut w, K::LAND_MINE, 'm');
    assert_eq!(apply(&mut w, more), "You can't set a trap here!");
}

// C: apply.c use_grease, grease_ok; invent.c getobj's `-`
#[test]
fn grease_goes_on_her_fingers_or_on_a_thing() {
    let mut w = room();
    let can = carried(&mut w, K::CAN_OF_GREASE, 'c');
    let boots = carried(&mut w, K::LOW_BOOTS, 'b');
    w.arena.items[can].enchantment = 2;
    apply(&mut w, can);
    answer(&mut w, "b");
    assert!(w.arena.items[boots].obj.greased);
    apply(&mut w, can);
    answer(&mut w, "-");
    assert_ne!(w.uprop(Prop::Glib).intrinsic, 0);
    assert_eq!(w.arena.items[can].enchantment, 0);
}

// C: apply.c dorub, use_stone
#[test]
fn a_gray_stone_is_rubbed_as_it_is_applied() {
    let mut w = room();
    let stone = carried(&mut w, K::FLINT, 's');
    carried(&mut w, K::DAGGER, 'd');
    let turn = w.scheduler.turn;
    let rub = ActionAst::Rub(index(&w, stone));
    w.step_player_action(rub);
    let asked = w.pending_question().expect("what to rub").text;
    assert!(asked.contains("rub on the stone"), "{asked}");
    let said = answer(&mut w, "d");
    assert!(!said.is_empty());
    assert_eq!(w.scheduler.turn, turn + 1);
}
