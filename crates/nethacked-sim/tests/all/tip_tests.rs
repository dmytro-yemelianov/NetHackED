//! `#tip`: by the lines of C's pickup.c, makemon.c and mkobj.c that the trace
//! `box-tip` (in `m6a_gate2`) does not reach.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::ItemKindId as K;
use nethacked_sim::{Buc, GameEvent, SimulationWorld};
use rand::SeedableRng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack.rs"]
mod pack;
#[path = "support/walk.rs"]
mod walk;

use crate::p1_pay_tests::store;
use walk::{at, drop_at, give, room, HERO};

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let text = |e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    let events = w.step_player_action(action);
    events.into_iter().filter_map(text).collect()
}

fn answer(w: &mut SimulationWorld, reply: Reply) -> Vec<String> {
    act(w, ActionAst::Answer(reply))
}

fn letters(w: &SimulationWorld) -> String {
    let rows = w.pending_question().map(|q| q.rows).unwrap_or_default();
    rows.iter().map(|r| r.letter).collect()
}

fn pick(w: &mut SimulationWorld, key: char) -> Vec<String> {
    let row = letters(w).find(key).unwrap();
    answer(w, Reply::Picks(vec![(row, 0)]))
}

fn text(w: &SimulationWorld) -> String {
    w.pending_question().map(|q| q.text).unwrap_or_default()
}

fn has(lines: &[String], part: &str) -> bool {
    lines.iter().any(|l| l.contains(part))
}

fn put(w: &mut SimulationWorld, container: ItemId, kinds: &[K]) -> Vec<ItemId> {
    let one = |k: &K| {
        let id = drop_at(w, at(HERO.0, HERO.1), *k);
        w.arena.items[id].location = ItemLocation::InContainer(container);
        id
    };
    kinds.iter().map(one).collect()
}

/// A container underfoot with a dagger and an apple in it.
fn filled(w: &mut SimulationWorld, kind: K) -> (ItemId, Vec<ItemId>) {
    let c = drop_at(w, at(HERO.0, HERO.1), kind);
    let known = &mut w.arena.items[c].obj;
    (known.bknown, known.cknown, known.lknown) = (false, false, false);
    (c, put(w, c, &[K::DAGGER, K::APPLE]))
}

fn held(w: &mut SimulationWorld, kind: K) -> ItemId {
    let hero = w.player_id;
    give(w, hero, kind)
}

fn on_floor(w: &SimulationWorld, item: ItemId) -> bool {
    w.arena.items[item].location == ItemLocation::Floor(w.hero_coord())
}

/// Tips a thing of the pack; the floor has no container.
fn tip_held(w: &mut SimulationWorld, item: ItemId) -> Vec<String> {
    act(w, ActionAst::Tip);
    assert_eq!(text(w), "What do you want to tip?");
    let row = w.pending_question().unwrap().rows;
    let row = row.iter().position(|r| r.item == item).unwrap();
    answer(w, Reply::Picks(vec![(row, 0)]))
}

// C: pickup.c tipcontainer
#[test]
fn a_chest_is_tipped_out_on_the_floor_in_one_turn() {
    let mut w = room();
    let (chest, things) = filled(&mut w, K::CHEST);
    act(&mut w, ActionAst::Tip);
    assert_eq!(text(&w), "There is a chest here, tip it?");
    let before = w.scheduler.turn;
    answer(&mut w, Reply::Yes);
    assert_eq!(text(&w), "Where to tip the contents of a chest");
    let said = pick(&mut w, '-');
    assert_eq!(said[0], "Objects spill out:");
    assert!(said[1].ends_with(',') && said[2].ends_with('.'), "{said:?}");
    assert!(things.iter().all(|&t| on_floor(&w, t)));
    assert!(w.arena.items_in_container(chest).is_empty());
    assert_eq!(w.scheduler.turn, before + 1);
    // and again: it is empty
    act(&mut w, ActionAst::Tip);
    answer(&mut w, Reply::Yes);
    let said = pick(&mut w, '-');
    assert!(has(&said, "The chest is empty."), "{said:?}");
}

// C: pickup.c dotip: 'q' ends it, 'n' goes on to the pack; an escape from the
// second menu takes the time
#[test]
fn what_the_answers_lead_to() {
    let mut w = room();
    let (_, things) = filled(&mut w, K::CHEST);
    let sack = held(&mut w, K::SACK);
    let before = w.scheduler.turn;
    act(&mut w, ActionAst::Tip);
    answer(&mut w, Reply::Quit);
    assert!(w.pending.is_none());
    act(&mut w, ActionAst::Tip);
    answer(&mut w, Reply::No);
    assert_eq!(text(&w), "What do you want to tip?");
    answer(&mut w, Reply::Quit);
    assert_eq!(w.scheduler.turn, before);
    act(&mut w, ActionAst::Tip);
    answer(&mut w, Reply::Yes);
    answer(&mut w, Reply::Quit);
    assert_eq!(w.scheduler.turn, before + 1);
    assert!(!things.iter().any(|&t| on_floor(&w, t)));
    // into the sack
    act(&mut w, ActionAst::Tip);
    answer(&mut w, Reply::Yes);
    let letter = w.inv_letter(sack);
    let said = pick(&mut w, letter);
    assert_eq!(said[0], "Objects tumble into the bag.");
    assert_eq!(w.arena.items_in_container(sack).len(), 2);
}

// C: pickup.c choose_tip_container_menu
#[test]
fn of_several_containers_one_is_chosen_or_the_pack() {
    let mut w = room();
    filled(&mut w, K::CHEST);
    filled(&mut w, K::SACK);
    held(&mut w, K::APPLE);
    act(&mut w, ActionAst::Tip);
    assert_eq!(text(&w), "Tip which container?");
    assert_eq!(letters(&w), "abi");
    pick(&mut w, 'i');
    assert_eq!(text(&w), "What do you want to tip?");
    answer(&mut w, Reply::Quit);
    act(&mut w, ActionAst::Tip);
    pick(&mut w, 'b');
    assert!(text(&w).starts_with("Where to tip"), "{}", text(&w));
}

// C: pickup.c tipcontainer_checks: olocked, otrapped
#[test]
fn a_locked_or_a_trapped_chest_keeps_its_things() {
    for trapped in [false, true] {
        let mut w = room();
        let hero = &mut w.arena.actors[w.player_id];
        (hero.hp, hero.max_hp) = (500, 500);
        let (chest, things) = filled(&mut w, K::CHEST);
        let c = &mut w.arena.items[chest];
        (c.locked, c.trapped) = (!trapped, trapped);
        act(&mut w, ActionAst::Tip);
        answer(&mut w, Reply::Yes);
        let said = pick(&mut w, '-');
        assert_eq!(has(&said, "The chest is locked."), !trapped, "{said:?}");
        let kept = |&t: &ItemId| w.arena.items.get(t).is_none_or(|_| !on_floor(&w, t));
        assert!(things.iter().all(kept));
        assert!(w.arena.items.get(chest).is_none_or(|c| !c.trapped));
    }
}

// C: pickup.c tipcontainer: mbag_explodes, do_boh_explosion
#[test]
fn a_wand_of_cancellation_blows_up_the_bag_it_tumbles_into() {
    let mut blown = 0;
    for seed in 0..40 {
        let mut w = room();
        w.rng = SeedableRng::seed_from_u64(seed);
        let hero = &mut w.arena.actors[w.player_id];
        (hero.hp, hero.max_hp) = (500, 500);
        let chest = drop_at(&mut w, at(HERO.0, HERO.1), K::CHEST);
        let wand = put(&mut w, chest, &[K::WAN_CANCELLATION])[0];
        w.arena.items[wand].enchantment = 5;
        let bag = held(&mut w, K::BAG_OF_HOLDING);
        w.arena.items[bag].is_bag_of_holding = true;
        act(&mut w, ActionAst::Tip);
        answer(&mut w, Reply::Yes);
        let letter = w.inv_letter(bag);
        let said = pick(&mut w, letter);
        if has(&said, "you are blasted by a magical explosion!") {
            assert!(!w.arena.items.contains_key(bag) && !w.arena.items.contains_key(wand));
            assert!(w.arena.actors[w.player_id].hp < 500);
            blown += 1;
        } else {
            assert_eq!(w.arena.items_in_container(bag), [wand]);
        }
    }
    assert!(blown > 0);
}

// C: pickup.c tipcontainer: is_boh_item_gone
#[test]
fn a_cursed_bag_of_holding_loses_some_of_what_falls_out() {
    let mut lost = 0;
    for seed in 0..40 {
        let mut w = room();
        w.rng = SeedableRng::seed_from_u64(seed);
        let (bag, things) = filled(&mut w, K::BAG_OF_HOLDING);
        w.arena.items[bag].is_bag_of_holding = true;
        w.arena.items[bag].buc = Buc::Cursed;
        act(&mut w, ActionAst::Tip);
        answer(&mut w, Reply::Yes);
        pick(&mut w, '-');
        lost += things
            .iter()
            .filter(|t| !w.arena.items.contains_key(**t))
            .count();
        assert!(w.arena.items_in_container(bag).is_empty());
    }
    assert!((1..=16).contains(&lost), "{lost}");
}

// C: makemon.c bagotricks, pickup.c tipcontainer_checks
#[test]
fn a_bag_of_tricks_is_emptied_of_its_monsters() {
    let mut w = room();
    let bag = held(&mut w, K::BAG_OF_TRICKS);
    w.arena.items[bag].enchantment = 3;
    let before = w.arena.actors.len();
    tip_held(&mut w, bag);
    pick(&mut w, '-');
    assert_eq!(w.arena.items[bag].enchantment, 0);
    assert!(w.arena.items[bag].obj.cknown);
    assert!(w.arena.actors.len() >= before + 3);
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp) = (500, 500);
    tip_held(&mut w, bag);
    let said = pick(&mut w, '-');
    assert!(has(&said, "It's empty."), "{said:?}");
}

// C: mkobj.c hornoplenty
#[test]
fn a_horn_of_plenty_spills_all_its_food() {
    let mut w = room();
    let horn = held(&mut w, K::HORN_OF_PLENTY);
    w.arena.items[horn].enchantment = 4;
    w.arena.items[horn].buc = Buc::Blessed;
    tip_held(&mut w, horn);
    let said = pick(&mut w, '-');
    let spilt = said.iter().filter(|l| l.contains("spill")).count();
    assert_eq!(spilt, 4, "{said:?}");
    let floor = w.arena.items_at_floor(w.hero_coord());
    assert!(!floor.is_empty());
    assert!(floor.iter().all(|&i| w.arena.items[i].buc == Buc::Blessed));
    assert_eq!(w.arena.items[horn].enchantment, 0);
}

// C: pickup.c dotip: spillage, and what is not covered
#[test]
fn a_thing_that_is_no_container_spills_little_or_nothing() {
    for (kind, line, time) in [
        (K::FOOD_RATION, "Some crumbs spill onto the ", 1),
        (K::CAN_OF_GREASE, "Some grease spills onto the ", 1),
        (K::STATUE, "Nothing interesting happens.", 0),
        (K::DAGGER, "Nothing happens.", 0),
    ] {
        let mut w = room();
        let item = held(&mut w, kind);
        w.arena.items[item].enchantment = 2;
        let before = w.scheduler.turn;
        let said = tip_held(&mut w, item);
        assert!(has(&said, line), "{said:?}");
        assert_eq!(w.scheduler.turn, before + time);
        let spent = i8::from(kind == K::CAN_OF_GREASE);
        assert_eq!(w.arena.items[item].enchantment, 2 - spent);
    }
}

// C: pickup.c tipcontainer: maybeshopgoods, addtobill
#[test]
fn what_falls_out_of_a_shops_chest_is_not_hers() {
    let (mut w, _) = store(0);
    let here = w.hero_coord();
    let chest = pack::floor(&mut w, K::CHEST, 1, here);
    let c = &mut w.arena.items[chest];
    (c.locked, c.trapped) = (false, false);
    let ware = pack::floor(&mut w, K::DAGGER, 1, here);
    w.arena.items[ware].location = ItemLocation::InContainer(chest);
    act(&mut w, ActionAst::Tip);
    answer(&mut w, Reply::Yes);
    let said = pick(&mut w, '-');
    assert_eq!(said[0], "An object spills out.");
    assert!(has(&said, "drops to the "), "{said:?}");
    assert!(on_floor(&w, ware));
    // back on the shop's floor it is off the bill, and still the shop's
    assert!(!w.is_unpaid(ware) && !w.arena.items[ware].obj.no_charge);
}
