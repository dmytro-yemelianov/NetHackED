//! M7b E1 and E2: what the scenes of `tests/oracle/magic/{E1,E2}.tsv` do not
//! show: gold as food, the warning of detected food, food that stays rotten,
//! what a tin opener costs, a tin that may save her or is taken away.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{GoldUse, Reply};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::{Locale, PetrificationState};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn alone() -> SimulationWorld {
    let mut w = one_hero::new(5);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    let others: Vec<_> = w.arena.actors.iter().map(|(id, _)| id).collect();
    for id in others.into_iter().filter(|id| *id != pid) {
        w.arena.destroy_actor(id);
    }
    w.moveloop.debug_mongen = true;
    w
}

fn said(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn play(w: &mut SimulationWorld, act: ActionAst) -> Vec<String> {
    said(&w.step_player_action(act))
}

/// She takes on the shape of `pm`.
fn become_a(w: &mut SimulationWorld, pm: M) {
    let is = |d: &nethacked_data::MonsterDef| d.id == Some(pm);
    let mndx = w.ruleset.monsters.iter().position(is).expect("species");
    (w.hero.umonnum, w.hero.mh, w.hero.mhmax) = (mndx, 9, 9);
}

fn food(w: &mut SimulationWorld, name: &str, at: ItemLocation) -> ItemId {
    let item = w.ruleset.create_item_record(name, at, Buc::Uncursed);
    w.arena.spawn_item(item.expect("food"))
}

fn letter(w: &SimulationWorld, id: ItemId) -> usize {
    let pack = w.arena.items_carried_by(w.player_id);
    pack.iter().position(|&i| i == id).expect("carried")
}

/// eat.c is_edible: gold is food to who lives on metal, but for a rust
/// monster; foodword and doeat_nonfood: she eats all of the purse at once.
#[test]
fn a_rock_mole_eats_her_gold() {
    for (pm, eats) in [
        (M::ROCK_MOLE, true),
        (M::RUST_MONSTER, false),
        (M::WOLF, false),
    ] {
        let mut w = alone();
        become_a(&mut w, pm);
        // the pack of a small body is too heavy to eat with
        for id in w.arena.items_carried_by(w.player_id) {
            w.arena.destroy_item(id);
        }
        (w.player_gold, w.player_nutrition) = (200, 500);
        let lines = play(&mut w, ActionAst::Gold(GoldUse::Eat));
        assert_eq!(w.player_gold, if eats { 0 } else { 200 }, "{lines:?}");
        assert_eq!(w.player_nutrition > 500, eats, "{lines:?}");
        let refused = lines == ["You cannot eat gold."];
        assert_eq!(refused, !eats, "{lines:?}");
    }
}

/// eat.c doeat, edibility_prompts: the nose that food detection sharpened
/// warns of rotten food once; a refusal takes no time.
#[test]
fn her_nose_warns_of_rotten_food_once() {
    let mut w = alone();
    let pack = ItemLocation::CarriedBy(w.player_id);
    let apple = food(&mut w, "apple", pack);
    w.arena.items[apple].erosion = 1; // C orotten
    w.hero.uedibility = true;
    let turn = w.scheduler.turn;
    let idx = letter(&w, apple);
    play(&mut w, ActionAst::Eat(idx));
    let asked = w.pending_question().expect("a warning").text;
    assert!(
        asked.contains("could be rotten!  Eat it anyway?"),
        "{asked}"
    );
    let lines = play(&mut w, ActionAst::Answer(Reply::No));
    assert!(lines[0].contains("nose stops tingling"), "{lines:?}");
    assert!(!w.hero.uedibility);
    assert!(w.arena.items.contains_key(apple));
    assert_eq!(w.scheduler.turn, turn);
    play(&mut w, ActionAst::Eat(idx));
    assert!(w.pending.is_none(), "her nose is as it was");
    assert_eq!(w.arena.items.get(apple).map(|i| i.quantity), None);
}

/// invent.c mergable: rotten food keeps to itself.
#[test]
fn rotten_food_does_not_stack_with_fresh() {
    let mut w = alone();
    let pack = ItemLocation::CarriedBy(w.player_id);
    let had = w.arena.items_carried_by(w.player_id).len();
    food(&mut w, "apple", pack.clone());
    let here = w.arena.actors[w.player_id].coord;
    let old = food(&mut w, "apple", ItemLocation::Floor(here));
    w.arena.items[old].erosion = 1;
    play(&mut w, ActionAst::PickUp);
    let apples = w.arena.items_carried_by(w.player_id);
    assert_eq!(apples.len(), had + 2);
    let otyp = |id: &ItemId| w.arena.items[*id].name == "apple";
    assert_eq!(apples.iter().filter(|id| otyp(id)).count(), 2);
}

/// eat.c use_tin_opener: wielding it takes the move even when she then opens
/// nothing; with the opener in hand a refusal is free.
#[test]
fn wielding_the_tin_opener_takes_the_move() {
    let mut w = alone();
    let pack = ItemLocation::CarriedBy(w.player_id);
    let opener = food(&mut w, "tin opener", pack.clone());
    let idx = letter(&w, opener);
    let turn = w.scheduler.turn;
    let lines = play(&mut w, ActionAst::Apply(idx));
    assert_eq!(lines, ["You have no tin to open."]);
    food(&mut w, "tin", pack);
    let idx = letter(&w, opener);
    for spent in [1, 0] {
        let turn = turn + 1 - spent;
        assert_eq!(w.scheduler.turn, turn);
        play(&mut w, ActionAst::Apply(idx));
        let asked = w.pending_question().expect("which tin").text;
        assert!(asked.starts_with("What do you want to open?"), "{asked}");
        play(&mut w, ActionAst::Answer(Reply::Quit));
        assert_eq!(w.scheduler.turn, turn + spent);
    }
}

/// eat.c Popeye, timeout.c stoned_dialogue: a tin that may be a lizard's is
/// opened on; one she knows to be something else is not.
#[test]
fn a_tin_that_may_save_her_is_opened_on() {
    for known in [false, true] {
        let mut w = alone();
        let pack = ItemLocation::CarriedBy(w.player_id);
        let dagger = food(&mut w, "dagger", pack.clone());
        let tin = food(&mut w, "tin", pack);
        w.arena.items[tin].obj.known = known;
        let idx = letter(&w, dagger);
        play(&mut w, ActionAst::Wield(idx));
        w.hero.afflictions.petrification = Some(PetrificationState { turns_remaining: 6 });
        let idx = letter(&w, tin);
        let lines = play(&mut w, ActionAst::Eat(idx));
        let opened = lines.contains(&"You succeed in opening the tin.".into());
        assert_eq!(opened, !known, "{lines:?}");
    }
}

/// invent.c freeinv_core: a tin that leaves the pack is not opened on.
#[test]
fn a_dropped_tin_is_not_the_one_she_opens() {
    let mut w = alone();
    let tin = {
        let pack = ItemLocation::CarriedBy(w.player_id);
        food(&mut w, "tin", pack)
    };
    w.moveloop.tin.tin = Some(tin);
    let idx = letter(&w, tin);
    play(&mut w, ActionAst::Drop(idx));
    assert_eq!(w.moveloop.tin.tin, None);
}

/// Without a kit there is nothing to tin with, and no time goes by.
#[test]
fn tinning_needs_a_kit() {
    let mut w = alone();
    let turn = w.scheduler.turn;
    let lines = play(&mut w, ActionAst::TinHere);
    assert_eq!(lines, ["You don't have anything to use or apply."]);
    assert_eq!(w.scheduler.turn, turn);
}
