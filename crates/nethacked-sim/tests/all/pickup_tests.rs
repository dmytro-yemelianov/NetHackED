//! Picking up (cards K2, K3): what the hero can lift, what she is asked, what
//! a pick up says, and a menu's picks. Replays `pickup-partial`.

#[path = "support/stacks.rs"]
mod stacks;

use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId};
use nethacked_sim::oracle::{self, Draw, TraceEvent};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Buc, Tile};
use stacks::{act, carry, floor, hero, hero_with_kit, pack, HERE};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn yes() -> ActionAst {
    ActionAst::Answer(Reply::Yes)
}

fn quantity(w: &SimulationWorld, id: ItemId) -> Option<u32> {
    w.arena.items.get(id).map(|item| item.quantity)
}

fn on_floor(w: &SimulationWorld, id: ItemId) -> bool {
    w.arena.items[id].location == ItemLocation::Floor(HERE)
}

/// The question that waits, if any.
fn asked(w: &SimulationWorld) -> Option<String> {
    w.pending_question().map(|q| q.text)
}

/// What the hero carries beside what she could not: C `max_capacity`.
fn room_left(w: &SimulationWorld) -> i64 {
    3 * i64::from(w.hero_weight_capacity()) - i64::from(w.hero_carried_weight())
}

// C: pickup.c pickup_object, carry_count, lift_object, pickup_prinv
#[test]
fn pickup_partial_replays() {
    let t = oracle::load("pickup-partial");
    let mut w = hero_with_kit();
    oracle::hero_from_header(&mut w, &t);
    // 281 is what a pack of 110 leaves room for: the kit (90) and, in the
    // recorded game, a second ration or a lamp (20 each)
    if w.hero_carried_weight() == 90 {
        floor(&mut w, K::FOOD_RATION, 1, HERE);
        act(&mut w, ActionAst::PickUp);
        w.scheduler.turn = 1;
    }
    assert_eq!(w.hero_carried_weight(), 110);
    let pile = floor(&mut w, K::DAGGER, 300, HERE);
    let answered = t
        .events
        .iter()
        .position(|e| *e == TraceEvent::Cmd("yn y".into()));
    let (before, after) = t.events.split_at(answered.unwrap());
    let said = |part: &[TraceEvent]| -> Vec<String> {
        let msg = |e: &TraceEvent| match e {
            TraceEvent::Msg(m) => Some(m.clone()),
            _ => None,
        };
        part.iter().filter_map(msg).collect()
    };
    let drawn = |part: &[TraceEvent]| -> Vec<Draw> {
        let rng = |e: &TraceEvent| match e {
            TraceEvent::Rng(d) => Some(d.clone()),
            _ => None,
        };
        part.iter().filter_map(rng).collect()
    };
    w.attach_tape(drawn(before));
    let turn = w.scheduler.turn;
    assert_eq!(act(&mut w, ActionAst::PickUp), said(before));
    let ask = before.iter().find_map(|e| match e {
        TraceEvent::Ask(a) => Some(a.clone()),
        _ => None,
    });
    assert_eq!(asked(&w), ask);
    assert_eq!(w.scheduler.turn, turn, "C waits in the question");
    assert_eq!((w.tape_left(), quantity(&w, pile)), (0, Some(300)));
    w.attach_tape(drawn(after));
    assert_eq!(act(&mut w, yes()), said(after));
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    assert_eq!((asked(&w), quantity(&w, pile)), (None, Some(19)));
    assert_eq!(pack(&w)[1], ('b', 282));
}

// C: pickup.c lift_object
#[test]
fn a_refused_lift_leaves_the_stack_whole() {
    for reply in [Reply::No, Reply::Quit] {
        let mut w = hero();
        let pile = floor(&mut w, K::DAGGER, 300, HERE);
        let some = "You can only lift some of the 300 daggers lying here.";
        assert_eq!(act(&mut w, ActionAst::PickUp), [some]);
        let question = asked(&w).unwrap();
        assert!(question.starts_with("You have extreme difficulty lifting 2"));
        let (turn, ident) = (w.scheduler.turn, w.ident);
        // only an answer goes on
        assert_eq!(act(&mut w, ActionAst::Wait), [question.clone()]);
        let picks = ActionAst::Answer(Reply::Text("y".into()));
        assert_eq!(act(&mut w, picks), [question.clone()]);
        assert_eq!((w.scheduler.turn, asked(&w)), (turn, Some(question)));

        assert!(act(&mut w, ActionAst::Answer(reply)).is_empty());
        assert_eq!((quantity(&w, pile), asked(&w)), (Some(300), None));
        assert!(on_floor(&w, pile) && w.invent().is_empty());
        assert_eq!(w.ident, ident, "nothing was split off");
        assert_eq!(w.scheduler.turn, turn + 1, "C dopickup: ECMD_TIME");
    }
}

// C: pickup.c carry_count
#[test]
fn what_cannot_be_lifted_is_told() {
    let cases = [
        // (how many lie there, whether she has something, the line)
        (
            1,
            true,
            "There is a boulder here, but you cannot lift any more.",
        ),
        (
            1,
            false,
            "There is a boulder here, but it is too heavy for you to lift.",
        ),
        (
            2,
            false,
            "There are 2 boulders here, but even one is too heavy for you to lift.",
        ),
    ];
    for (quan, holds, want) in cases {
        let mut w = hero();
        if holds {
            carry(&mut w, K::DAGGER, 1);
        }
        let rock = floor(&mut w, K::BOULDER, quan, HERE);
        let turn = w.scheduler.turn;
        assert_eq!(act(&mut w, ActionAst::PickUp), [want]);
        assert!(on_floor(&w, rock));
        assert_eq!(w.scheduler.turn, turn + 1);
    }
}

// C: pickup.c lift_object
#[test]
fn a_full_pack_takes_only_what_merges() {
    let mut w = hero();
    let stack = carry(&mut w, K::DAGGER, 1);
    for _ in 0..51 {
        carry(&mut w, K::ARROW, 1);
    }
    floor(&mut w, K::DAGGER, 1, HERE);
    let line = "a - 2 daggers (2 in total).".to_string();
    let said = act(&mut w, ActionAst::PickUp);
    assert_eq!(said, [line.replace("2 daggers", "a dagger")]);
    assert_eq!(quantity(&w, stack), Some(2));

    let gold = floor(&mut w, K::GOLD_PIECE, 5, HERE);
    let dart = floor(&mut w, K::DART, 1, HERE);
    let full = "Your knapsack cannot accommodate any more items";
    let said = act(&mut w, ActionAst::PickUp);
    assert_eq!(said, [format!("{full} (except gold).")]);
    assert!(on_floor(&w, dart));
    w.arena.items.remove(gold);
    let said = act(&mut w, ActionAst::PickUp);
    assert_eq!(said, [format!("{full}.")]);
    w.arena.items.remove(dart);

    // one loadstone comes all the same, another does not
    floor(&mut w, K::LOADSTONE, 1, HERE);
    let said = act(&mut w, ActionAst::PickUp).remove(0);
    assert!(said.ends_with("# - a gray stone."), "{said}");
    let other = floor(&mut w, K::LOADSTONE, 1, HERE);
    w.arena.items[other].buc = Buc::Cursed;
    let said = act(&mut w, ActionAst::PickUp);
    let much = "You are carrying too much stuff to pick up another gray stone.";
    assert_eq!(said[0], much);
    assert!(on_floor(&w, other));
}

// C: pickup.c pickup_object
#[test]
fn scare_monster_turns_to_dust_the_second_time() {
    const DUST: &str = "The scroll turns to dust as you pick it up.";
    let drop = || ActionAst::Drop(0);
    let spe = |w: &SimulationWorld| w.arena.items.values().next().map(|i| i.enchantment);
    let mut w = hero();
    floor(&mut w, K::SCR_SCARE_MONSTER, 1, HERE);
    assert!(act(&mut w, ActionAst::PickUp)[0].starts_with("a - a scroll labeled "));
    assert_eq!(spe(&w), Some(1));
    act(&mut w, drop());
    assert_eq!(act(&mut w, ActionAst::PickUp), [DUST]);
    assert!(w.arena.items.is_empty());
    let called = asked(&w).unwrap();
    assert!(called.starts_with("Call a scroll labeled "), "{called}");
    let turn = w.scheduler.turn;
    act(&mut w, ActionAst::Answer(Reply::Quit));
    assert_eq!(w.scheduler.turn, turn + 1, "the pick up took its move");

    // a blessed one has one pick up more, a cursed one has none
    let scroll = floor(&mut w, K::SCR_SCARE_MONSTER, 1, HERE);
    w.arena.items[scroll].buc = Buc::Blessed;
    act(&mut w, ActionAst::PickUp);
    let item = &w.arena.items[scroll];
    assert_eq!((item.buc, item.enchantment), (Buc::Uncursed, 0));
    w.arena.items[scroll].buc = Buc::Cursed;
    act(&mut w, drop());
    assert_eq!(act(&mut w, ActionAst::PickUp), [DUST]);

    // what she does not take is as good as new
    let mut w = hero();
    let ball = carry(&mut w, K::HEAVY_IRON_BALL, 1);
    w.arena.items[ball].weight = 2 * w.hero_weight_capacity() - 3;
    let scroll = floor(&mut w, K::SCR_SCARE_MONSTER, 1, HERE);
    act(&mut w, ActionAst::PickUp);
    assert_eq!(w.arena.items[scroll].enchantment, 1);
    act(&mut w, ActionAst::Answer(Reply::No));
    assert_eq!(w.arena.items[scroll].enchantment, 0);

    // nor does the part change that she cannot lift
    let mut w = hero();
    let ball = carry(&mut w, K::HEAVY_IRON_BALL, 1);
    w.arena.items[ball].weight = 3 * w.hero_weight_capacity() - 10;
    let pile = floor(&mut w, K::SCR_SCARE_MONSTER, 3, HERE);
    let some = "You can only lift one of the 3 scrolls labeled ";
    assert!(act(&mut w, ActionAst::PickUp)[0].starts_with(some));
    assert!(asked(&w).is_none(), "she is Overtaxed already");
    let left = &w.arena.items[pile];
    assert_eq!((left.enchantment, left.quantity), (0, 2));
}

// C: pickup.c pickup_prinv
#[test]
fn the_prefix_shows_once_per_load_change() {
    let mut w = hero();
    let ball = carry(&mut w, K::HEAVY_IRON_BALL, 1);
    w.arena.items[ball].weight = w.hero_weight_capacity() - 15;
    for line in [
        "b - a dagger.",
        "You have a little trouble lifting c - a dart.",
    ] {
        let kind = if line.starts_with('b') {
            K::DAGGER
        } else {
            K::DART
        };
        let quan = if kind == K::DART { 9 } else { 1 };
        floor(&mut w, kind, quan, HERE);
        let said = act(&mut w, ActionAst::PickUp);
        assert_eq!(said[0], line.replace("a dart", "9 darts"));
    }
}

// C: pickup.c carry_count (GOLD_WT, GOLD_CAPACITY), pick_obj
#[test]
fn gold_goes_into_the_purse_and_weighs_with_it() {
    let mut w = hero();
    floor(&mut w, K::GOLD_PIECE, 150, HERE);
    assert_eq!(act(&mut w, ActionAst::PickUp), ["$ - 150 gold pieces."]);
    floor(&mut w, K::GOLD_PIECE, 1, HERE);
    let one = "$ - a gold piece (151 in total).";
    assert_eq!(act(&mut w, ActionAst::PickUp), [one]);
    assert_eq!((w.player_gold, w.hero_carried_weight()), (151, 2));
    assert!(w.arena.items.is_empty());

    // 10 weight units are left, and 151 pieces take 2 already
    let ball = carry(&mut w, K::HEAVY_IRON_BALL, 1);
    w.arena.items[ball].weight = 3 * w.hero_weight_capacity() - 12;
    assert_eq!(room_left(&w), 10);
    let pile = floor(&mut w, K::GOLD_PIECE, 5000, HERE);
    let said = act(&mut w, ActionAst::PickUp);
    let some = "You can only lift some of the 5000 gold pieces lying here.";
    assert_eq!(said[0], some);
    assert_eq!(room_left(&w), 1, "all that fits");
    let left = quantity(&w, pile).unwrap();
    assert_eq!(w.player_gold + left, 5151);
    w.player_gold += 1;
    assert_eq!(room_left(&w), 0, "and not one more");
}

// C: pickup.c out_container, carry_count, delta_cwt
#[test]
fn a_container_gives_what_she_can_carry() {
    let take = ActionAst::TakeFromContainer {
        container_index: 0,
        item_index: 0,
    };
    // what is in a sack weighs on her already: all of it comes out
    let mut w = hero();
    let (sack, quan) = (carry(&mut w, K::SACK, 1), 200);
    let inside = floor(&mut w, K::DAGGER, quan, HERE);
    w.arena.items[inside].location = ItemLocation::InContainer(sack);
    let load = w.hero_carried_weight();
    act(&mut w, take.clone());
    assert_eq!(pack(&w), [('a', 1), ('b', quan)]);
    assert_eq!((asked(&w), w.hero_carried_weight()), (None, load));

    // in a bag of holding it weighed half
    let mut w = hero();
    let bag = carry(&mut w, K::BAG_OF_HOLDING, 1);
    let max = 3 * w.hero_weight_capacity();
    let quan = max / 10 + 10; // more than she can, and they all fit in half
    let inside = floor(&mut w, K::DAGGER, quan, HERE);
    w.arena.items[inside].location = ItemLocation::InContainer(bag);
    let some = format!("You can only carry some of the {quan} daggers in the bag.");
    assert_eq!(act(&mut w, take), [some]);
    let question = asked(&w).unwrap();
    let start = "You have extreme difficulty removing ";
    assert!(question.starts_with(start), "{question}");
    let said = act(&mut w, yes());
    assert!(said[0].starts_with(&format!("{start}b - ")), "{said:?}");
    let (letter, count) = pack(&w)[1];
    assert_eq!((letter, quantity(&w, inside)), ('b', Some(quan - count)));
    // C counts the bag without any of them, however many come out
    assert!(15 + 10 * count < max && 15 + 10 * (count + 1) >= max);
}

// C: invent.c addinv_core0 (gl.loot_reset_justpicked), which only pickup.c
// doloot sets: applying a carried sack leaves it alone
#[test]
fn a_carried_container_adds_to_what_was_just_picked_up() {
    let mut w = hero();
    let sack = carry(&mut w, K::SACK, 1);
    w.arena.items[sack].obj.pickup_prev = false;
    let marked = |w: &SimulationWorld| -> Vec<String> {
        let pack = w.invent().into_iter().map(|id| &w.arena.items[id]);
        let marked = pack.filter(|item| item.obj.pickup_prev);
        marked.map(|item| item.name.clone()).collect()
    };
    floor(&mut w, K::DAGGER, 1, HERE);
    act(&mut w, ActionAst::PickUp);
    assert_eq!(marked(&w), ["dagger"]);
    for (kind, all) in [
        (K::ARROW, &["dagger", "arrow"][..]),
        (K::DART, &["dagger", "arrow", "dart"]),
    ] {
        let inside = floor(&mut w, kind, 1, HERE);
        w.arena.items[inside].location = ItemLocation::InContainer(sack);
        let take = ActionAst::TakeFromContainer {
            container_index: 0,
            item_index: 0,
        };
        act(&mut w, take);
        assert_eq!(marked(&w), all);
    }
    // the next pick up starts anew
    floor(&mut w, K::APPLE, 1, HERE);
    act(&mut w, ActionAst::PickUp);
    assert_eq!(marked(&w), ["apple"]);
}

// C: pickup.c fatal_corpse_mistake
#[test]
fn a_bare_hand_on_a_cockatrice_corpse_is_fatal() {
    for gloves in [false, true] {
        let mut w = hero();
        if gloves {
            let gloves = carry(&mut w, K::LEATHER_GLOVES, 1);
            w.setworn(Some(gloves), nethacked_sim::WornMask::W_ARMG);
        }
        let corpse = floor(&mut w, K::CORPSE, 1, HERE);
        let species = MonsterSpeciesId::COCKATRICE.c_name().into();
        w.arena.items[corpse].corpse_species = Some(CorpseSpecies::Vanilla(species));
        let said = act(&mut w, ActionAst::PickUp);
        if gloves {
            assert_eq!(said[0], "b - a cockatrice corpse.");
            continue;
        }
        let fatal = "Touching a cockatrice corpse is a fatal mistake.";
        assert_eq!(said[..2], [fatal, "You turn to stone..."]);
        assert!(on_floor(&w, corpse) && w.arena.actors[w.player_id].is_dead);
    }
}

/// `,` with these picks of the menu: an object of her square and a count.
fn some(w: &SimulationWorld, picks: &[(ItemId, u32)]) -> ActionAst {
    let pile = w.arena.items_at_floor(HERE);
    let index = |id| pile.iter().position(|o| *o == id).unwrap();
    let picks = picks.iter().map(|(id, count)| (index(*id), *count));
    ActionAst::PickUpSome {
        picks: picks.collect(),
    }
}

/// Three piles of her square: 3 daggers, what `heavy` weighs, and 5 arrows.
fn three_piles(w: &mut SimulationWorld, heavy: u32) -> [ItemId; 3] {
    let kinds = [(K::DAGGER, 3), (K::HEAVY_IRON_BALL, 1), (K::ARROW, 5)];
    let piles = kinds.map(|(kind, quan)| floor(w, kind, quan, HERE));
    w.arena.items[piles[1]].weight = heavy;
    piles
}

// C: pickup.c pickup (menu_pickup), query_objlist
#[test]
fn picks_survive_the_index_shift() {
    let mut w = hero();
    let [daggers, ball, arrows] = three_piles(&mut w, 10);
    // the order is the player's; a count over the stack is the stack
    let picks = some(&w, &[(arrows, 0), (daggers, 2), (ball, 9)]);
    act(&mut w, picks);
    assert_eq!(pack(&w), [('a', 5), ('b', 2), ('c', 1)]);
    let carried = ItemLocation::CarriedBy(w.player_id);
    assert_eq!(w.arena.items[arrows].location, carried);
    assert_eq!(w.arena.items[ball].location, carried);
    assert!(on_floor(&w, daggers) && quantity(&w, daggers) == Some(1));
}

// C: pickup.c pickup_object (trycall), pickup
#[test]
fn a_scroll_that_crumbles_is_called_before_the_next_pick() {
    let mut w = hero();
    let heavy = 2 * w.hero_weight_capacity();
    let [daggers, ball, arrows] = three_piles(&mut w, heavy);
    let scroll = floor(&mut w, K::SCR_SCARE_MONSTER, 1, HERE);
    w.arena.items[scroll].buc = Buc::Cursed;
    let turn = w.scheduler.turn;
    let picks = some(&w, &[(arrows, 0), (scroll, 0), (ball, 0), (daggers, 0)]);
    let said = act(&mut w, picks);
    let dust = "The scroll turns to dust as you pick it up.";
    assert_eq!(said.last().unwrap(), dust);
    assert!(asked(&w).unwrap().starts_with("Call a scroll labeled "));
    let left = pack(&w);
    act(&mut w, ActionAst::Answer(Reply::Text("dust".into())));
    assert_eq!(w.oc_uname(K::SCR_SCARE_MONSTER), Some("dust"));
    // the next pick has its own question, and no time has passed
    assert!(asked(&w).unwrap().contains(" lifting "));
    assert_eq!((pack(&w), w.scheduler.turn), (left, turn));
    act(&mut w, ActionAst::Answer(Reply::No));
    assert!(on_floor(&w, ball) && !on_floor(&w, daggers));
    assert_eq!((asked(&w), w.scheduler.turn), (None, turn + 1));
}

// C: pickup.c pickup, lift_object
#[test]
fn quit_in_the_middle_keeps_the_rest_on_the_floor() {
    for (reply, letters) in [(Reply::Quit, "a"), (Reply::No, "ab"), (Reply::Yes, "abc")] {
        let mut w = hero();
        let heavy = 2 * w.hero_weight_capacity();
        let [daggers, ball, arrows] = three_piles(&mut w, heavy);
        let turn = w.scheduler.turn;
        let picks = some(&w, &[(daggers, 0), (ball, 0), (arrows, 0)]);
        act(&mut w, picks);
        assert!(asked(&w).unwrap().contains(" lifting "));
        assert_eq!((pack(&w).len(), w.scheduler.turn), (1, turn));
        // the picks behind the question are saved with it
        let saved = serde_json::to_string(&w).unwrap();
        let mut w: SimulationWorld = serde_json::from_str(&saved).unwrap();
        act(&mut w, ActionAst::Answer(reply.clone()));
        let pack: String = pack(&w).iter().map(|(letter, _)| *letter).collect();
        assert_eq!(pack, letters, "{reply:?}");
        assert_eq!(on_floor(&w, ball), reply != Reply::Yes);
        assert_eq!(on_floor(&w, arrows), reply == Reply::Quit);
        // one move, which is more turns under the load she has then
        let turns = w.scheduler.turn - turn;
        assert!(turns == 1 || reply == Reply::Yes && turns > 1, "{turns}");
        assert_eq!(asked(&w), None);
    }
}

// C: hack.c dopickup (ECMD_TIME once), pickup.c pickup_prinv
#[test]
fn a_list_takes_one_turn() {
    let mut w = hero();
    let piles = three_piles(&mut w, 1);
    let turn = w.scheduler.turn;
    let picks = some(&w, &piles.map(|id| (id, 0)));
    assert_eq!(act(&mut w, picks).len(), 3);
    assert_eq!(w.scheduler.turn, turn + 1);

    let mut w = hero();
    let ball = carry(&mut w, K::HEAVY_IRON_BALL, 1);
    w.arena.items[ball].weight = w.hero_weight_capacity() - 5;
    let piles = three_piles(&mut w, 1);
    let picks = some(&w, &piles.map(|id| (id, 0)));
    let said = act(&mut w, picks);
    // the list changes her load once, and says so once
    let trouble = said.iter().filter(|l| l.contains(" trouble lifting "));
    assert_eq!(trouble.count(), 1, "{said:?}");
    let slower = said
        .iter()
        .filter(|l| l.contains("Your movements are slowed"));
    assert_eq!(slower.count(), 1, "{said:?}");
}

#[test]
fn an_index_out_of_range_takes_no_time() {
    let nothing = "There is nothing here to pick up.";
    for (picks, line) in [
        (vec![(0, 0), (3, 0)], vec![nothing]),
        (vec![(usize::MAX, 1)], vec![nothing]),
        (vec![], vec![]),
    ] {
        let mut w = hero();
        let piles = three_piles(&mut w, 10);
        let (turn, energy) = (w.scheduler.turn, w.scheduler.hero_energy);
        assert_eq!(act(&mut w, ActionAst::PickUpSome { picks }), line);
        assert_eq!((w.scheduler.turn, w.scheduler.hero_energy), (turn, energy));
        assert!(piles.iter().all(|id| on_floor(&w, *id)) && w.invent().is_empty());
    }
    let mut w = hero();
    let none = ActionAst::PickUpSome { picks: vec![] };
    assert_eq!(act(&mut w, none), [nothing]);
}

// C: hack.c:3830-3846 pickup_checks
#[test]
fn what_she_stands_on_is_not_picked_up() {
    let throne = |looted| Tile::Throne { looted };
    let sink = Tile::Sink {
        pudding: false,
        dishwasher: false,
        ring: false,
    };
    let grave = Tile::Grave {
        disturbed: false,
        empty: false,
    };
    let fountain = Tile::Fountain {
        looted: false,
        warned: false,
        blessed: false,
    };
    for (tile, line) in [
        (throne(false), "It must weigh a ton!"),
        (throne(true), "It must weigh almost a ton!"),
        (sink, "The plumbing connects it to the floor."),
        (grave, "You don't need a gravestone.  Yet."),
        (fountain, "You could drink the water..."),
        (Tile::Stairs { up: true }, "The stairs are solidly affixed."),
        (
            Tile::Ladder { up: true },
            "There is nothing here to pick up.",
        ),
    ] {
        let mut w = hero();
        w.level.set_tile(HERE, tile);
        let turn = w.scheduler.turn;
        let none = ActionAst::PickUpSome { picks: vec![] };
        assert_eq!(act(&mut w, none), [line]);
        assert_eq!(w.scheduler.turn, turn);
    }
}
