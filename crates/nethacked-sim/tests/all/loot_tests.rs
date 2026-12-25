//! `#loot` and the container a hero applies: by the lines of C's pickup.c that
//! the trace `box-loot` (in `m6a_gate2`) does not reach.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{Buc, GameEvent, SimulationWorld};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, give, room, HERO};

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let text = |e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    let events = w.step_player_action(action);
    events.into_iter().filter_map(text).collect()
}

/// The letters of the menu's rows.
fn letters(w: &SimulationWorld) -> String {
    let rows = w.pending_question().map(|q| q.rows).unwrap_or_default();
    rows.iter().map(|r| r.letter).collect()
}

/// Picks the rows of `keys`.
fn pick(w: &mut SimulationWorld, keys: &str) -> Vec<String> {
    let all = letters(w);
    let row = |k: char| (all.find(k).unwrap_or_else(|| panic!("no {k} in {all}")), 0);
    act(
        w,
        ActionAst::Answer(Reply::Picks(keys.chars().map(row).collect())),
    )
}

/// A container of `kind` underfoot with a dagger and an apple in it.
fn filled(w: &mut SimulationWorld, kind: K) -> (ItemId, [ItemId; 2]) {
    let c = drop_at(w, at(HERO.0, HERO.1), kind);
    w.arena.items[c].obj.cknown = false;
    let things = [K::DAGGER, K::APPLE].map(|k| {
        let id = drop_at(w, at(HERO.0, HERO.1), k);
        w.arena.items[id].location = ItemLocation::InContainer(c);
        id
    });
    (c, things)
}

fn hearty(w: &mut SimulationWorld, hp: u32) {
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp) = (hp, hp);
}

fn turn(w: &SimulationWorld) -> u64 {
    w.scheduler.turn
}

fn has(lines: &[String], part: &str) -> bool {
    lines.iter().any(|l| l.contains(part))
}

// C: pickup.c doloot_core
#[test]
fn there_is_nothing_to_loot_on_a_bare_square() {
    let mut w = room();
    let before = turn(&w);
    let said = act(&mut w, ActionAst::Loot);
    assert_eq!(said, ["You don't find anything here to loot."]);
    assert_eq!(turn(&w), before);
}

// C: pickup.c use_container, in_or_out_menu, menu_loot, out_container
#[test]
fn a_chest_gives_what_is_picked_and_takes_one_turn() {
    let mut w = room();
    let (chest, [dagger, apple]) = filled(&mut w, K::CHEST);
    let before = turn(&w);
    act(&mut w, ActionAst::Loot);
    // she has nothing to put in
    assert_eq!(letters(&w), ":obq");
    pick(&mut w, "o");
    assert_eq!(turn(&w), before, "the menus take no time");
    let rows = w.pending_question().unwrap().rows;
    let row = rows.iter().position(|r| r.item == dagger).unwrap();
    act(&mut w, ActionAst::Answer(Reply::Picks(vec![(row, 0)])));
    assert!(w.invent().contains(&dagger));
    assert_eq!(w.arena.items_in_container(chest), [apple]);
    assert!(w.arena.items[chest].obj.cknown);
    assert!(w.pending.is_none());
    assert_eq!(turn(&w), before + 1);
}

// C: pickup.c use_container: 'b' and 'r'
#[test]
fn both_ways_are_asked_one_after_the_other() {
    let mut w = room();
    let hero = w.player_id;
    let arrow = give(&mut w, hero, K::ARROW);
    let (chest, [dagger, apple]) = filled(&mut w, K::CHEST);
    act(&mut w, ActionAst::Loot);
    assert_eq!(letters(&w), ":oibrsq");
    pick(&mut w, "b");
    // everything out, then the arrow in
    act(
        &mut w,
        ActionAst::Answer(Reply::Picks(vec![(0, 0), (1, 0)])),
    );
    let rows = w.pending_question().expect("what to put in").rows;
    let row = rows.iter().position(|r| r.item == arrow).unwrap();
    act(&mut w, ActionAst::Answer(Reply::Picks(vec![(row, 0)])));
    assert_eq!(w.arena.items_in_container(chest), [arrow]);
    assert!(w.invent().contains(&dagger) && w.invent().contains(&apple));
}

// C: pickup.c menu_loot (a count), in_container
#[test]
fn a_part_of_a_stack_goes_in() {
    let mut w = room();
    let hero = w.player_id;
    let arrows = give(&mut w, hero, K::ARROW);
    w.arena.items[arrows].quantity = 9;
    let chest = drop_at(&mut w, at(HERO.0, HERO.1), K::CHEST);
    act(&mut w, ActionAst::Loot);
    pick(&mut w, "i");
    act(&mut w, ActionAst::Answer(Reply::Picks(vec![(0, 4)])));
    let inside = w.arena.items_in_container(chest);
    assert_eq!(w.arena.items[inside[0]].quantity, 4);
    assert_eq!(w.arena.items[arrows].quantity, 5);
}

// C: pickup.c in_container (gold), use_container
#[test]
fn gold_goes_in_and_comes_out() {
    let mut w = room();
    w.player_gold = 50;
    let chest = drop_at(&mut w, at(HERO.0, HERO.1), K::CHEST);
    act(&mut w, ActionAst::Loot);
    pick(&mut w, "i");
    act(&mut w, ActionAst::Answer(Reply::Picks(vec![(0, 20)])));
    assert_eq!(w.player_gold, 30);
    let inside = w.arena.items_in_container(chest);
    assert_eq!(w.arena.items[inside[0]].quantity, 20);
    act(&mut w, ActionAst::Loot);
    pick(&mut w, "o");
    act(&mut w, ActionAst::Answer(Reply::Picks(vec![(0, 0)])));
    assert_eq!(w.player_gold, 50);
    assert!(w.arena.items_in_container(chest).is_empty());
}

// C: pickup.c use_container: 'q' and an escape
#[test]
fn doing_nothing_takes_no_time() {
    for reply in [None, Some(())] {
        let mut w = room();
        filled(&mut w, K::CHEST);
        let before = turn(&w);
        act(&mut w, ActionAst::Loot);
        match reply {
            None => act(&mut w, ActionAst::Answer(Reply::Quit)),
            Some(()) => pick(&mut w, "q"),
        };
        assert!(w.pending.is_none());
        assert_eq!(turn(&w), before);
    }
}

// C: pickup.c use_container: ':'; end.c container_contents
#[test]
fn a_look_names_the_contents_and_asks_again() {
    let mut w = room();
    let (chest, _) = filled(&mut w, K::CHEST);
    act(&mut w, ActionAst::Loot);
    let said = pick(&mut w, ":");
    assert!(has(&said, "Contents of the chest:"), "{said:?}");
    assert!(has(&said, "dagger") && has(&said, "apple"), "{said:?}");
    assert!(w.arena.items[chest].obj.cknown);
    let before = turn(&w);
    pick(&mut w, "q");
    assert_eq!(turn(&w), before + 1, "gaining info takes the turn");
}

// C: pickup.c do_loot_cont
#[test]
fn a_locked_chest_says_so() {
    let mut w = room();
    let (chest, _) = filled(&mut w, K::CHEST);
    w.arena.items[chest].locked = true;
    w.arena.items[chest].obj.lknown = false;
    let said = act(&mut w, ActionAst::Loot);
    assert!(
        has(&said, "Hmmm, the chest turns out to be locked."),
        "{said:?}"
    );
    let said = act(&mut w, ActionAst::Loot);
    assert!(has(&said, "The chest is locked."), "{said:?}");
    assert!(w.pending.is_none());
}

// C: pickup.c use_container: otrapped
#[test]
fn a_trapped_chest_springs_and_nothing_is_asked() {
    let mut w = room();
    hearty(&mut w, 500);
    let (chest, _) = filled(&mut w, K::CHEST);
    w.arena.items[chest].trapped = true;
    act(&mut w, ActionAst::Loot);
    assert!(w.pending.is_none());
    assert!(w.arena.items.get(chest).is_none_or(|c| !c.trapped));
}

// C: pickup.c do_loot_cont: BAG_OF_TRICKS
#[test]
fn a_bag_of_tricks_bites() {
    let mut w = room();
    hearty(&mut w, 50);
    drop_at(&mut w, at(HERO.0, HERO.1), K::BAG_OF_TRICKS);
    let said = act(&mut w, ActionAst::Loot);
    assert!(
        has(&said, "It develops a huge set of teeth and bites you!"),
        "{said:?}"
    );
    let hero = w.player_id;
    assert!((40..50).contains(&w.arena.actors[hero].hp));
}

// C: pickup.c doloot; invent.c addinv_core0 (loot_reset_justpicked)
#[test]
fn what_is_looted_is_what_was_just_picked_up() {
    let mut w = room();
    let hero = w.player_id;
    let arrow = give(&mut w, hero, K::ARROW);
    w.arena.items[arrow].obj.pickup_prev = true;
    let (_, things) = filled(&mut w, K::CHEST);
    act(&mut w, ActionAst::Loot);
    pick(&mut w, "o");
    act(
        &mut w,
        ActionAst::Answer(Reply::Picks(vec![(0, 0), (1, 0)])),
    );
    assert!(!w.arena.items[arrow].obj.pickup_prev);
    assert!(things.iter().all(|&t| w.arena.items[t].obj.pickup_prev));
}

// C: pickup.c doloot_core: "Loot which containers?"
#[test]
fn of_several_containers_the_picked_are_looted_in_turn() {
    let mut w = room();
    filled(&mut w, K::CHEST);
    filled(&mut w, K::SACK);
    act(&mut w, ActionAst::Loot);
    assert_eq!(w.pending_question().unwrap().text, "Loot which containers?");
    pick(&mut w, "ab");
    let first = w.looted().unwrap();
    assert_eq!(letters(&w), ":obnq");
    pick(&mut w, "n");
    let second = w.looted().unwrap();
    assert_ne!(first, second);
    assert_eq!(letters(&w), ":obq");
    pick(&mut w, "q");
    assert!(w.pending.is_none());
}

// C: pickup.c boh_loss, mbag_item_gone, use_container (emptymsg)
#[test]
fn a_cursed_bag_of_holding_loses_things() {
    let mut lost = 0;
    for seed in 0..40 {
        let mut w = room();
        w.rng = rand::SeedableRng::seed_from_u64(seed);
        let (bag, _) = filled(&mut w, K::BAG_OF_HOLDING);
        w.arena.items[bag].buc = Buc::Cursed;
        w.arena.items[bag].is_bag_of_holding = true;
        let said = act(&mut w, ActionAst::Loot);
        let left = w.arena.items_in_container(bag).len();
        let told = (said.iter())
            .filter(|l| l.contains("vanished!") || l.contains("disappear!"))
            .count();
        assert_eq!(told, 2 - left, "{said:?}");
        lost += told;
    }
    // 80 things, one in thirteen each
    assert!((1..=16).contains(&lost), "{lost}");
}

// C: apply.c doapply: use_container(&obj, 1, FALSE)
#[test]
fn a_sack_in_the_pack_is_opened_by_applying_it() {
    let mut w = room();
    let hero = w.player_id;
    let (sack, [dagger, _]) = filled(&mut w, K::SACK);
    w.arena.items[sack].location = ItemLocation::CarriedBy(hero);
    let index = w.invent().iter().position(|&i| i == sack).unwrap();
    act(&mut w, ActionAst::Apply(index));
    assert!(matches!(w.pending, Some(PendingQuestion::Loot(_))));
    // the sack is all she has
    assert_eq!(letters(&w), ":obq");
    pick(&mut w, "o");
    act(
        &mut w,
        ActionAst::Answer(Reply::Picks(vec![(0, 0), (1, 0)])),
    );
    assert!(w.invent().contains(&dagger));
}

// C: pickup.c lift_object, menu_loot
#[test]
fn a_heavy_load_is_asked_about_and_the_rest_follows() {
    let mut w = room();
    let (chest, [_, apple]) = filled(&mut w, K::CHEST);
    let anvil = w.arena.items_in_container(chest)[0];
    w.arena.items[anvil].weight = 700;
    w.arena.items[anvil].quantity = 1;
    act(&mut w, ActionAst::Loot);
    pick(&mut w, "o");
    act(
        &mut w,
        ActionAst::Answer(Reply::Picks(vec![(0, 0), (1, 0)])),
    );
    if matches!(w.pending, Some(PendingQuestion::Lift(_))) {
        act(&mut w, ActionAst::Answer(Reply::Yes));
    }
    assert!(w.pending.is_none());
    assert!(w.invent().contains(&apple), "the pick after the question");
}

// the question and what it will go on with survive a save
#[test]
fn a_save_in_the_middle_goes_on() {
    let mut w = room();
    let (chest, _) = filled(&mut w, K::CHEST);
    act(&mut w, ActionAst::Loot);
    pick(&mut w, "o");
    let json = w.to_save_json().unwrap();
    let mut w = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    act(
        &mut w,
        ActionAst::Answer(Reply::Picks(vec![(0, 0), (1, 0)])),
    );
    assert!(w.arena.items_in_container(chest).is_empty());
}

/// Loots toward the key `way`.
fn toward(w: &mut SimulationWorld, way: &str) -> Vec<String> {
    let asked = act(w, ActionAst::Loot);
    assert_eq!(asked, Vec::<String>::new());
    assert!(matches!(w.pending, Some(PendingQuestion::Direction(_))));
    act(w, ActionAst::Answer(Reply::Text(way.into())))
}

fn saddled_pony(w: &mut SimulationWorld) -> nethacked_arena::ActorId {
    let pony = walk::spawn(w, M::PONY, at(HERO.0 + 1, HERO.1));
    w.put_saddle_on_mon(None, pony, &mut Vec::new());
    pony
}

/// The recorded games of C in which she loots a pony.
#[cfg(feature = "oracle")]
#[test]
fn the_traces_of_saddles() {
    for name in ["saddle-take", "saddle-stuck"] {
        let r = nethacked_sim::oracle::replay_turns(&nethacked_sim::oracle::load(name));
        let end = r.difference.map(|d| d.text).or(r.stopped);
        assert_eq!((end, r.agreed), (None, r.played), "{name}");
        assert!(r.played > 0, "{name}");
    }
}

// C: pickup.c doloot_core, loot_mon
#[test]
fn a_saddle_is_asked_about_and_comes_off() {
    let mut w = room();
    let pony = saddled_pony(&mut w);
    let before = turn(&w);
    assert!(toward(&mut w, "l").is_empty());
    let q = w.pending_question().expect("asked");
    assert_eq!(q.text, "Do you want to remove the saddle from the pony?");
    let said = act(&mut w, ActionAst::Answer(Reply::Yes));
    assert!(
        has(&said, "You take the saddle off of the pony."),
        "{said:?}"
    );
    assert!(w
        .which_armor(pony, nethacked_data::WornMask::W_SADDLE)
        .is_none());
    let pack = w.arena.items_carried_by(w.player_id);
    assert!(pack.iter().any(|&i| w.otyp(i) == Some(K::SADDLE)));
    assert_eq!(turn(&w), before + 1);
}

// C: pickup.c doloot_core
#[test]
fn a_direction_with_nothing_in_it_takes_no_time() {
    let mut w = room();
    saddled_pony(&mut w);
    let before = turn(&w);
    for (way, line) in [
        ("h", "You don't find anything there to loot."),
        (".", "You don't find anything here to loot."),
        (">", "You don't find anything here to loot."),
        ("x", "Never mind."),
    ] {
        assert_eq!(toward(&mut w, way), [line], "{way}");
    }
    drop_at(&mut w, at(HERO.0 - 1, HERO.1), K::CHEST);
    let line = "You have to be at a container to loot it.";
    assert_eq!(toward(&mut w, "h"), [line]);
    assert_eq!(turn(&w), before);
    // the ceiling costs a turn, C's way
    let said = toward(&mut w, "<");
    assert!(has(&said, "to loot on the ceiling."), "{said:?}");
    assert_eq!(turn(&w), before + 1);
}

// C: pickup.c doloot_core: prev_inquiry
#[test]
fn a_chest_under_the_pony_is_out_of_reach() {
    let mut w = room();
    saddled_pony(&mut w);
    drop_at(&mut w, at(HERO.0 + 1, HERO.1), K::CHEST);
    toward(&mut w, "l");
    let said = act(&mut w, ActionAst::Answer(Reply::No));
    let line = "You can't loot anything else there with the saddled pony in the way.";
    assert!(has(&said, line), "{said:?}");
}

// C: pickup.c doloot_core: select_menu gives 0
#[test]
fn a_menu_left_with_nothing_picked_goes_on_to_the_monsters() {
    let mut w = room();
    for _ in 0..2 {
        drop_at(&mut w, at(HERO.0, HERO.1), K::CHEST);
    }
    act(&mut w, ActionAst::Loot);
    let said = pick(&mut w, "");
    assert_eq!(said, ["You don't find anything here to loot."]);
    saddled_pony(&mut w);
    act(&mut w, ActionAst::Loot);
    pick(&mut w, "");
    assert!(matches!(w.pending, Some(PendingQuestion::Direction(_))));
}
