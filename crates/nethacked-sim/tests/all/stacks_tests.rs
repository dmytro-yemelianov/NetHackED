//! Stacks (card K1): what merges and what does not, the letters, dropping a
//! part, and the object the hero may not be able to hold. Replays
//! `stack-merge` up to its `#adjust` (V2 replays the rest).

#[allow(dead_code)]
#[path = "support/bill.rs"]
mod bill;
#[path = "support/stacks.rs"]
mod stacks;

use nethacked_arena::{CorpseSpecies, HowLost, ItemId, ItemLocation};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, Prop};
use nethacked_sim::oracle::{self, Draw, TraceEvent};
use nethacked_sim::{ActionAst, SimulationWorld, WornMask};
use nethacked_types::{Buc, Coord, Direction, ItemClass};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use stacks::{act, carry, floor, hero, index, lines, pack, HERE};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const LEARN: &str = "You learn more about your items by comparing them.";

// C: invent.c addinv_core0, merged, prinv, look_here; dothrow.c hitfloor
#[test]
fn stack_merge_replays_up_to_its_adjust() {
    let t = oracle::load("stack-merge");
    let mut w = hero();
    oracle::hero_from_header(&mut w, &t);
    for x in 10..=12 {
        floor(&mut w, K::DAGGER, 1, Coord::new_unchecked(x, 5));
    }
    let east = ActionAst::Move(Direction::East);
    let down = ActionAst::Throw {
        item: 0,
        count: None,
        shotlimit: None,
        dir: Some(Direction::Down),
    };
    let actions = [
        (",", ActionAst::PickUp, 1),
        ("l", east.clone(), 1),
        (",", ActionAst::PickUp, 2),
        ("l", east, 2),
        (",", ActionAst::PickUp, 3),
        ("t", down, 2),
        (",", ActionAst::PickUp, 3),
    ];
    let is_key = |e: &&[TraceEvent]| matches!(&e[0], TraceEvent::Cmd(c) if c.starts_with("key "));
    let steps = t
        .events
        .chunk_by(|_, b| !matches!(b, TraceEvent::Cmd(c) if c.starts_with("key ")))
        .filter(is_key);
    for (step, (key, action, quan)) in steps.zip(actions) {
        assert!(matches!(&step[0], TraceEvent::Cmd(c) if *c == format!("key {key}")));
        let draw = |e: &TraceEvent| match e {
            TraceEvent::Rng(d) => Some(d.clone()),
            _ => None,
        };
        let said = step.iter().filter_map(|e| match e {
            TraceEvent::Msg(m) => Some(m.clone()),
            _ => None,
        });
        w.attach_tape(step.iter().filter_map(draw).collect::<Vec<Draw>>());
        assert_eq!(act(&mut w, action), said.collect::<Vec<_>>(), "{key}");
        assert_eq!(w.tape_left(), 0, "{key}: C draws Rust did not make");
        assert_eq!(pack(&w), [('a', quan)], "{key}");
    }
}

// C: invent.c merged, stackobj, mkobj.c splitobj
#[test]
fn merging_keeps_the_total() {
    for seed in 0..30 {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut w = hero();
        w.rng = rand::SeedableRng::seed_from_u64(12);
        for _ in 0..8 {
            let at = Coord::new_unchecked(rng.random_range(9..=11), 5);
            let id = floor(&mut w, K::DAGGER, rng.random_range(1..=4), at);
            w.arena.items[id].obj.known = rng.random_bool(0.3);
        }
        let total: u32 = w.arena.items.values().map(|i| i.quantity).sum();
        for step in 0..60 {
            let item = rng.random_range(0..w.invent().len().max(1));
            let count = rng.random_range(0..4);
            let east = w.hero_coord().x < 11;
            let dir = if east {
                Direction::East
            } else {
                Direction::West
            };
            let action = match rng.random_range(0..8) {
                0..=2 => ActionAst::PickUp,
                3 => ActionAst::DropCount { item, count },
                4 => ActionAst::WieldCount { item, count },
                5 => ActionAst::Throw {
                    item,
                    count: Some(count),
                    shotlimit: None,
                    dir: Some([dir, Direction::Down][rng.random_range(0..2)]),
                },
                _ => ActionAst::Move(dir),
            };
            w.step_player_action(action.clone());
            let what = format!("seed {seed}, step {step}: {action:?}");
            let now: u32 = w.arena.items.values().map(|i| i.quantity).sum();
            assert_eq!(now, total, "{what}");
            for item in w.arena.items.values() {
                assert_eq!(item.weight, 10 * item.quantity, "{what}");
            }
            let mut letters: Vec<char> = pack(&w).into_iter().map(|(l, _)| l).collect();
            letters.dedup();
            assert_eq!(letters.len(), w.invent().len(), "{what}: {letters:?}");
        }
    }
}

// C: invent.c merged (invent.c:941)
#[test]
fn comparing_two_stacks_teaches() {
    type Teach = fn(&mut nethacked_arena::ItemRecord);
    let cases: [(Teach, bool, &str); 4] = [
        (|i| i.obj.known = true, true, "a +0 dagger"),
        (|i| i.obj.bknown = true, true, "an uncursed dagger"),
        // whether it rusts is told only of one that does not
        (|i| i.obj.rknown = true, false, "a dagger"),
        (|_| (), false, "a dagger"),
    ];
    for (teach, says, name) in cases {
        let mut w = hero();
        let stack = carry(&mut w, K::DAGGER, 2);
        let one = floor(&mut w, K::DAGGER, 1, HERE);
        teach(&mut w.arena.items[one]);
        let mut want = vec![format!("a - {name} (3 in total).")];
        if says {
            want.insert(0, LEARN.into());
        }
        assert_eq!(act(&mut w, ActionAst::PickUp), want);
        assert!(!w.arena.items.contains_key(one));
        assert_eq!(pack(&w), [('a', 3)]);
        let o = &w.arena.items[stack].obj;
        assert_eq!(o.known || o.bknown, says);
    }
    // a blind hero cannot compare: they stay two
    let mut w = hero();
    carry(&mut w, K::DAGGER, 2);
    let one = floor(&mut w, K::DAGGER, 1, HERE);
    (w.arena.items[one].obj.dknown, w.arena.items[one].obj.known) = (true, true);
    w.hero.afflictions.transient.blinded = 10;
    act(&mut w, ActionAst::PickUp);
    assert_eq!(pack(&w), [('a', 2), ('b', 1)]);
}

// C: invent.c merged (how_lost, invent.c:939), addinv_core0 (invent.c:1075)
#[test]
fn a_thrown_dagger_merges_without_the_line() {
    let throw_down = |w: &mut SimulationWorld| {
        let dir = Some(Direction::Down);
        let (item, count, shotlimit) = (0, Some(1), Some(1));
        let action = ActionAst::Throw {
            item,
            count,
            shotlimit,
            dir,
        };
        act(w, action)
    };
    let mut w = hero();
    carry(&mut w, K::DAGGER, 3);
    throw_down(&mut w);
    let thrown = w.arena.items_at_floor(HERE)[0];
    assert_eq!(w.arena.items[thrown].obj.how_lost, HowLost::Thrown);
    let said = act(&mut w, ActionAst::PickUp);
    assert_eq!(said, ["a - a dagger (3 in total)."]);

    // nor does one that teaches: a pick up, or a missile that returns to its
    // stack
    throw_down(&mut w);
    let thrown = w.arena.items_at_floor(HERE)[0];
    w.arena.items[thrown].obj.known = true;
    let said = act(&mut w, ActionAst::PickUp);
    assert_eq!(said, ["a - a +0 dagger (3 in total)."]);
    let how = w.arena.items[w.invent()[0]].obj.how_lost;
    assert_eq!(how, HowLost::None);
    let one = floor(&mut w, K::DAGGER, 1, HERE);
    let o = &mut w.arena.items[one].obj;
    (o.dknown, o.how_lost) = (true, HowLost::Thrown);
    let mut events = Vec::new();
    let stack = w.invent()[0];
    assert!(w.merged(stack, one, &mut events));
    assert!(events.is_empty());
}

// C: invent.c assigninvlet
#[test]
fn a_letter_returns_to_its_object() {
    let mut w = hero();
    let ids = [K::LONG_SWORD, K::MACE, K::CLUB].map(|k| carry(&mut w, k, 1));
    let item = index(&w, ids[1]);
    act(&mut w, ActionAst::Drop(item));
    assert_eq!(pack(&w), [('a', 1), ('c', 1)]);
    // the next one goes on after the last letter given, not into the gap
    carry(&mut w, K::FLAIL, 1);
    assert_eq!(pack(&w), [('a', 1), ('c', 1), ('d', 1)]);
    act(&mut w, ActionAst::PickUp);
    assert_eq!(w.inv_letter(ids[1]), 'b');

    // another object took the letter meanwhile
    let item = index(&w, ids[1]);
    act(&mut w, ActionAst::Drop(item));
    w.arena.items[ids[2]].obj.invlet = 'b';
    act(&mut w, ActionAst::PickUp);
    assert_eq!(w.inv_letter(ids[1]), 'e');
}

// C: invent.c assigninvlet, NOINVSYM
#[test]
fn the_53rd_object_is_a_hash() {
    let mut w = hero();
    let ids: Vec<ItemId> = (0..53).map(|_| carry(&mut w, K::ARROW, 1)).collect();
    let letters: String = ids.iter().map(|id| w.inv_letter(*id)).collect();
    assert!(letters.starts_with("abc") && letters.ends_with("XYZ#"));
    // a free letter is found from the one after the last given
    w.arena.destroy_item(ids[7]);
    let next = carry(&mut w, K::ARROW, 1);
    assert_eq!(w.inv_letter(next), 'h');
}

// C: invent.c addinv_core0
#[test]
fn quiver_takes_the_merge_before_the_wielded_stack() {
    let mut w = hero();
    let stack = carry(&mut w, K::DAGGER, 5);
    w.set_uquiver(Some(stack));
    act(&mut w, ActionAst::WieldCount { item: 0, count: 2 });
    let wielded = w.uwep().unwrap();
    // the wielded part comes first in the pack
    w.arena.items[wielded].obj.invlet = 'a';
    w.arena.items[stack].obj.invlet = 'b';
    let one = floor(&mut w, K::DAGGER, 1, HERE);
    act(&mut w, ActionAst::PickUp);
    assert!(!w.arena.items.contains_key(one));
    assert_eq!(w.arena.items[stack].quantity, 4);
    assert_eq!(w.arena.items[wielded].quantity, 2);

    // an empty quiver takes back what was thrown, but not an aklys
    for (kind, quivers) in [(K::DAGGER, true), (K::AKLYS, false)] {
        let mut w = hero();
        let one = floor(&mut w, kind, 1, HERE);
        w.arena.items[one].obj.how_lost = HowLost::Thrown;
        act(&mut w, ActionAst::PickUp);
        assert_eq!(w.uquiver().is_some(), quivers, "{kind:?}");
    }
}

// C: invent.c mergable, one case for each `return FALSE` the engine reaches
#[test]
fn different_buc_age_or_name_does_not_merge() {
    type Change = fn(&mut nethacked_arena::ItemRecord);
    let cases: [(K, Change); 22] = [
        (K::DAGGER, |i| i.obj.nomerge = true),
        (K::DAGGER, |i| i.buc = Buc::Cursed),
        (K::DAGGER, |i| i.obj.how_lost = HowLost::Exploding),
        (K::DAGGER, |i| i.obj.how_lost = HowLost::Dropped),
        (K::DAGGER, |i| i.enchantment = 1),
        (K::DAGGER, |i| i.obj.obroken = true),
        (K::DAGGER, |i| i.poisoned = true),
        (K::POT_OIL, |i| i.obj.lamplit = true),
        (K::FOOD_RATION, |i| i.obj.oeaten = 5),
        (K::DAGGER, |i| i.obj.dknown = !i.obj.dknown),
        (K::DAGGER, |i| i.erosion = 1),
        (K::POT_OIL, |i| i.obj.odiluted = true),
        (K::DAGGER, |i| i.obj.oeroded2 = 1),
        (K::DAGGER, |i| i.obj.greased = true),
        (K::DAGGER, |i| i.proofed = true),
        (K::TIN, |i| {
            i.obj.corpsenm = Some(CorpseSpecies::Vanilla(
                MonsterSpeciesId::NEWT.c_name().into(),
            ))
        }),
        (K::WAX_CANDLE, |i| i.obj.age += 25),
        (K::DAGGER, |i| i.obj.oname = Some("Sting".into())),
        (K::DAGGER, |i| i.artifact_id = Some("Sting".into())),
        // these two stack only with a hero who cannot compare them
        (K::DAGGER, |i| i.obj.known = true),
        (K::DAGGER, |i| i.obj.bknown = true),
        (K::DAGGER, |i| i.obj.rknown = true),
    ];
    for (n, (kind, change)) in cases.into_iter().enumerate() {
        let mut w = hero();
        let (a, b) = (floor(&mut w, kind, 1, HERE), floor(&mut w, kind, 1, HERE));
        w.arena.items[a].obj.oname = Some("Bodkin".into());
        w.arena.items[b].obj.oname = Some("Bodkin".into());
        assert!(w.mergable(a, b), "{n}: alike");
        change(&mut w.arena.items[a]);
        if n >= 19 {
            assert!(w.mergable(a, b), "{n}: she compares them");
            w.hero.afflictions.transient.hallucinating = 10;
        }
        assert!(!w.mergable(a, b), "{n}");
    }
    // not the same type, not a type that stacks, and not itself
    let mut w = hero();
    let dagger = floor(&mut w, K::DAGGER, 1, HERE);
    let arrow = floor(&mut w, K::ARROW, 1, HERE);
    let swords = [0, 1].map(|_| floor(&mut w, K::LONG_SWORD, 1, HERE));
    assert!(!w.mergable(dagger, arrow) && !w.mergable(dagger, dagger));
    assert!(!w.mergable(swords[0], swords[1]));
    // an egg that may hatch, a corpse that may rise, two species
    let of = |w: &mut SimulationWorld, kind, species: MonsterSpeciesId| {
        let id = floor(w, kind, 1, HERE);
        let species = Some(CorpseSpecies::Vanilla(species.c_name().into()));
        match kind {
            K::CORPSE => w.arena.items[id].corpse_species = species,
            _ => w.arena.items[id].obj.corpsenm = species,
        }
        id
    };
    use MonsterSpeciesId as M;
    for (kind, one, two, merges) in [
        (K::EGG, M::CHICKATRICE, M::CHICKATRICE, false),
        (K::CORPSE, M::TROLL, M::TROLL, false),
        (K::CORPSE, M::NEWT, M::JACKAL, false),
        (K::CORPSE, M::NEWT, M::NEWT, true),
    ] {
        let (a, b) = (of(&mut w, kind, one), of(&mut w, kind, two));
        if kind == K::EGG {
            assert!(w.mergable(a, b), "eggs that will not hatch");
            set_hatching(&mut w, a);
        }
        assert_eq!(w.mergable(a, b), merges, "{kind:?} {one:?} {two:?}");
    }
    // a named corpse keeps its name to itself; another object lends it
    let (a, b) = (
        of(&mut w, K::CORPSE, M::NEWT),
        of(&mut w, K::CORPSE, M::NEWT),
    );
    w.arena.items[a].obj.oname = Some("Rex".into());
    assert!(!w.mergable(a, b) && !w.mergable(b, a));
    let other = floor(&mut w, K::DAGGER, 1, HERE);
    w.arena.items[other].obj.oname = Some("Bodkin".into());
    assert!(w.merged(dagger, other, &mut Vec::new()));
    let name = w.arena.items[dagger].obj.oname.as_deref();
    assert_eq!(name, Some("Bodkin"));
    // goods of two prices a unit (shk.c same_price)
    let shk = bill::shopkeeper(&mut w, Coord::new_unchecked(2, 2));
    let goods = [(15, 15), (15, 20)].map(|(p, q)| {
        let (a, b) = (
            floor(&mut w, K::DART, 2, HERE),
            floor(&mut w, K::DART, 2, HERE),
        );
        bill::on_bill(&mut w, shk, a, p);
        bill::on_bill(&mut w, shk, b, q);
        let paid = floor(&mut w, K::DART, 1, HERE);
        assert!(!w.mergable(a, paid));
        w.mergable(a, b)
    });
    assert_eq!(goods, [true, false]);
}

// C: invent.c merged: the mean age, the bill, the worn slots
#[test]
fn a_merged_stack_keeps_both_halves_facts() {
    let mut w = hero();
    let (a, b) = (
        floor(&mut w, K::FOOD_RATION, 3, HERE),
        floor(&mut w, K::FOOD_RATION, 1, HERE),
    );
    (w.arena.items[a].obj.age, w.arena.items[b].obj.age) = (100, 200);
    let shk = bill::shopkeeper(&mut w, Coord::new_unchecked(2, 2));
    bill::on_bill(&mut w, shk, a, 45);
    bill::on_bill(&mut w, shk, b, 45);
    assert!(w.merged(a, b, &mut Vec::new()));
    let item = &w.arena.items[a];
    assert_eq!((item.quantity, item.obj.age, item.weight), (4, 125, 80));
    // shk.c obfree: the merger's entry takes the merged one's quantity
    let entries = bill::bill(&w, shk);
    let o_id = w.arena.items[a].obj.o_id;
    assert_eq!(
        entries
            .iter()
            .map(|e| (e.bo_id, e.bquan))
            .collect::<Vec<_>>(),
        [(o_id, 4)]
    );

    // the hand wins over the quiver
    let mut w = hero();
    let (a, b) = (carry(&mut w, K::DAGGER, 1), carry(&mut w, K::DAGGER, 1));
    w.set_uquiver(Some(a));
    w.set_uwep(Some(b));
    assert!(w.merged(a, b, &mut Vec::new()));
    assert_eq!((w.uwep(), w.uquiver()), (Some(a), None));
}

// C: do.c dodrop, getobj (split_otmp); invent.c stackobj
#[test]
fn a_counted_drop_splits_and_the_floor_stacks() {
    let mut w = hero();
    carry(&mut w, K::DAGGER, 5);
    let drop = |w: &mut SimulationWorld, count| {
        let turn = w.scheduler.turn;
        let said = act(w, ActionAst::DropCount { item: 0, count });
        (said, w.scheduler.turn > turn)
    };
    assert_eq!(drop(&mut w, 0), (vec![], false));
    let said = (vec!["You drop 2 daggers.".to_string()], true);
    assert_eq!(drop(&mut w, 2), said);
    let said = (vec!["You drop a dagger.".to_string()], true);
    assert_eq!(drop(&mut w, 1), said);
    let floor_quans = |w: &SimulationWorld| -> Vec<u32> {
        let ids = w.arena.items_at_floor(HERE).into_iter();
        ids.map(|id| w.arena.items[id].quantity).collect()
    };
    assert_eq!((pack(&w), floor_quans(&w)), (vec![('a', 2)], vec![3]));
    // a thrown one lies apart from the dropped
    let action = ActionAst::Throw {
        item: 0,
        count: Some(1),
        shotlimit: None,
        dir: Some(Direction::Down),
    };
    assert_eq!(act(&mut w, action), ["A dagger hits the floor."]);
    let mut quans = floor_quans(&w);
    quans.sort();
    assert_eq!(quans, [1, 3]);
    // a count of the whole stack drops it
    assert_eq!(drop(&mut w, 7).0, ["You drop a dagger."]);
    assert!(w.invent().is_empty());
}

// C: dothrow.c return_throw_to_inv, mkobj.c unsplitobj
#[test]
fn a_missile_that_returns_rejoins_its_stack() {
    let mut w = hero();
    let stack = carry(&mut w, K::BOOMERANG, 3);
    let up = ActionAst::Throw {
        item: 0,
        count: None,
        shotlimit: Some(1),
        dir: Some(Direction::Up),
    };
    let said = act(&mut w, up);
    assert!(said[1].ends_with("returns to your hand!"), "{said:?}");
    assert_eq!(pack(&w), [('a', 3)]);
    assert_eq!(w.arena.items[stack].obj.how_lost, HowLost::None);
}

// C: pickup.c in_container, mkobj.c add_to_container
#[test]
fn what_is_put_in_joins_its_stack() {
    for (spe, want) in [(0, vec![5]), (1, vec![2, 3])] {
        let mut w = hero();
        let sack = carry(&mut w, K::SACK, 1);
        let put = carry(&mut w, K::DAGGER, 3);
        let inside = floor(&mut w, K::DAGGER, 2, HERE);
        w.arena.items[inside].location = ItemLocation::InContainer(sack);
        w.arena.items[inside].obj.dknown = true;
        w.arena.items[put].enchantment = spe;
        let put_in = ActionAst::PutInContainer {
            item_index: index(&w, put),
            container_index: index(&w, sack),
        };
        assert_eq!(act(&mut w, put_in).len(), 1);
        let held = w.arena.items_in_container(sack);
        let quan = |id: &ItemId| w.arena.items[*id].quantity;
        let mut counts: Vec<u32> = held.iter().map(quan).collect();
        counts.sort_unstable();
        assert_eq!(counts, want, "spe {spe}");
        assert_eq!((pack(&w), w.weight(sack)), (vec![('a', 1)], 15 + 50));
    }
}

// C: invent.c hold_another_object
#[test]
fn what_cannot_be_held_falls() {
    let hold = |w: &mut SimulationWorld, id| {
        let mut events = Vec::new();
        let line = Some("Oops!".to_string());
        let held = w.hold_another_object(id, line, Some("You have"), &mut events);
        (held, lines(&events))
    };
    let mut w = hero();
    let stack = carry(&mut w, K::DAGGER, 2);
    let one = floor(&mut w, K::DAGGER, 1, HERE);
    let said = vec!["You have a - a dagger (3 in total).".to_string()];
    assert_eq!(hold(&mut w, one), (Some(stack), said));

    // too heavy: the merger is undone and the new part falls
    let many = floor(&mut w, K::DAGGER, 400, HERE);
    let (held, said) = hold(&mut w, many);
    assert_eq!((held, said[0].as_str()), (None, "Oops!"));
    assert_eq!(pack(&w), [('a', 3)]);
    let fell = w.arena.items_at_floor(HERE);
    assert_eq!(w.arena.items[fell[0]].quantity, 400);

    // fumbling hands hold nothing, and nothing merges on the way
    let mut w = hero();
    carry(&mut w, K::DAGGER, 2);
    w.set_intrinsic(Prop::Fumbling, FROMOUTSIDE);
    let one = floor(&mut w, K::DAGGER, 1, HERE);
    assert_eq!(hold(&mut w, one), (None, vec!["Oops!".to_string()]));
    let item = &w.arena.items[one];
    assert_eq!(item.location, ItemLocation::Floor(HERE));
    assert!(!item.obj.nomerge);
    // the 53rd object falls too
    let mut w = hero();
    for _ in 0..52 {
        carry(&mut w, K::ARROW, 1);
    }
    let ring = floor(&mut w, K::RIN_FREE_ACTION, 1, HERE);
    assert_eq!(hold(&mut w, ring).0, None);
    assert_eq!(w.invent().len(), 52);
}

/// She wields `wielded` daggers, and `quan` like them come out of her sack.
fn daggers_join_the_wielded(wielded: u32, quan: u32) -> Vec<String> {
    let mut w = hero();
    let sack = carry(&mut w, K::SACK, 1);
    let held = carry(&mut w, K::DAGGER, wielded);
    w.setworn(Some(held), WornMask::W_WEP);
    let inside = floor(&mut w, K::DAGGER, quan, HERE);
    w.arena.items[inside].obj.dknown = true;
    w.arena.items[inside].location = ItemLocation::InContainer(sack);
    let take = ActionAst::TakeFromContainer {
        container_index: index(&w, sack),
        item_index: 0,
    };
    act(&mut w, take)
}

// C: invent.c xprname (obj->quan = quan); objnam.c doname_base (obj->quan != 1L)
#[test]
fn a_part_is_named_as_that_many() {
    let one = "b - a dagger (weapon in right hand)";
    assert_eq!(
        daggers_join_the_wielded(2, 1),
        [format!("{one} (3 in total).")]
    );
    assert_eq!(
        daggers_join_the_wielded(1, 1),
        [format!("{one} (2 in total).")]
    );
    let two = ["b - 2 daggers (wielded) (3 in total)."];
    assert_eq!(daggers_join_the_wielded(1, 2), two);
    // a gift that joins them, and one that joins the other hand's
    for (slot, phrase) in [
        (WornMask::W_WEP, "weapon in right hand"),
        (WornMask::W_SWAPWEP, "alternate weapon; not wielded"),
    ] {
        let mut w = hero();
        let held = carry(&mut w, K::DAGGER, 3);
        w.setworn(Some(held), slot);
        let gift = floor(&mut w, K::DAGGER, 1, HERE);
        let mut events = Vec::new();
        w.hold_another_object(gift, None, Some("Now:"), &mut events);
        let line = format!("Now: a - a dagger ({phrase}) (4 in total).");
        assert_eq!(lines(&events), [line]);
    }
}

/// `quan` gold pieces that a gift puts into the hero's hands, with the words
/// of `what_cannot_be_held_falls`.
fn given_gold(w: &mut SimulationWorld, quan: u32) -> (bool, Vec<String>) {
    let gold = floor(w, K::GOLD_PIECE, quan, HERE);
    let mut events = Vec::new();
    let line = Some("Oops!".to_string());
    let held = w.hold_another_object(gold, line, Some("You have"), &mut events);
    (held.is_some(), lines(&events))
}

/// The stacks of gold at the hero's feet.
fn gold_here(w: &SimulationWorld) -> Vec<u32> {
    let here = w.arena.items_at_floor(HERE).into_iter();
    let items = here.map(|id| &w.arena.items[id]);
    let gold = items.filter(|i| i.class == ItemClass::Coin);
    gold.map(|i| i.quantity).collect()
}

// C: invent.c addinv_core0, hold_another_object, prinv; hack.c inv_weight
#[test]
fn given_gold_goes_into_the_purse() {
    let mut w = hero();
    let said = vec!["You have $ - 60 gold pieces.".to_string()];
    assert_eq!(given_gold(&mut w, 60), (true, said));
    assert_eq!((w.player_gold, w.hero_carried_weight()), (60, 1));
    let said = vec!["You have $ - 1000 gold pieces (1060 in total).".to_string()];
    assert_eq!(given_gold(&mut w, 1000), (true, said));
    assert_eq!((w.player_gold, w.hero_carried_weight()), (1060, 11));
    assert!(w.arena.items.is_empty(), "no coin is left over");
    // by `addinv` alone, and by the one that merges nothing
    for nomerge in [false, true] {
        let gold = floor(&mut w, K::GOLD_PIECE, 5, HERE);
        match nomerge {
            true => w.addinv_nomerge(gold, &mut Vec::new()),
            false => w.addinv(gold, &mut Vec::new()),
        };
    }
    assert_eq!((w.player_gold, w.arena.items.len()), (1070, 0));
    // gold takes no letter, so a full pack holds it
    for _ in 0..52 {
        carry(&mut w, K::ARROW, 1);
    }
    assert!(given_gold(&mut w, 30).0);
    assert_eq!((w.player_gold, w.invent().len()), (1100, 52));
}

// C: invent.c hold_another_object (Fumbling, near_capacity, splitobj)
#[test]
fn gold_that_cannot_be_held_falls() {
    let oops = vec!["Oops!".to_string()];
    // fumbling hands never put it into the purse
    let mut w = hero();
    w.player_gold = 50;
    w.set_intrinsic(Prop::Fumbling, FROMOUTSIDE);
    let ident = w.ident;
    assert_eq!(given_gold(&mut w, 100), (false, oops.clone()));
    assert_eq!((w.player_gold, gold_here(&w)), (50, vec![100]));
    assert_eq!(w.ident, ident);

    // too heavy: what came is taken out again, and is a new object (one
    // number) only if there was gold to split it from
    for purse in [0, 50] {
        let mut w = hero();
        w.player_gold = purse;
        let (weight, ident) = (w.hero_carried_weight(), w.ident);
        let (held, said) = given_gold(&mut w, 200_000);
        assert_eq!((held, said[0].as_str()), (false, "Oops!"));
        assert_eq!((w.player_gold, gold_here(&w)), (purse, vec![200_000]));
        assert_eq!(w.hero_carried_weight(), weight);
        assert_eq!(w.ident != ident, purse > 0);
    }
}

/// Water that a dip has blessed is C's blessed `POT_WATER`, as any other.
// C: invent.c mergable
#[test]
fn dipped_water_stacks_with_holy_water() {
    let mut w = hero();
    let dipped = carry(&mut w, K::POT_WATER, 1);
    let source = water_potion(&mut w, Buc::Blessed);
    let (item_index, potion) = (index(&w, dipped), index(&w, source));
    w.step_player_action(ActionAst::Dip {
        item_index: Some(item_index),
        potion: Some(potion),
    });
    assert!(!w.arena.items.contains_key(source));
    act(&mut w, ActionAst::Answer(nethacked_core::Reply::Quit)); // "Call a clear potion:"
    let holy = floor(&mut w, K::POT_WATER, 1, HERE);
    w.arena.items[holy].buc = Buc::Blessed;
    w.arena.items[holy].obj = w.arena.items[dipped].obj.clone();
    act(&mut w, ActionAst::PickUp);
    assert_eq!(pack(&w).len(), 1);
    assert_eq!(pack(&w)[0].1, 2);
}

/// A carried potion of water, `buc`, to dip into.
fn water_potion(w: &mut SimulationWorld, buc: nethacked_types::Buc) -> ItemId {
    w.arena.spawn_item(nethacked_data::create_item_record(
        nethacked_data::ItemKindId::POT_WATER,
        nethacked_arena::ItemLocation::CarriedBy(w.player_id),
        buc,
    ))
}

// C: timeout.c run_timers, hatch_egg, burn_object
#[test]
fn the_timer_queue_hatches_an_egg_and_burns_a_lamp_out() {
    let mut w = hero();
    let egg = carry(&mut w, K::EGG, 1);
    let species = nethacked_arena::CorpseSpecies::Vanilla("CHICKATRICE".into());
    w.arena.items[egg].obj.corpsenm = Some(species);
    let lamp = carry(&mut w, K::OIL_LAMP, 1);
    set_hatching(&mut w, egg);
    // lit, with fuel for 10 turns after the timer
    (w.arena.items[lamp].obj.lamplit, w.arena.items[lamp].obj.age) = (true, 10);
    let target = nethacked_sim::ObjectTimerTarget::Active(lamp);
    let kind = nethacked_sim::ObjectTimerKind::BurnObject;
    w.start_object_timer(target, kind, 1).expect("one timer");
    w.scheduler.turn += 200;
    w.step_player_action(ActionAst::Wait);
    assert!(!w.arena.items.contains_key(egg), "it hatched");
    let lamp = &w.arena.items[lamp].obj;
    assert_eq!((lamp.lamplit, lamp.age), (false, 0), "burnt out while away");
    assert!(w.object_timers.entries().is_empty());
}

/// Gives the egg a `HATCH_EGG` timer.
fn set_hatching(w: &mut SimulationWorld, egg: ItemId) {
    let egg = nethacked_sim::ObjectTimerTarget::Active(egg);
    let kind = nethacked_sim::ObjectTimerKind::HatchEgg;
    w.start_object_timer(egg, kind, 170).expect("one timer");
}
