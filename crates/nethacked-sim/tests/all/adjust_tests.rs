//! `#adjust` (card V2): the two commands of `stack-merge`, the six results of
//! C's `doorganize_core`, what it refuses, and letters that last.

#[path = "support/pack.rs"]
mod support;

use nethacked_arena::{CorpseSpecies, HowLost, ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_sim::{compactify, oracle, ActionAst, AdjustSlot, InvView, SimulationWorld};
use nethacked_sim::{SplitAmount, WornMask};
use nethacked_types::{Buc, Locale};
use support::{act, carry, floor, hero, pack, steps, texts, Step, HERE};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn adjust(w: &mut SimulationWorld, from: char, to: char, count: Option<u32>) -> Vec<String> {
    act(w, ActionAst::Adjust { from, to, count })
}

fn named(w: &mut SimulationWorld, id: ItemId, name: &str) -> ItemId {
    w.arena.items[id].obj.oname = Some(name.into());
    id
}

fn name(w: &SimulationWorld, id: ItemId) -> Option<&str> {
    w.arena.items[id].obj.oname.as_deref()
}

/// Gold as an object of the pack. The engine makes none (`addinv` puts coins
/// into the purse), but C's rules for gold in a wrong slot need one.
fn stray_gold(w: &mut SimulationWorld, quan: u32) -> ItemId {
    let id = floor(w, K::GOLD_PIECE, quan, HERE);
    w.arena
        .set_location(id, ItemLocation::CarriedBy(w.player_id));
    w.assigninvlet(id);
    id
}

/// How many objects there are anywhere.
fn total(w: &SimulationWorld) -> u32 {
    w.arena.items.values().map(|item| item.quantity).sum()
}

/// The hero with `n` stacks of different enchantments, so that none merge.
fn stacks(n: usize, quan: u32) -> (SimulationWorld, Vec<ItemId>) {
    let mut w = hero();
    let stack = |w: &mut SimulationWorld, i: usize| {
        let id = carry(w, K::DAGGER, quan);
        w.arena.items[id].enchantment = i as i8;
        id
    };
    let ids = (0..n).map(|i| stack(&mut w, i)).collect();
    (w, ids)
}

/// The first questions of `#adjust` in `stack-merge`: the agent asks them
/// (`stack_commands.rs`, `adjust_asks_what_the_trace_asks`).
const GETOBJ_ASKS: [&str; 2] = [
    "What do you want to adjust? [a or ?*]",
    "What do you want to adjust? [ab or ?*]",
];

// C: invent.c doorganize, doorganize_core, display_inventory
#[test]
fn stack_merge_replays_its_adjusts() {
    let steps = steps(&oracle::load("stack-merge"));
    let at = steps.iter().position(|s| s.key == "#").unwrap();
    let keys: Vec<&str> = steps[at..].iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["#", "i", "#", "i"]);
    let mut w = hero();
    carry(&mut w, K::DAGGER, 3);
    for (n, (from, to, count)) in [('a', 'b', Some(1)), ('b', 'c', None)].iter().enumerate() {
        let [command, list]: &[Step; 2] = steps[at + 2 * n..][..2].try_into().unwrap();
        assert_eq!(command.asks[0], GETOBJ_ASKS[n]);
        let ids = w.invent().into_iter();
        let id = ids.into_iter().find(|id| w.inv_letter(*id) == *from);
        let letters = w.adjust_letters(id.unwrap(), count.is_some());
        let prompt = Messages::adjust_prompt(*count, &letters, Locale::En);
        assert_eq!(command.asks[1..], [prompt]);
        let turn = w.scheduler.turn;
        w.attach_tape(command.draws.clone());
        assert_eq!(adjust(&mut w, *from, *to, *count), command.said);
        assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
        assert_eq!(w.scheduler.turn, turn, "it takes no time");
        let InvView::Menu(rows) = w.display_inventory(None) else {
            panic!("two stacks are a menu");
        };
        assert_eq!(texts(&rows), list.menu);
    }
    assert_eq!(pack(&w), [('a', 2), ('c', 1)]);
}

// C: invent.c doorganize_core ("Moving:")
#[test]
fn a_free_letter_moves_the_stack() {
    let (mut w, ids) = stacks(2, 3);
    w.set_uwep(Some(ids[0]));
    w.set_uquiver(Some(ids[1]));
    assert_eq!(
        adjust(&mut w, 'b', 'Q', None),
        ["Moving: Q - 3 daggers (at the ready)."]
    );
    assert_eq!(pack(&w), [('a', 3), ('Q', 3)]);
    // a count of the whole stack is no split, and no id is drawn
    let ident = w.ident;
    assert_eq!(
        adjust(&mut w, 'a', 'b', Some(3)),
        ["Moving: b - 3 daggers (wielded)."]
    );
    assert_eq!((w.ident, w.uwep()), (ident, Some(ids[0])));
}

// C: invent.c doorganize_core ("Swapping:")
#[test]
fn a_letter_in_use_swaps() {
    let (mut w, ids) = stacks(3, 1);
    assert_eq!(adjust(&mut w, 'a', 'c', None), ["Swapping: c - a dagger."]);
    let letters =
        |w: &SimulationWorld| ids.clone().into_iter().map(|id| w.inv_letter(id)).collect();
    let now: String = letters(&w);
    assert_eq!(now, "cba");

    // an unnamed stack does not join a named one it would merge with
    let mut w = hero();
    carry(&mut w, K::DAGGER, 2);
    let b = carry(&mut w, K::DAGGER, 1);
    named(&mut w, b, "Pin");
    assert_eq!(adjust(&mut w, 'a', 'b', None), ["Swapping: b - 2 daggers."]);
    assert_eq!(pack(&w), [('a', 1), ('b', 2)]);
}

// C: invent.c doorganize_core ("Collecting:")
#[test]
fn the_same_letter_collects_what_merges() {
    let five = |pin: &[usize]| {
        let mut w = hero();
        let ids: Vec<ItemId> = (1..=5).map(|n| carry(&mut w, K::DAGGER, n)).collect();
        w.arena.items[ids[4]].enchantment = 2;
        for &i in pin {
            named(&mut w, ids[i], "Pin");
        }
        (w, ids)
    };
    // without names: all but the +2 ones, under the letter given
    let (mut w, ids) = five(&[]);
    w.set_uwep(Some(ids[0]));
    assert_eq!(
        adjust(&mut w, 'c', 'c', None),
        ["Collecting: c - 10 daggers (wielded)."]
    );
    assert_eq!(pack(&w), [('c', 10), ('e', 5)]);

    // an unnamed stack leaves the named ones alone
    let (mut w, _) = five(&[1]);
    assert_eq!(
        adjust(&mut w, 'a', 'a', None),
        ["Collecting: a - 8 daggers."]
    );
    assert_eq!(pack(&w), [('a', 8), ('b', 2), ('e', 5)]);

    // a named one takes in its namesakes and the unnamed
    let (mut w, ids) = five(&[1, 3]);
    let other = named(&mut w, ids[2], "Needle");
    assert_eq!(
        adjust(&mut w, 'b', 'b', None),
        ["Collecting: b - 7 daggers named Pin."]
    );
    assert_eq!(pack(&w), [('b', 7), ('c', 3), ('e', 5)]);
    assert_eq!(name(&w, other), Some("Needle"));

    // nothing to collect: the line all the same
    assert_eq!(
        adjust(&mut w, 'c', 'c', None),
        ["Collecting: c - 3 daggers named Needle."]
    );
}

// C: invent.c doorganize_core ("Merging:"), merged
#[test]
fn a_stack_that_agrees_merges() {
    let mut w = hero();
    let a = carry(&mut w, K::DAGGER, 2);
    let b = carry(&mut w, K::DAGGER, 3);
    named(&mut w, a, "Pin");
    w.set_uwep(Some(a));
    w.arena.items[a].obj.known = true;
    assert_eq!(
        adjust(&mut w, 'a', 'b', None),
        [
            "You learn more about your items by comparing them.",
            "Merging: b - 5 +0 daggers named Pin (wielded)."
        ]
    );
    assert_eq!((pack(&w), w.uwep()), (vec![('b', 5)], Some(b)));

    // so does a part, and its name goes with it
    let mut w = hero();
    let a = carry(&mut w, K::DAGGER, 3);
    let b = carry(&mut w, K::DAGGER, 1);
    named(&mut w, a, "Pin");
    assert_eq!(
        adjust(&mut w, 'a', 'b', Some(1)),
        ["Merging: b - 2 daggers named Pin."]
    );
    assert_eq!((name(&w, a), name(&w, b)), (Some("Pin"), Some("Pin")));
    assert_eq!(pack(&w), [('a', 2), ('b', 2)]);
}

// C: invent.c doorganize_core ("Splitting:", bumped)
#[test]
fn a_split_moves_what_is_in_its_way() {
    let (mut w, ids) = stacks(3, 5);
    let before = w.ident;
    assert_eq!(
        adjust(&mut w, 'a', 'x', Some(2)),
        ["Splitting: x - 2 daggers."]
    );
    assert_ne!(w.ident, before, "the part takes an id");
    assert_eq!(pack(&w), [('a', 3), ('b', 5), ('c', 5), ('x', 2)]);
    // `b` makes room: the next letter after the last one given, `c`
    assert_eq!(
        adjust(&mut w, 'a', 'b', Some(1)),
        ["Splitting: b - a dagger.", "Moving: d - 5 daggers."]
    );
    assert_eq!(w.inv_letter(ids[1]), 'd');
    let want = [('a', 2), ('b', 1), ('c', 5), ('d', 5), ('x', 2)];
    assert_eq!(pack(&w), want);
}

// C: invent.c doorganize_core ("Splitting and merging:")
#[test]
fn a_split_that_merges_keeps_the_destinations_name() {
    for from in [None, Some("Needle")] {
        let mut w = hero();
        let a = carry(&mut w, K::DAGGER, 3);
        let b = carry(&mut w, K::DAGGER, 1);
        w.arena.items[a].obj.oname = from.map(str::to_string);
        named(&mut w, b, "Pin");
        assert_eq!(
            adjust(&mut w, 'a', 'b', Some(2)),
            ["Splitting and merging: b - 3 daggers named Pin."]
        );
        assert_eq!((name(&w, a), name(&w, b)), (from, Some("Pin")));
        assert_eq!(pack(&w), [('a', 1), ('b', 3)]);
    }
    // a name that kept them apart for nothing comes back
    let (mut w, ids) = stacks(2, 2);
    named(&mut w, ids[0], "Needle");
    named(&mut w, ids[1], "Pin");
    assert_eq!(
        adjust(&mut w, 'a', 'b', Some(1)),
        [
            "Splitting: b - a dagger named Needle.",
            "Moving: c - 2 daggers named Pin."
        ]
    );
}

// C: invent.c doorganize_core (noadjust, "pack is too full"), merged
#[test]
fn an_undone_split_keeps_the_total() {
    let never = "Never mind.";
    let gold = "Only gold coins may be moved into the '$' slot.";
    let again = "Select an inventory slot letter.";
    let (mut w, _) = stacks(2, 5);
    for (to, line) in [
        ('\x1b', never),
        ('a', never),
        ('$', gold),
        ('-', again),
        ('7', again),
    ] {
        let ident = w.ident;
        assert_eq!(adjust(&mut w, 'a', to, Some(2)), [line], "{to:?}");
        assert_eq!(pack(&w), [('a', 5), ('b', 5)], "{to:?}");
        assert_ne!(w.ident, ident, "{to:?}: the id stays drawn");
    }

    // 52 letters in use: nothing can make room
    let (mut w, ids) = stacks(52, 2);
    named(&mut w, ids[0], "Pin");
    w.set_uquiver(Some(ids[0]));
    let before = (pack(&w), total(&w));
    assert_eq!(
        adjust(&mut w, 'a', 'b', Some(1)),
        ["Your pack is too full."]
    );
    assert_eq!((pack(&w), total(&w)), before);
    assert_eq!((name(&w, ids[0]), w.uquiver()), (Some("Pin"), Some(ids[0])));

    // eggs that will hatch merge with nothing but the rest of their split
    let hatching = |w: &mut SimulationWorld, id: ItemId| {
        w.arena.items[id].obj.corpsenm = Some(CorpseSpecies::Vanilla("CHICKATRICE".into()));
        set_hatching(w, id);
        id
    };
    let mut w = hero();
    let eggs = carry(&mut w, K::EGG, 3);
    hatching(&mut w, eggs);
    assert_eq!(w.adjust_letters(eggs, false), "a-zA-Z");
    assert_eq!(w.adjust_letters(eggs, true), "a-zA-Z");
    assert_eq!(adjust(&mut w, 'a', '\x1b', Some(1)), [never]);
    assert_eq!(pack(&w), [('a', 3)]);
    // split for good, they stay two
    adjust(&mut w, 'a', 'b', Some(1));
    adjust(&mut w, 'b', 'a', None);
    assert_eq!(w.invent().len(), 2);
    let (mut w, ids) = stacks(51, 1);
    let eggs = carry(&mut w, K::EGG, 3);
    hatching(&mut w, eggs);
    let letter = w.inv_letter(eggs);
    assert_eq!((letter, ids.len()), ('Z', 51));
    assert_eq!(
        adjust(&mut w, 'Z', 'a', Some(1)),
        ["Your pack is too full."]
    );
    assert_eq!((w.invent().len(), total(&w)), (52, 54));
}

// C: invent.c doorganize, check_invent_gold, getobj
#[test]
fn only_gold_has_the_gold_slot() {
    let mut w = hero();
    assert_eq!(
        adjust(&mut w, 'a', 'b', None),
        ["You aren't carrying anything to adjust."]
    );
    w.player_gold = 50;
    assert_eq!(
        adjust(&mut w, '$', 'b', None),
        ["You aren't carrying anything adjustable."]
    );
    carry(&mut w, K::DAGGER, 1);
    assert_eq!(w.nothing_to_adjust(), None);
    for count in [None, Some(0), Some(7), Some(99)] {
        let gold = adjust(&mut w, '$', 'b', count);
        assert_eq!(gold, ["You cannot adjust gold."], "{count:?}");
    }
    let dagger = ["Only gold coins may be moved into the '$' slot."];
    assert_eq!(adjust(&mut w, 'a', '$', None), dagger);
    assert_eq!((pack(&w), w.player_gold), (vec![('a', 1)], 50));
    // without gold no object has that letter
    w.player_gold = 0;
    let none = ["You don't have that object."];
    assert_eq!(adjust(&mut w, '$', 'b', None), none);
}

// C: invent.c check_invent_gold, doorganize_core ("misplaced gold")
#[test]
fn gold_in_a_wrong_slot_goes_to_its_own() {
    let mut w = hero();
    let gold = stray_gold(&mut w, 50);
    carry(&mut w, K::DAGGER, 1);
    assert!(!w.check_invent_gold());
    // gold that got lost goes to `$`, whatever the letter typed
    w.arena.items[gold].obj.invlet = 'b';
    assert!(w.check_invent_gold());
    let gold_line = "Moving: $ - 50 gold pieces.";
    assert_eq!(adjust(&mut w, 'b', 'x', None), [gold_line]);
    assert_eq!(pack(&w), [('$', 50), ('a', 1)]);
    assert!(!w.check_invent_gold());
    // the purse is a stack of gold too
    w.player_gold = 5;
    assert!(w.check_invent_gold());
}

// C: invent.c getobj (its refusals), doorganize
#[test]
fn what_is_not_there_is_refused() {
    let (mut w, _) = stacks(1, 2);
    let no = ["You don't have that object."];
    assert_eq!(adjust(&mut w, 'q', 'b', None), no);
    let ident = w.ident;
    assert_eq!(
        adjust(&mut w, 'a', 'b', Some(3)),
        ["You don't have that many!  You have only 2."]
    );
    assert_eq!(adjust(&mut w, 'a', 'b', Some(0)), [""; 0]);
    // a welded stack does not split: all of it moves
    w.arena.items.values_mut().for_each(|i| i.buc = Buc::Cursed);
    w.setworn(Some(w.invent()[0]), WornMask::W_WEP);
    let said = adjust(&mut w, 'a', 'b', Some(1));
    assert!(said[0].starts_with("Moving: b - 2 "), "{said:?}");
    assert_eq!((pack(&w), w.ident), (vec![('b', 2)], ident));
}

// C: invent.c adjust_split
#[test]
fn the_amount_to_split_is_checked() {
    let mut w = hero();
    let one = carry(&mut w, K::DAGGER, 1);
    let two = carry(&mut w, K::DAGGER, 2);
    let five = carry(&mut w, K::DAGGER, 5);
    let gold = stray_gold(&mut w, 5);
    let refused = |s: &str| SplitAmount::Refused(s.into());
    assert_eq!(w.adjust_split(one, None), SplitAmount::Nothing);
    assert_eq!(w.adjust_split(gold, Some(2)), SplitAmount::Nothing);
    assert_eq!(w.adjust_split(two, None), SplitAmount::Count(1));
    let ask = SplitAmount::Ask("Split off how many?".into());
    assert_eq!(w.adjust_split(five, None), ask);
    let least = refused("Amount to split from current stack must be at least 1.");
    assert_eq!(w.adjust_split(five, Some(0)), least);
    let less = refused("Amount to split from current stack must be less than 5.");
    assert_eq!(w.adjust_split(five, Some(5)), less);
    assert_eq!(w.adjust_split(five, Some(4)), SplitAmount::Count(4));
}

// C: invent.c doorganize_core (lets), compactify
#[test]
fn the_prompt_offers_free_letters_and_what_merges() {
    let (mut w, ids) = stacks(3, 1);
    assert_eq!(w.adjust_letters(ids[1], false), "bd-zA-Z");
    // `#` is offered while another object has it, and swaps with it
    w.arena.items[ids[2]].obj.invlet = '#';
    assert_eq!(w.adjust_letters(ids[1], false), "b-zA-Z#");
    assert_eq!(w.adjust_slot(ids[2], false, '#'), AdjustSlot::Again);
    assert_eq!(adjust(&mut w, 'b', '#', None), ["Swapping: # - a dagger."]);
    assert_eq!(w.inv_letter(ids[2]), 'b');
    // five letters or fewer are not compacted
    let (w, ids) = stacks(50, 1);
    assert_eq!(w.adjust_letters(ids[0], false), "aYZ");
    let runs = |s: &str| compactify(&s.chars().collect::<Vec<_>>());
    assert_eq!(runs("abdefgxyZ###"), "abd-gxyZ#-#");
    assert_eq!(w.adjust_slot(ids[0], false, '@'), AdjustSlot::Again);
    assert_eq!(w.adjust_slot(ids[0], false, 'b'), AdjustSlot::Take);
}

// C: invent.c doorganize_core:5115, mergable:4442 (the part and its rest)
#[test]
fn a_part_is_offered_its_own_letter_only_if_it_merges_back() {
    let offered = |kind, species: Option<&str>, lit| {
        let mut w = hero();
        let id = carry(&mut w, kind, 3);
        let item = &mut w.arena.items[id];
        let species = species.map(|s| CorpseSpecies::Vanilla(s.into()));
        match kind {
            K::CORPSE => item.corpse_species = species.clone(),
            _ => item.obj.corpsenm = species.clone(),
        }
        item.obj.lamplit = lit;
        if kind == K::EGG && species.is_some() {
            set_hatching(&mut w, id);
        }
        let letters = [false, true].map(|split| w.adjust_letters(id, split));
        assert_eq!(letters[0], "a-zA-Z", "the whole stack keeps its letter");
        // the same letters once the part is there: Escape leaves two stacks
        adjust(&mut w, 'a', '\x1b', Some(1));
        let apart = w.invent().len() == 2;
        assert_eq!(apart, letters[1] == "b-zA-Z", "{kind:?} {species:?}");
        letters[1].clone()
    };
    for reviver in ["TROLL", "ICE_TROLL", "DEATH"] {
        assert_eq!(offered(K::CORPSE, Some(reviver), false), "b-zA-Z");
    }
    assert_eq!(offered(K::CORPSE, Some("NEWT"), false), "a-zA-Z");
    assert_eq!(offered(K::EGG, Some("CHICKATRICE"), false), "a-zA-Z");
    assert_eq!(offered(K::EGG, None, false), "a-zA-Z");
    // burning oil never merges, burning candles do
    assert_eq!(offered(K::POT_OIL, None, true), "b-zA-Z");
    assert_eq!(offered(K::POT_OIL, None, false), "a-zA-Z");
    assert_eq!(offered(K::WAX_CANDLE, None, true), "a-zA-Z");
}

// C: invent.c assigninvlet (an object keeps its letter), addinv_core0
#[test]
fn a_letter_set_by_hand_survives_drop_and_pickup() {
    let (mut w, ids) = stacks(3, 1);
    assert_eq!(adjust(&mut w, 'b', 'K', None), ["Moving: K - a dagger."]);
    let item = w.invent().iter().position(|id| *id == ids[1]).unwrap();
    act(&mut w, ActionAst::Drop(item));
    assert_eq!(w.arena.items[ids[1]].obj.how_lost, HowLost::Dropped);
    act(&mut w, ActionAst::PickUp);
    assert_eq!(pack(&w), [('a', 1), ('c', 1), ('K', 1)]);
    // the letters given by hand do not move the next one
    let next = floor(&mut w, K::APPLE, 1, HERE);
    act(&mut w, ActionAst::PickUp);
    assert_eq!(w.inv_letter(next), 'd');
}

/// The types a new hero knows only by a look that is not their name, with
/// that name. `no_true_names_tests` walks them through the other actions.
fn unknown_types(w: &SimulationWorld) -> Vec<(K, String)> {
    let hidden = |kind: &K| {
        let name = w.ruleset.item_by_id(*kind)?.name.to_lowercase();
        let look = w.oc_descr(*kind)?.to_lowercase();
        let hidden = !w.oc_name_known(*kind) && !look.contains(&name);
        hidden.then_some((*kind, name))
    };
    let of_c = |kind: &K| !format!("{kind:?}").starts_with("ART_");
    K::all().filter(of_c).filter_map(|k| hidden(&k)).collect()
}

// C: objnam.c doname, through invent.c prinv and display_pickinv
#[test]
fn an_unknown_type_is_moved_and_listed_by_its_look() {
    let world = hero();
    let unknown = unknown_types(&world);
    assert!(unknown.len() > 100, "{}", unknown.len());
    for (kind, name) in unknown {
        let mut w = world.clone();
        carry(&mut w, kind, 1);
        let doname = w.doname(w.invent()[0]);
        assert!(!doname.to_lowercase().contains(&name), "{kind:?}: {doname}");
        let said = adjust(&mut w, 'a', 'Q', None);
        assert_eq!(said, [format!("Moving: Q - {doname}.")], "{kind:?}");
        let line = InvView::Line(format!("Q - {doname}."));
        assert_eq!(w.display_inventory(Some("Q")), line, "{kind:?}");
        assert!(!w.oc_name_known(kind), "{kind:?}");
    }
}

// C: save.c (the letters and lastinvnr are in the save file)
#[test]
fn letters_survive_a_reload() {
    let (mut w, _) = stacks(3, 4);
    adjust(&mut w, 'b', 'K', None);
    adjust(&mut w, 'c', 'B', Some(1));
    let json = serde_json::to_string(&w).unwrap();
    let mut back: SimulationWorld = serde_json::from_str(&json).unwrap();
    assert_eq!(pack(&back), [('a', 4), ('c', 3), ('B', 1), ('K', 4)]);
    let said = |w: &mut SimulationWorld| adjust(w, 'a', 'K', Some(1));
    assert_eq!(said(&mut back), said(&mut w));
    assert_eq!(pack(&back), pack(&w));
}

/// Gives the egg a `HATCH_EGG` timer.
fn set_hatching(w: &mut SimulationWorld, egg: ItemId) {
    let egg = nethacked_sim::ObjectTimerTarget::Active(egg);
    let kind = nethacked_sim::ObjectTimerKind::HatchEgg;
    w.start_object_timer(egg, kind, 170).expect("one timer");
}
